//! REST client tests against a scripted local HTTP server.

mod common;

use std::time::Duration;

use common::{MockHttpServer, MockResponse};
use lolka::model::*;
use lolka::prelude::*;
use lolka::rest::encode_path_segment;
use lolka::rest::DEFAULT_USER_AGENT;
use reqwest::Method;

const USER_JSON: &str = r#"{
  "id": "9000000000000000",
  "username": "demo_bot",
  "discriminator": "0000",
  "global_name": null,
  "avatar": null,
  "bot": true,
  "system": false,
  "flags": 0,
  "public_flags": 0
}"#;

const MESSAGE_JSON: &str = r#"{
  "id": "555",
  "channel_id": "444",
  "guild_id": "333",
  "author": { "id": "9000000000000000", "username": "demo_bot", "bot": true },
  "content": "pong",
  "timestamp": "2026-12-23T12:00:00.000Z",
  "tts": false,
  "mention_everyone": false,
  "mentions": [],
  "mention_roles": [],
  "attachments": [],
  "embeds": [],
  "pinned": false,
  "type": 0
}"#;

fn test_rest(server: &MockHttpServer) -> Rest {
    Rest::builder("secret-token")
        .base_url(server.base_url())
        .max_retries(3)
        .max_rate_limit_retries(3)
        .retry_base_delay(Duration::from_millis(5))
        .retry_max_delay(Duration::from_millis(20))
        .build()
        .expect("build rest")
}

#[tokio::test]
async fn sends_auth_header_user_agent_and_parses_user() {
    let server = MockHttpServer::start(vec![MockResponse::ok(USER_JSON)]).await;
    let rest = test_rest(&server);

    let user = rest.current_user().await.expect("current_user");
    assert_eq!(user.id, UserId::new(9000000000000000));
    assert_eq!(user.username, "demo_bot");
    assert!(user.bot);

    let requests = server.take_requests();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.method, "GET");
    assert_eq!(request.path, "/api/bot/v10/users/@me");
    assert_eq!(request.query, "");
    assert_eq!(request.header("authorization"), Some("Bot secret-token"));
    assert_eq!(request.header("user-agent"), Some(DEFAULT_USER_AGENT));
    assert!(request.body.is_empty());
    assert_eq!(server.remaining(), 0);
}

#[tokio::test]
async fn custom_user_agent_and_api_base_with_version() {
    let server = MockHttpServer::start(vec![MockResponse::ok(USER_JSON)]).await;
    let rest = Rest::builder("tok")
        .api_base(server.host())
        .api_version(10)
        .user_agent("MyBot/1.0")
        .build()
        .unwrap();
    assert_eq!(rest.base_url(), format!("{}/v10", server.host()));
    rest.current_user().await.unwrap();
    let requests = server.take_requests();
    assert_eq!(requests[0].path, "/v10/users/@me");
    assert_eq!(requests[0].header("user-agent"), Some("MyBot/1.0"));
}

#[tokio::test]
async fn builder_validates_token_and_exposes_defaults() {
    assert!(matches!(
        Rest::builder("   ").build(),
        Err(Error::InvalidToken)
    ));
    let rest = Rest::builder("token").build().unwrap();
    assert_eq!(rest.token(), "token");
    assert_eq!(rest.user_agent(), DEFAULT_USER_AGENT);
    assert!(rest.base_url().ends_with("/v10"));
    assert!(rest.base_url().starts_with("https://lolka.app/api/bot"));
    // Clones share the same token.
    let clone = rest.clone();
    assert_eq!(clone.token(), "token");
}

#[tokio::test]
async fn retries_after_429_and_honours_retry_after() {
    let server = MockHttpServer::start(vec![
        MockResponse::json(
            429,
            r#"{"message":"You are being rate limited.","retry_after":0.08,"global":false}"#,
        )
        .with_header("X-RateLimit-Scope", "user"),
        MockResponse::ok(USER_JSON),
    ])
    .await;
    let rest = test_rest(&server);

    let started = std::time::Instant::now();
    let user = rest.current_user().await.expect("must succeed after 429");
    let elapsed = started.elapsed();

    assert_eq!(user.username, "demo_bot");
    let requests = server.take_requests();
    assert_eq!(requests.len(), 2);
    assert!(
        elapsed >= Duration::from_millis(80),
        "waited only {elapsed:?}"
    );
    let gap = requests[1]
        .received_at
        .duration_since(requests[0].received_at);
    assert!(
        gap >= Duration::from_millis(75),
        "gap between attempts was {gap:?}"
    );
}

#[tokio::test]
async fn global_429_blocks_other_routes_too() {
    // Both endpoints return JSON arrays that parse into an empty vector, so the
    // test does not depend on which request reaches the server first.
    let server = MockHttpServer::start(vec![
        MockResponse::json(429, r#"{"retry_after":0.07,"global":true}"#),
        MockResponse::ok("[]"),
        MockResponse::ok("[]"),
    ])
    .await;
    let rest = test_rest(&server);
    let app = ApplicationId::new(9000000000000004);

    let first = tokio::spawn({
        let rest = rest.clone();
        async move { rest.global_commands(app).await }
    });
    // Wait until the first request has been received and the global penalty applied.
    tokio::time::sleep(Duration::from_millis(25)).await;
    // A different route must respect the global penalty as well.
    let guilds = rest
        .current_user_guilds()
        .await
        .expect("guilds after global limit");
    assert!(guilds.is_empty());
    let commands = first.await.unwrap().expect("commands after global limit");
    assert!(commands.is_empty());

    let requests = server.take_requests();
    assert_eq!(requests.len(), 3, "requests: {requests:?}");
    assert!(requests[0].path.ends_with("/commands"));
    assert!(
        requests
            .iter()
            .any(|request| request.path.ends_with("/users/@me/guilds")),
        "the guilds request must have been sent"
    );
    for request in &requests[1..] {
        let gap = request.received_at.duration_since(requests[0].received_at);
        assert!(
            gap >= Duration::from_millis(60),
            "global rate limit was not respected ({}): {gap:?}",
            request.path
        );
    }
}

#[tokio::test]
async fn exhausted_429_returns_api_error() {
    let server = MockHttpServer::start(vec![
        MockResponse::json(429, r#"{"message":"slow down","retry_after":0.01}"#),
        MockResponse::json(429, r#"{"message":"slow down","retry_after":0.01}"#),
    ])
    .await;
    let rest = Rest::builder("secret-token")
        .base_url(server.base_url())
        .max_rate_limit_retries(1)
        .build()
        .unwrap();
    let error = rest.current_user().await.unwrap_err();
    let api = error.as_api_error().expect("api error");
    assert_eq!(api.status, 429);
    assert_eq!(api.message, "slow down");
    assert_eq!(server.requests().len(), 2);
}

#[tokio::test]
async fn x_ratelimit_headers_pause_subsequent_requests() {
    let server = MockHttpServer::start(vec![
        MockResponse::ok(USER_JSON)
            .with_header("X-RateLimit-Remaining", "0")
            .with_header("X-RateLimit-Reset-After", "0.09"),
        MockResponse::ok(USER_JSON),
    ])
    .await;
    let rest = test_rest(&server);

    rest.current_user().await.unwrap();
    rest.current_user().await.unwrap();

    let requests = server.take_requests();
    assert_eq!(requests.len(), 2);
    let gap = requests[1]
        .received_at
        .duration_since(requests[0].received_at);
    assert!(
        gap >= Duration::from_millis(80),
        "bucket reset was ignored: {gap:?}"
    );
}

#[tokio::test]
async fn retries_server_errors_and_then_succeeds() {
    let server = MockHttpServer::start(vec![
        MockResponse::empty(503),
        MockResponse::json(502, r#"{"message":"bad gateway"}"#),
        MockResponse::ok(USER_JSON),
    ])
    .await;
    let rest = test_rest(&server);

    let user = rest.current_user().await.expect("third attempt succeeds");
    assert_eq!(user.username, "demo_bot");
    let requests = server.take_requests();
    assert_eq!(requests.len(), 3);
    // Every retry is an authenticated retry of the same request.
    assert!(requests
        .iter()
        .all(|request| request.header("authorization") == Some("Bot secret-token")));
}

#[tokio::test]
async fn gives_up_after_max_retries_on_server_errors() {
    let server = MockHttpServer::start(vec![
        MockResponse::empty(500),
        MockResponse::empty(500),
        MockResponse::empty(500),
    ])
    .await;
    let rest = Rest::builder("secret-token")
        .base_url(server.base_url())
        .max_retries(2)
        .retry_base_delay(Duration::from_millis(1))
        .retry_max_delay(Duration::from_millis(2))
        .build()
        .unwrap();

    let error = rest.current_user().await.unwrap_err();
    assert!(matches!(&error, Error::Api(api) if api.status == 500));
    assert_eq!(server.requests().len(), 3, "initial attempt + 2 retries");
}

#[tokio::test]
async fn non_retryable_api_errors_are_returned_immediately() {
    let server = MockHttpServer::start(vec![MockResponse::json(
        404,
        r#"{"message":"Unknown Channel","code":10003,"errors":{"channel_id":{"_errors":[{"code":"NOT_FOUND","message":"nope"}]}}}"#,
    )])
    .await;
    let rest = test_rest(&server);

    let error = rest.channel(ChannelId::new(444)).await.unwrap_err();
    let api = error.as_api_error().expect("api error");
    assert_eq!(api.status, 404);
    assert_eq!(api.message, "Unknown Channel");
    assert_eq!(api.code, Some(10003));
    assert!(api.errors.is_some());
    assert!(api.raw.contains("Unknown Channel"));
    assert!(error.is_status(404));
    assert!(api.is_unknown_message());
    assert_eq!(
        error.to_string(),
        "Lolka API error (HTTP 404): Unknown Channel [code 10003]"
    );
    assert_eq!(server.requests().len(), 1, "404 must not be retried");

    // Non-JSON error bodies fall back to a sensible message.
    let server = MockHttpServer::start(vec![MockResponse {
        status: 403,
        headers: vec![],
        body: "Forbidden by proxy".into(),
    }])
    .await;
    let rest = test_rest(&server);
    let error = rest.current_user().await.unwrap_err();
    let api = error.as_api_error().unwrap();
    assert_eq!(api.status, 403);
    assert_eq!(api.message, "Forbidden by proxy");
    assert_eq!(api.code, None);
}

#[tokio::test]
async fn connection_errors_are_retried_then_reported() {
    // Reserve a port and drop the listener so that connections are refused.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);

    let rest = Rest::builder("secret-token")
        .base_url(format!("http://{addr}/api/bot/v10"))
        .max_retries(1)
        .retry_base_delay(Duration::from_millis(5))
        .retry_max_delay(Duration::from_millis(10))
        .timeout(Some(Duration::from_secs(5)))
        .connect_timeout(Some(Duration::from_secs(5)))
        .build()
        .unwrap();

    let started = std::time::Instant::now();
    let error = tokio::time::timeout(Duration::from_secs(20), rest.current_user())
        .await
        .expect("connection attempt must not hang")
        .unwrap_err();
    assert!(
        matches!(error, Error::Http(_)),
        "unexpected error: {error:?}"
    );
    // At least one backoff happened between the two attempts.
    assert!(started.elapsed() >= Duration::from_millis(5));
}

#[tokio::test]
async fn interaction_routes_use_token_paths_without_authorization() {
    let server = MockHttpServer::start(vec![
        MockResponse::empty(204),
        MockResponse::json(200, MESSAGE_JSON),
        MockResponse::json(200, MESSAGE_JSON),
        MockResponse::json(200, MESSAGE_JSON),
        MockResponse::empty(204),
        MockResponse::json(200, MESSAGE_JSON),
        MockResponse::empty(204),
    ])
    .await;
    let rest = test_rest(&server);
    let token = "tok+abc.DEF-123_x~y";
    let interaction_id = InteractionId::new(900);
    let app_id = ApplicationId::new(9000000000000004);

    let response =
        InteractionResponse::message(&MessagePayload::text("pong").ephemeral(true)).unwrap();
    rest.create_interaction_response(interaction_id, token, &response)
        .await
        .unwrap();
    let followup = rest
        .create_followup_message(app_id, token, &MessagePayload::text("followup"))
        .await
        .unwrap();
    assert_eq!(followup.id, MessageId::new(555));
    rest.get_original_interaction_response(app_id, token)
        .await
        .unwrap();
    rest.edit_original_interaction_response(app_id, token, &MessagePayload::text("edited"))
        .await
        .unwrap();
    rest.delete_original_interaction_response(app_id, token)
        .await
        .unwrap();
    rest.edit_followup_message(
        app_id,
        token,
        MessageId::new(555),
        &MessagePayload::text("edited followup"),
    )
    .await
    .unwrap();
    rest.delete_followup_message(app_id, token, MessageId::new(555))
        .await
        .unwrap();

    let requests = server.take_requests();
    assert_eq!(requests.len(), 7);
    let encoded = "tok%2Babc.DEF-123_x~y";
    for request in &requests {
        assert_eq!(
            request.header("authorization"),
            None,
            "token routes must not send auth: {request:?}"
        );
    }

    // 0: callback
    assert_eq!(requests[0].method, "POST");
    assert_eq!(
        requests[0].path,
        format!("/api/bot/v10/interactions/900/{encoded}/callback")
    );
    assert_eq!(requests[0].query, "with_response=1");
    let body = requests[0].json();
    assert_eq!(body["type"], 4);
    assert_eq!(body["data"]["content"], "pong");
    assert_eq!(body["data"]["flags"], 1 << 6);
    assert_eq!(requests[0].header("content-type"), Some("application/json"));

    // 1: followup
    assert_eq!(requests[1].method, "POST");
    assert_eq!(
        requests[1].path,
        format!("/api/bot/v10/webhooks/{app_id}/{encoded}")
    );
    let query = requests[1].query_params();
    assert_eq!(query.get("wait").map(String::as_str), Some("true"));
    assert_eq!(
        query.get("with_components").map(String::as_str),
        Some("true")
    );
    assert_eq!(requests[1].json()["content"], "followup");

    // 2: get original
    assert_eq!(requests[2].method, "GET");
    assert_eq!(
        requests[2].path,
        format!("/api/bot/v10/webhooks/{app_id}/{encoded}/messages/@original")
    );

    // 3: edit original
    assert_eq!(requests[3].method, "PATCH");
    assert_eq!(
        requests[3].path,
        format!("/api/bot/v10/webhooks/{app_id}/{encoded}/messages/@original")
    );
    assert_eq!(requests[3].json()["content"], "edited");

    // 4: delete original
    assert_eq!(requests[4].method, "DELETE");
    assert_eq!(
        requests[4].path,
        format!("/api/bot/v10/webhooks/{app_id}/{encoded}/messages/@original")
    );

    // 5: edit followup
    assert_eq!(requests[5].method, "PATCH");
    assert_eq!(
        requests[5].path,
        format!("/api/bot/v10/webhooks/{app_id}/{encoded}/messages/555")
    );
    assert_eq!(requests[5].json()["content"], "edited followup");

    // 6: delete followup
    assert_eq!(requests[6].method, "DELETE");
    assert_eq!(
        requests[6].path,
        format!("/api/bot/v10/webhooks/{app_id}/{encoded}/messages/555")
    );
}

#[tokio::test]
async fn interaction_helpers_call_the_right_endpoints() {
    let server = MockHttpServer::start(vec![
        MockResponse::empty(204),
        MockResponse::empty(204),
        MockResponse::empty(204),
        MockResponse::empty(204),
        MockResponse::empty(204),
        MockResponse::json(200, MESSAGE_JSON),
        MockResponse::json(200, MESSAGE_JSON),
    ])
    .await;
    let rest = test_rest(&server);
    let interaction: Interaction = serde_json::from_str(
        r#"{
          "id": "77", "application_id": "9000000000000004", "type": 2, "token": "itok", "version": 1,
          "data": { "name": "ping", "type": 1 }
        }"#,
    )
    .unwrap();

    interaction
        .reply(&rest, &MessagePayload::text("pong"))
        .await
        .unwrap();
    interaction.defer(&rest, true).await.unwrap();
    interaction.defer_update(&rest).await.unwrap();
    interaction
        .update_message(&rest, &MessagePayload::text("updated"))
        .await
        .unwrap();
    interaction.delete_original(&rest).await.unwrap();
    interaction
        .followup(&rest, &MessagePayload::text("more"))
        .await
        .unwrap();
    interaction
        .edit_original(&rest, &MessagePayload::text("edited"))
        .await
        .unwrap();

    let requests = server.take_requests();
    assert_eq!(requests.len(), 7);
    assert_eq!(
        requests[0].path,
        "/api/bot/v10/interactions/77/itok/callback"
    );
    assert_eq!(requests[0].json()["type"], 4);
    assert_eq!(requests[1].json()["type"], 5);
    assert_eq!(requests[1].json()["data"]["flags"], 1 << 6);
    assert_eq!(requests[2].json()["type"], 6);
    assert_eq!(requests[3].json()["type"], 7);
    assert_eq!(requests[3].json()["data"]["content"], "updated");
    assert_eq!(requests[4].method, "DELETE");
    assert_eq!(
        requests[4].path,
        "/api/bot/v10/webhooks/9000000000000004/itok/messages/@original"
    );
    assert_eq!(requests[5].method, "POST");
    assert_eq!(
        requests[5].path,
        "/api/bot/v10/webhooks/9000000000000004/itok"
    );
    assert_eq!(requests[6].method, "PATCH");
    assert_eq!(
        requests[6].path,
        "/api/bot/v10/webhooks/9000000000000004/itok/messages/@original"
    );
    assert_eq!(requests[6].json()["content"], "edited");
    assert!(requests
        .iter()
        .all(|request| request.header("authorization").is_none()));
}

#[tokio::test]
async fn messages_channels_and_reactions_endpoints() {
    let server = MockHttpServer::start(vec![
        MockResponse::json(200, MESSAGE_JSON), // create_message
        MockResponse::json(200, format!("[{MESSAGE_JSON}]")), // channel_messages
        MockResponse::json(200, MESSAGE_JSON), // channel_message
        MockResponse::json(200, MESSAGE_JSON), // edit_message
        MockResponse::empty(204),              // delete_message
        MockResponse::empty(204),              // bulk_delete
        MockResponse::empty(204),              // typing
        MockResponse::empty(204),              // add_reaction 🔥
        MockResponse::empty(204),              // add_reaction pepe
        MockResponse::empty(204),              // remove_reaction
        MockResponse::json(200, "[]"),         // reactions
        MockResponse::empty(204),              // clear_emoji_reactions
        MockResponse::empty(204),              // pin
        MockResponse::empty(204),              // unpin
        MockResponse::json(200, format!("[{MESSAGE_JSON}]")), // pinned_messages
    ])
    .await;
    let rest = test_rest(&server);
    let channel = ChannelId::new(444);

    // create_message with components and embeds.
    let payload = MessagePayload::new()
        .content("pong")
        .embed(
            Embed::new()
                .title("t")
                .description("d")
                .color(color::CLIPPY_AMBER),
        )
        .components(vec![Component::action_row(vec![Component::primary(
            "btn",
            "Нажми",
        )])])
        .reply_to(MessageId::new(123));
    let message = rest.create_message(channel, &payload).await.unwrap();
    assert_eq!(message.id, MessageId::new(555));

    // history with pagination params
    let history = rest
        .channel_messages(channel, Some(50), Some(MessageId::new(600)), None, None)
        .await
        .unwrap();
    assert_eq!(history.len(), 1);

    // single message + edit + delete
    rest.channel_message(channel, MessageId::new(555))
        .await
        .unwrap();
    rest.edit_message(
        channel,
        MessageId::new(555),
        &MessagePayload::text("edited"),
    )
    .await
    .unwrap();
    rest.delete_message(channel, MessageId::new(555))
        .await
        .unwrap();

    // bulk delete + typing
    rest.bulk_delete_messages(channel, &[MessageId::new(1), MessageId::new(2)])
        .await
        .unwrap();
    rest.trigger_typing(channel).await.unwrap();

    // reactions (unicode and custom emoji are percent-encoded)
    rest.add_reaction(channel, MessageId::new(555), "🔥")
        .await
        .unwrap();
    rest.add_reaction(channel, MessageId::new(555), "pepe:123")
        .await
        .unwrap();
    rest.remove_reaction(channel, MessageId::new(555), "pepe:123")
        .await
        .unwrap();
    let users = rest
        .reactions(
            channel,
            MessageId::new(555),
            "pepe:123",
            Some(25),
            Some(UserId::new(100)),
        )
        .await
        .unwrap();
    assert!(users.is_empty());
    rest.clear_emoji_reactions(channel, MessageId::new(555), "🔥")
        .await
        .unwrap();
    rest.pin_message(channel, MessageId::new(555))
        .await
        .unwrap();
    rest.unpin_message(channel, MessageId::new(555))
        .await
        .unwrap();
    let pinned = rest.pinned_messages(channel, Some(10), None).await.unwrap();
    assert_eq!(pinned.len(), 1);

    let requests = server.take_requests();
    let summary: Vec<(String, String)> = requests
        .iter()
        .map(|request| (request.method.clone(), request.target.clone()))
        .collect();
    let p = "/api/bot/v10";
    assert_eq!(
        summary[0],
        ("POST".into(), format!("{p}/channels/444/messages"))
    );
    let create_body = requests[0].json();
    assert_eq!(create_body["content"], "pong");
    assert_eq!(create_body["message_reference"]["message_id"], "123");
    assert_eq!(create_body["embeds"][0]["color"], 0xF59E0B);
    assert_eq!(
        create_body["components"][0]["components"][0]["custom_id"],
        "btn"
    );

    assert_eq!(
        summary[1],
        (
            "GET".into(),
            format!("{p}/channels/444/messages?limit=50&before=600")
        )
    );
    assert_eq!(
        summary[2],
        ("GET".into(), format!("{p}/channels/444/messages/555"))
    );
    assert_eq!(
        summary[3],
        ("PATCH".into(), format!("{p}/channels/444/messages/555"))
    );
    assert_eq!(requests[3].json()["content"], "edited");
    assert_eq!(
        summary[4],
        ("DELETE".into(), format!("{p}/channels/444/messages/555"))
    );
    assert_eq!(
        summary[5],
        (
            "POST".into(),
            format!("{p}/channels/444/messages/bulk-delete")
        )
    );
    assert_eq!(
        requests[5].json(),
        serde_json::json!({ "messages": ["1", "2"] })
    );
    assert_eq!(
        summary[6],
        ("POST".into(), format!("{p}/channels/444/typing"))
    );
    assert_eq!(
        summary[7],
        (
            "PUT".into(),
            format!("{p}/channels/444/messages/555/reactions/%F0%9F%94%A5/@me")
        )
    );
    assert_eq!(
        summary[8],
        (
            "PUT".into(),
            format!("{p}/channels/444/messages/555/reactions/pepe%3A123/@me")
        )
    );
    assert_eq!(
        summary[9],
        (
            "DELETE".into(),
            format!("{p}/channels/444/messages/555/reactions/pepe%3A123/@me")
        )
    );
    assert_eq!(
        summary[10],
        (
            "GET".into(),
            format!("{p}/channels/444/messages/555/reactions/pepe%3A123?limit=25&after=100")
        )
    );
    assert_eq!(
        summary[11],
        (
            "DELETE".into(),
            format!("{p}/channels/444/messages/555/reactions/%F0%9F%94%A5")
        )
    );
    assert_eq!(
        summary[12],
        ("PUT".into(), format!("{p}/channels/444/messages/pins/555"))
    );
    assert_eq!(
        summary[13],
        (
            "DELETE".into(),
            format!("{p}/channels/444/messages/pins/555")
        )
    );
    assert_eq!(
        summary[14],
        (
            "GET".into(),
            format!("{p}/channels/444/messages/pins?limit=10")
        )
    );
    assert_eq!(requests.len(), 15);

    assert!(requests.iter().all(|request| {
        request.header("authorization") == Some("Bot secret-token")
            && (request.body.is_empty()
                || request.header("content-type") == Some("application/json"))
    }));
}

#[tokio::test]
async fn guilds_members_roles_and_bans_endpoints() {
    let guild_id = GuildId::new(333);
    let user_id = UserId::new(101);
    let server = MockHttpServer::start(vec![
        MockResponse::json(200, "[]"),
        MockResponse::ok(r#"{"id":"333","name":"Clippy"}"#),
        MockResponse::json(200, "[]"),
        MockResponse::ok(r#"{"id":"444","guild_id":"333","type":0,"name":"new"}"#),
        MockResponse::ok(r#"{"id":"444","guild_id":"333","type":0,"name":"edited"}"#),
        MockResponse::ok(r#"{"id":"444","guild_id":"333","type":0,"name":"edited"}"#),
        MockResponse::json(200, "[]"),
        MockResponse::ok(r#"{"guild_id":"333","user":{"id":"101","username":"u"},"roles":[]}"#),
        MockResponse::empty(204),
        MockResponse::ok(r#"{"id":"9","name":"role"}"#),
        MockResponse::ok(r#"{"id":"9","name":"role2"}"#),
        MockResponse::empty(204),
        MockResponse::empty(204),
        MockResponse::empty(204),
        MockResponse::ok(USER_JSON),
    ])
    .await;
    let rest = test_rest(&server);

    assert!(rest.current_user_guilds().await.unwrap().is_empty());
    assert_eq!(rest.guild(guild_id).await.unwrap().name, "Clippy");
    assert!(rest.guild_channels(guild_id).await.unwrap().is_empty());
    let created = rest
        .create_channel(guild_id, &serde_json::json!({"name":"new","type":0}))
        .await
        .unwrap();
    assert_eq!(created.name(), "new");
    let edited = rest
        .edit_channel(ChannelId::new(444), &serde_json::json!({"name":"edited"}))
        .await
        .unwrap();
    assert_eq!(edited.name(), "edited");
    let deleted = rest.delete_channel(ChannelId::new(444)).await.unwrap();
    assert_eq!(deleted.id, ChannelId::new(444));
    assert!(rest
        .guild_members(guild_id, Some(10), None)
        .await
        .unwrap()
        .is_empty());
    let member = rest.guild_member(guild_id, user_id).await.unwrap();
    assert_eq!(member.user_id(), Some(user_id));
    rest.remove_guild_member(guild_id, user_id).await.unwrap();
    assert_eq!(
        rest.create_guild_role(guild_id, &serde_json::json!({"name":"role"}))
            .await
            .unwrap()
            .name,
        "role"
    );
    assert_eq!(
        rest.edit_guild_role(
            guild_id,
            RoleId::new(9),
            &serde_json::json!({"name":"role2"})
        )
        .await
        .unwrap()
        .name,
        "role2"
    );
    rest.delete_guild_role(guild_id, RoleId::new(9))
        .await
        .unwrap();
    rest.ban_member(guild_id, user_id, Some(3600))
        .await
        .unwrap();
    rest.unban_member(guild_id, user_id).await.unwrap();
    let me = rest
        .request_json_raw::<User>(Method::GET, "/users/@me", &[], None)
        .await
        .unwrap();
    assert_eq!(me.username, "demo_bot");

    let requests = server.take_requests();
    let summary: Vec<(String, String)> = requests
        .iter()
        .map(|request| (request.method.clone(), request.target.clone()))
        .collect();
    let p = "/api/bot/v10";
    assert_eq!(
        summary[0],
        (
            "GET".into(),
            format!("{p}/users/@me/guilds?limit=200&with_counts=true")
        )
    );
    assert_eq!(summary[1], ("GET".into(), format!("{p}/guilds/333")));
    assert_eq!(
        summary[2],
        ("GET".into(), format!("{p}/guilds/333/channels"))
    );
    assert_eq!(
        summary[3],
        ("POST".into(), format!("{p}/guilds/333/channels"))
    );
    assert_eq!(
        requests[3].json(),
        serde_json::json!({"name":"new","type":0})
    );
    assert_eq!(summary[4], ("PATCH".into(), format!("{p}/channels/444")));
    assert_eq!(summary[5], ("DELETE".into(), format!("{p}/channels/444")));
    assert_eq!(
        summary[6],
        ("GET".into(), format!("{p}/guilds/333/members?limit=10"))
    );
    assert_eq!(
        summary[7],
        ("GET".into(), format!("{p}/guilds/333/members/101"))
    );
    assert_eq!(
        summary[8],
        ("DELETE".into(), format!("{p}/guilds/333/members/101"))
    );
    assert_eq!(summary[9], ("POST".into(), format!("{p}/guilds/333/roles")));
    assert_eq!(
        summary[10],
        ("PATCH".into(), format!("{p}/guilds/333/roles/9"))
    );
    assert_eq!(
        summary[11],
        ("DELETE".into(), format!("{p}/guilds/333/roles/9"))
    );
    assert_eq!(
        summary[12],
        ("PUT".into(), format!("{p}/guilds/333/bans/101"))
    );
    assert_eq!(
        requests[12].json(),
        serde_json::json!({"delete_message_seconds": 3600})
    );
    assert_eq!(
        summary[13],
        ("DELETE".into(), format!("{p}/guilds/333/bans/101"))
    );
    assert_eq!(summary[14], ("GET".into(), format!("{p}/users/@me")));
}

#[tokio::test]
async fn raw_escape_hatch_and_path_encoding() {
    let server = MockHttpServer::start(vec![
        MockResponse::ok(r#"{"ok":true}"#),
        MockResponse::ok(r#"{"value":42}"#),
    ])
    .await;
    let rest = test_rest(&server);

    let bytes = rest
        .request_raw(
            Method::POST,
            "/custom/route",
            &[("flag", "yes".to_string())],
            Some(br#"{"a":1}"#),
        )
        .await
        .unwrap();
    assert_eq!(&bytes[..], br#"{"ok":true}"#);
    #[derive(serde::Deserialize)]
    struct Custom {
        value: u64,
    }
    let custom: Custom = rest
        .request_json_raw(Method::GET, "/custom/value", &[], None)
        .await
        .unwrap();
    assert_eq!(custom.value, 42);

    let requests = server.take_requests();
    assert_eq!(requests[0].method, "POST");
    assert_eq!(requests[0].target, "/api/bot/v10/custom/route?flag=yes");
    assert_eq!(requests[0].json(), serde_json::json!({"a": 1}));
    assert_eq!(requests[1].method, "GET");
    assert_eq!(requests[1].target, "/api/bot/v10/custom/value");

    assert_eq!(encode_path_segment("a/b c"), "a%2Fb%20c");
}

#[tokio::test]
async fn sync_global_commands_only_writes_when_changed() {
    let app = ApplicationId::new(9000000000000004);
    let ping = Command::chat_input("ping", "Проверить задержку бота");
    let clippy = Command::chat_input("clippy", "Проверить текст сообщения")
        .option(CommandOption::string("text", "Текст для проверки").required(true));
    let remote_ping = r#"[
      {
        "id": "1", "application_id": "9000000000000004", "name": "ping",
        "description": "Проверить задержку бота", "type": 1, "options": [],
        "default_member_permissions": null, "nsfw": false, "version": "v1",
        "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-01T00:00:00Z",
        "server_id": null
      }
    ]"#;
    let remote_both = r#"[
      {
        "id": "1", "application_id": "9000000000000004", "name": "ping",
        "description": "Проверить задержку бота", "type": 1, "options": [],
        "nsfw": false, "version": "v1"
      },
      {
        "id": "2", "application_id": "9000000000000004", "name": "clippy",
        "description": "Проверить текст сообщения", "type": 1,
        "options": [
          { "type": 3, "name": "text", "description": "Текст для проверки", "required": true, "options": [] }
        ],
        "nsfw": false, "version": "v1"
      }
    ]"#;
    let put_response = format!("[{}, {}]", remote_ping_inner(), clippy_remote_inner());

    let server = MockHttpServer::start(vec![
        // 1) first sync: remote has only ping -> PUT with both commands
        MockResponse::ok(remote_ping),
        MockResponse::ok(put_response),
        // 2) second sync: remote already up to date -> no PUT
        MockResponse::ok(remote_both),
        // 3) third sync: a command was renamed -> PUT again
        MockResponse::ok(remote_both),
        MockResponse::ok(remote_both),
    ])
    .await;
    let rest = test_rest(&server);
    let commands = vec![ping.clone(), clippy.clone()];

    let report = rest.sync_global_commands(app, &commands).await.unwrap();
    assert_eq!(report.created, vec!["clippy".to_string()]);
    assert!(report.updated.is_empty());
    assert!(report.removed.is_empty());
    assert_eq!(report.unchanged, 1);
    assert!(report.applied);
    assert!(!report.is_up_to_date());

    let requests = server.take_requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(
        (requests[0].method.as_str(), requests[0].target.as_str()),
        ("GET", "/api/bot/v10/applications/9000000000000004/commands")
    );
    assert_eq!(
        (requests[1].method.as_str(), requests[1].target.as_str()),
        ("PUT", "/api/bot/v10/applications/9000000000000004/commands")
    );
    let put_body = requests[1].json();
    let put_commands = put_body.as_array().unwrap();
    assert_eq!(put_commands.len(), 2);
    assert_eq!(put_commands[0]["name"], "ping");
    assert_eq!(put_commands[1]["name"], "clippy");
    assert_eq!(put_commands[1]["options"][0]["name"], "text");
    assert_eq!(put_commands[1]["options"][0]["required"], true);
    assert!(
        put_commands[0].get("id").is_none(),
        "local definitions must not send server ids"
    );

    // Second sync: nothing changed -> only GET, no PUT.
    let report = rest.sync_global_commands(app, &commands).await.unwrap();
    assert!(report.is_up_to_date());
    assert!(!report.applied);
    assert_eq!(report.unchanged, 2);
    let requests = server.take_requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method, "GET");

    // Third sync: local "ping" description changed -> updated ping, PUT sent.
    let mut renamed = commands.clone();
    renamed[0].description = "Новое описание".into();
    let report = rest.sync_global_commands(app, &renamed).await.unwrap();
    assert_eq!(report.updated, vec!["ping".to_string()]);
    assert_eq!(report.unchanged, 1);
    assert!(report.applied);
    let requests = server.take_requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[1].method, "PUT");
    assert_eq!(requests[1].json()[0]["description"], "Новое описание");
}

fn remote_ping_inner() -> &'static str {
    r#"{
      "id": "1", "application_id": "9000000000000004", "name": "ping",
      "description": "Проверить задержку бота", "type": 1, "options": [],
      "nsfw": false, "version": "v1"
    }"#
}

fn clippy_remote_inner() -> String {
    r#"{
      "id": "2", "application_id": "9000000000000004", "name": "clippy",
      "description": "Проверить текст сообщения", "type": 1,
      "options": [
        { "type": 3, "name": "text", "description": "Текст для проверки", "required": true, "options": [] }
      ],
      "nsfw": false, "version": "v1"
    }"#
    .to_string()
}

#[tokio::test]
async fn sync_guild_commands_and_removals() {
    let app = ApplicationId::new(9000000000000004);
    let guild = GuildId::new(333);
    let local = vec![Command::chat_input("ping", "Проверить задержку")];
    let remote = r#"[
      { "id": "1", "name": "ping", "description": "Проверить задержку", "type": 1 },
      { "id": "2", "name": "old", "description": "Старая команда", "type": 1 }
    ]"#;

    let server = MockHttpServer::start(vec![
        MockResponse::ok(remote),
        MockResponse::ok(
            r#"[{"id":"1","name":"ping","description":"Проверить задержку","type":1}]"#,
        ),
    ])
    .await;
    let rest = test_rest(&server);

    let report = rest.sync_guild_commands(app, guild, &local).await.unwrap();
    assert_eq!(report.removed, vec!["old".to_string()]);
    assert_eq!(report.unchanged, 1);
    assert!(report.applied);
    assert!(!report.is_up_to_date());

    let requests = server.take_requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].method, "GET");
    assert_eq!(
        requests[0].target,
        "/api/bot/v10/applications/9000000000000004/guilds/333/commands"
    );
    assert_eq!(requests[1].method, "PUT");
    assert_eq!(
        requests[1].target,
        "/api/bot/v10/applications/9000000000000004/guilds/333/commands"
    );
    assert_eq!(requests[1].json().as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn sync_rejects_invalid_commands_before_any_request() {
    let server = MockHttpServer::start(vec![MockResponse::ok("[]")]).await;
    let rest = test_rest(&server);
    let invalid = vec![Command::chat_input("Bad Name", "desc")];
    let error = rest
        .sync_global_commands(ApplicationId::new(1), &invalid)
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Other(message) if message.contains("invalid command")));
    assert!(
        server.requests().is_empty(),
        "no request must be sent for invalid commands"
    );
    assert_eq!(server.remaining(), 1);
}

#[tokio::test]
async fn post_replay_requires_opt_in() {
    for (always, expected) in [(false, 1), (true, 2)] {
        let server = MockHttpServer::start(vec![
            MockResponse::empty(502),
            MockResponse::ok(MESSAGE_JSON),
        ])
        .await;
        let mut builder = Rest::builder("test")
            .base_url(server.base_url())
            .retry_base_delay(Duration::from_millis(1))
            .max_in_flight(1);
        if always {
            builder = builder.retry_policy(lolka::RetryPolicy::Always)
        }
        let rest = builder.build().unwrap();
        let result = rest
            .create_message(Id::new(444), &MessagePayload::text("pong"))
            .await;
        assert_eq!(result.is_ok(), always);
        assert_eq!(rest.metrics(), (expected, expected - 1));
        assert_eq!(server.requests().len(), expected as usize);
    }
}
#[tokio::test]
async fn history_is_lazy() {
    use futures_util::TryStreamExt;
    let server = MockHttpServer::start(vec![MockResponse::ok(format!("[{MESSAGE_JSON}]"))]).await;
    let rest = test_rest(&server);
    let pages = rest.message_pages(Id::new(444), 200);
    assert!(server.requests().is_empty());
    let all: Vec<_> = pages.try_collect().await.unwrap();
    assert_eq!(all[0][0].id.get(), 555);
    assert_eq!(server.requests().len(), 1);
}
