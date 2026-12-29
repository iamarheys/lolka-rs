use lolka_framework::*;
#[command(sdk = "::lolka_framework", description = "Direct crate invocation")]
async fn check(ctx: CommandContext, user: UserId) -> Result<()> {
    ctx.ephemeral(user.to_string()).await
}
#[test]
fn standalone_macro() {
    assert_eq!(check().definition.options[0].kind, CommandOptionType::User);
}
