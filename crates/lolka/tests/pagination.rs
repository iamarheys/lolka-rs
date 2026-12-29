//! Automatic pagination helpers against a scripted local REST server.

mod common;

use std::time::Duration;

use common::{MockHttpServer, MockResponse};
use lolka::prelude::*;
use lolka::rest::encode_path_segment;

fn test_rest(server: &MockHttpServer) -> Rest {
    Rest::builder("secret-token")
        .base_url(server.base_url())
        .max_retries(0)
        .rate_limit_margin(Duration::ZERO)
        .build()
        .expect("build rest")
}

fn json_array(items: impl Iterator<Item = String>) -> String {
    format!("[{}]", items.collect::<Vec<_>>().join(","))
}

#[tokio::test]
async fn automatic_pagination_walks_all_pages_and_honours_limits() {
    let first_messages = json_array((0..100u64).map(|index| {
        format!(
            r#"{{"id":"{}","channel_id":"444","content":"m{}"}}"#,
            1000 - index,
            1000 - index
        )
    }));
    // A shorter final page completes the requested limit of 150.
    let last_messages = json_array((0..50u64).map(|index| {
        format!(
            r#"{{"id":"{}","channel_id":"444","content":"m{}"}}"#,
            900 - index,
            900 - index
        )
    }));
    let first_members = json_array(
        (1..=1000u64)
            .map(|id| format!(r#"{{"user":{{"id":"{id}","username":"u{id}"}},"roles":[]}}"#)),
    );
    let last_members = json_array(
        (1001..=1002u64)
            .map(|id| format!(r#"{{"user":{{"id":"{id}","username":"u{id}"}},"roles":[]}}"#)),
    );
    let first_users =
        json_array((1..=100u64).map(|id| format!(r#"{{"id":"{id}","username":"u{id}"}}"#)));
    let last_users =
        json_array((101..=101u64).map(|id| format!(r#"{{"id":"{id}","username":"u{id}"}}"#)));
    let first_guilds =
        json_array((1..=200u64).map(|id| format!(r#"{{"id":"{id}","name":"g{id}"}}"#)));
    let last_guilds =
        json_array((201..=201u64).map(|id| format!(r#"{{"id":"{id}","name":"g{id}"}}"#)));

    let server = MockHttpServer::start(vec![
        MockResponse::json(200, first_messages),
        MockResponse::json(200, last_messages),
        MockResponse::json(200, first_members),
        MockResponse::json(200, last_members),
        MockResponse::json(200, first_users),
        MockResponse::json(200, last_users),
        MockResponse::json(200, first_guilds),
        MockResponse::json(200, last_guilds),
    ])
    .await;
    let rest = test_rest(&server);
    let channel = ChannelId::new(444);
    let guild = GuildId::new(333);
    let message = MessageId::new(555);

    // A zero limit is a pure no-op and must not hit the API.
    assert!(rest.recent_messages(channel, 0).await.unwrap().is_empty());
    assert!(server.requests().is_empty());

    let messages = rest.recent_messages(channel, 150).await.unwrap();
    assert_eq!(messages.len(), 150);
    assert_eq!(messages.first().unwrap().id, MessageId::new(1000));
    assert_eq!(messages[99].id, MessageId::new(901));
    assert_eq!(messages.last().unwrap().id, MessageId::new(851));
    assert_eq!(messages[0].content, "m1000");

    let members = rest.all_guild_members(guild).await.unwrap();
    assert_eq!(members.len(), 1002);
    assert_eq!(
        members.first().and_then(Member::user_id),
        Some(UserId::new(1))
    );
    assert_eq!(
        members.last().and_then(Member::user_id),
        Some(UserId::new(1002))
    );

    let users = rest
        .all_reaction_users(channel, message, "👍")
        .await
        .unwrap();
    assert_eq!(users.len(), 101);
    assert_eq!(users.first().unwrap().id, UserId::new(1));
    assert_eq!(users.last().unwrap().id, UserId::new(101));

    let guilds = rest.all_current_user_guilds(false).await.unwrap();
    assert_eq!(guilds.len(), 201);
    assert_eq!(guilds.first().unwrap().id, GuildId::new(1));
    assert_eq!(guilds.last().unwrap().id, GuildId::new(201));
    assert_eq!(server.remaining(), 0);

    let requests = server.take_requests();
    assert_eq!(requests.len(), 8);
    let p = "/api/bot/v10";
    let targets: Vec<&str> = requests
        .iter()
        .map(|request| request.target.as_str())
        .collect();
    assert_eq!(
        targets,
        vec![
            format!("{p}/channels/444/messages?limit=100"),
            format!("{p}/channels/444/messages?limit=50&before=901"),
            format!("{p}/guilds/333/members?limit=1000"),
            format!("{p}/guilds/333/members?limit=1000&after=1000"),
            format!(
                "{p}/channels/444/messages/555/reactions/{}?limit=100",
                encode_path_segment("👍")
            ),
            format!(
                "{p}/channels/444/messages/555/reactions/{}?limit=100&after=100",
                encode_path_segment("👍")
            ),
            format!("{p}/users/@me/guilds?limit=200&with_counts=false"),
            format!("{p}/users/@me/guilds?limit=200&with_counts=false&after=200"),
        ]
    );
    assert!(requests.iter().all(|request| request.method == "GET"));
}

#[tokio::test]
async fn recent_messages_stops_at_end_of_history_before_the_limit() {
    let first = json_array((0..100u64).map(|index| {
        format!(
            r#"{{"id":"{}","channel_id":"444","content":"m{}"}}"#,
            1000 - index,
            1000 - index
        )
    }));
    let second = json_array((0..50u64).map(|index| {
        format!(
            r#"{{"id":"{}","channel_id":"444","content":"m{}"}}"#,
            900 - index,
            900 - index
        )
    }));
    let server = MockHttpServer::start(vec![
        MockResponse::json(200, first),
        MockResponse::json(200, second),
    ])
    .await;
    let rest = test_rest(&server);

    let messages = rest
        .recent_messages(ChannelId::new(444), 250)
        .await
        .unwrap();
    assert_eq!(messages.len(), 150);
    assert_eq!(messages.last().unwrap().id, MessageId::new(851));
    let requests = server.take_requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(
        requests[1].target,
        "/api/bot/v10/channels/444/messages?limit=100&before=901"
    );
}
