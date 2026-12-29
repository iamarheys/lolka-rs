//! Register a ping command in a dedicated development guild.
use lolka::{command, Client, CommandContext, Framework, Id, Result};
#[command(description = "Check bot availability")]
async fn ping(ctx: CommandContext) -> Result<()> {
    ctx.ephemeral("pong").await
}
#[tokio::main]
async fn main() -> Result<()> {
    let guild = std::env::var("LOLKA_DEV_GUILD")
        .expect("development guild")
        .parse()
        .expect("numeric guild id");
    let framework = Framework::new()
        .command(ping)
        .auto_sync(Some(Id::new(guild)));
    Client::builder(std::env::var("LOLKA_TOKEN").expect("token"))
        .framework(framework)
        .build()?
        .run()
        .await
}
