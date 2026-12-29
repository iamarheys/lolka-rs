//! Inspect generated registration metadata offline.
use lolka::prelude::*;
#[command(description = "Show a member and optional destination")]
async fn inspect(
    ctx: CommandContext,
    user: UserId,
    channel: Option<ChannelId>,
    count: Option<u16>,
) -> Result<()> {
    ctx.ephemeral(format!(
        "User {user}, channel {channel:?}, count {}",
        count.unwrap_or(1)
    ))
    .await
}
fn main() -> Result<()> {
    let commands = Framework::new()
        .subcommand("tools", "Utilities", inspect())
        .definitions()?;
    println!("{}", serde_json::to_string_pretty(&commands).unwrap());
    Ok(())
}
