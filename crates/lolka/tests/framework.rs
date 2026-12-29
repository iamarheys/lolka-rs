#![cfg(feature = "framework")]
use lolka::{command, CommandContext, Framework, Result};
#[command(name = "echo", description = "Test arguments")]
async fn echo(
    ctx: CommandContext,
    #[description("Message")] text: String,
    private: Option<bool>,
) -> Result<()> {
    if private.unwrap_or(false) {
        ctx.ephemeral(text).await
    } else {
        ctx.reply(text).await
    }
}
#[test]
fn registration_and_validation() {
    let defs = Framework::new()
        .subcommand("tools", "Utilities", echo())
        .definitions()
        .unwrap();
    assert_eq!(defs[0].options[0].options[0].description, "Message");
    assert!(Framework::new()
        .command(echo)
        .command(echo)
        .definitions()
        .is_err());
}
#[cfg(feature = "test-utils")]
#[tokio::test]
async fn route_and_cooldown() {
    use lolka::{
        testing::{MockClient, MockResponse},
        Scope,
    };
    let f = Framework::new()
        .route(echo().cooldown(Scope::Guild, std::time::Duration::from_secs(5)))
        .middleware(|_| async { Ok(()) })
        .on_error(|ctx, _| async move { ctx.ephemeral("wait").await });
    let client = MockClient::new(f, vec![MockResponse::empty(204), MockResponse::empty(204)]).await;
    let i = serde_json::from_value(serde_json::json!({
    "id":"1","application_id":"2","type":2,"token":"mock","guild_id":"4",
    "data":{"name":"echo","type":1,"options":[{"name":"text","type":3,"value":"hello"}]}
    }))
    .unwrap();
    client.dispatch_interaction(&i).await;
    client.assert_reply("hello");
    client.dispatch_interaction(&i).await;
    client.assert_reply("wait");
}

#[cfg(feature = "test-utils")]
mod typed {
    use lolka::prelude::*;
    use lolka::testing::{MockClient, MockResponse};
    use serde_json::json;
    #[command(description = "Resolve a typed option")]
    async fn inspect(
        ctx: CommandContext,
        user: User,
        role: RoleId,
        limit: u8,
        destination: Option<ChannelId>,
    ) -> Result<()> {
        ctx.ephemeral(format!(
            "{} {} {limit} {destination:?}",
            user.username, role
        ))
        .await
    }
    #[tokio::test]
    async fn resolved_user_and_optional_channel() {
        let router = Framework::new()
            .command(inspect)
            .on_error(|ctx, _| async move { ctx.ephemeral("invalid").await });
        let defs = router.definitions().unwrap();
        let kinds = defs[0].options.iter().map(|o| o.kind).collect::<Vec<_>>();
        assert_eq!(
            kinds,
            [
                CommandOptionType::User,
                CommandOptionType::Role,
                CommandOptionType::Integer,
                CommandOptionType::Channel
            ]
        );
        let mock = MockClient::new(router, vec![MockResponse::empty(204); 4]).await;
        for (value, kind, expected) in [
            (255, 4, "Alice 88 255 None"),
            (-1, 4, "invalid"),
            (256, 4, "invalid"),
            (1, 10, "invalid"),
        ] {
            let interaction=serde_json::from_value(json!({
"id":"1","type":2,"token":"mock","application_id":"2","data":{
"name":"inspect","type":1,
"resolved":{"users":{"42":{"id":"42","username":"Alice"}}},
"options":[{"name":"user","type":6,"value":"42"},{"name":"role","type":8,"role_id":"88"},{"name":"limit","type":kind,"value":value}]
}
})).unwrap();
            mock.dispatch_interaction(&interaction).await;
            mock.assert_reply(expected);
        }
        assert_eq!(mock.server.requests().len(), 4);
    }
    #[test]
    fn id_and_object_parsing() {
        let interaction:Interaction=serde_json::from_value(json!({
"id":"1","type":2,"token":"mock","data":{"resolved":{"attachments":{"33":{"id":"33","filename":"x.txt"}}}}
})).unwrap();
        let value: InteractionOption =
            serde_json::from_value(json!({"name":"file","type":11,"value":"33"})).unwrap();
        assert_eq!(
            Attachment::parse(&value, &interaction).unwrap().filename,
            "x.txt"
        );
        assert_eq!(AttachmentId::parse(&value, &interaction).unwrap().get(), 33);
    }
}
