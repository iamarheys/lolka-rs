//! Slash commands, routing and shared checks.
use crate::prelude::*;
use parking_lot::Mutex;
use std::{
    collections::HashMap,
    future::Future,
    pin::Pin,
    sync::Arc,
    time::{Duration, Instant},
};
/// Owned context for a slash invocation.
#[derive(Clone)]
pub struct CommandContext {
    /// Shared client state.
    pub context: Context,
    /// Original invocation.
    pub interaction: Arc<Interaction>,
}
impl CommandContext {
    /// Wrap an incoming interaction.
    pub fn new(ctx: &Context, i: &Interaction) -> Self {
        Self {
            context: ctx.clone(),
            interaction: Arc::new(i.clone()),
        }
    }
    /// Send a full initial response.
    pub async fn respond(&self, p: &MessagePayload) -> Result<()> {
        self.interaction.reply(self.context.rest(), p).await
    }
    /// Respond publicly.
    pub async fn reply(&self, s: impl Into<String>) -> Result<()> {
        self.respond(&MessagePayload::text(s)).await
    }
    /// Respond privately.
    pub async fn ephemeral(&self, s: impl Into<String>) -> Result<()> {
        self.respond(&MessagePayload::text(s).ephemeral(true)).await
    }
    /// Defer a public response.
    pub async fn defer(&self) -> Result<()> {
        self.interaction.defer(self.context.rest(), false).await
    }
    /// Edit the original response.
    pub async fn edit_response(&self, s: impl Into<String>) -> Result<Message> {
        self.interaction
            .edit_original(self.context.rest(), &MessagePayload::text(s))
            .await
    }
    /// Send another message.
    pub async fn followup(&self, s: impl Into<String>) -> Result<Message> {
        self.interaction
            .followup(self.context.rest(), &MessagePayload::text(s))
            .await
    }
}
/// Scope of a command rate limit.
#[derive(Clone, Copy)]
pub enum Scope {
    /// Per caller.
    User,
    /// Per channel.
    Channel,
    /// Per server.
    Guild,
}
type Job = Pin<Box<dyn Future<Output = Result<()>> + Send>>;
type Action = Arc<dyn Fn(CommandContext) -> Job + Send + Sync>;
/// A command definition bound to an async handler.
pub struct Route {
    /// Registration metadata.
    pub definition: Command,
    action: Action,
    cooldown: Option<(Scope, Duration)>,
    used: Mutex<HashMap<u64, Instant>>,
}
impl Route {
    /// Bind an existing command.
    pub fn new<F, Fut>(definition: Command, f: F) -> Self
    where
        F: Fn(CommandContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<()>> + Send + 'static,
    {
        Self {
            definition,
            action: Arc::new(move |ctx| Box::pin(f(ctx))),
            cooldown: None,
            used: Default::default(),
        }
    }
    /// Set a minimum interval between calls.
    pub fn cooldown(mut self, scope: Scope, d: Duration) -> Self {
        self.cooldown = Some((scope, d));
        self
    }
    /// Set registration and runtime guild permissions.
    pub fn permissions(mut self, p: Permissions) -> Self {
        self.definition.default_member_permissions = Some(p);
        self
    }
    fn check(&self, c: &CommandContext) -> Result<()> {
        let i = &c.interaction;
        if let Some(p) = self.definition.default_member_permissions {
            let actual = i
                .guild_id
                .zip(i.user_id())
                .and_then(|(g, u)| c.context.cache().member_permissions(g, u));
            if !actual.is_some_and(|a| a.contains(p)) {
                return Err(Error::other("missing guild permissions"));
            }
        }
        if let Some((scope, d)) = self.cooldown {
            let id = match scope {
                Scope::User => i.user_id().map(|x| x.get()),
                Scope::Channel => i.channel_id().map(|x| x.get()),
                Scope::Guild => i.guild_id.map(|x| x.get()),
            }
            .ok_or_else(|| Error::other("missing cooldown scope"))?;
            let mut used = self.used.lock();
            if used.get(&id).is_some_and(|t| t.elapsed() < d) {
                return Err(Error::other("command on cooldown"));
            }
            if used.len() >= 1024 && used.len().is_multiple_of(256) {
                used.retain(|_, t| t.elapsed() < d)
            }
            used.insert(id, Instant::now());
        }
        Ok(())
    }
}
type ErrorHook = Arc<dyn Fn(CommandContext, Error) -> Job + Send + Sync>;
/// Slash command event handler. Synchronization is opt-in because it replaces commands.
#[derive(Default)]
pub struct Framework {
    routes: Vec<(Option<(String, String)>, Route)>,
    checks: Vec<Action>,
    error: Option<ErrorHook>,
    sync: Option<Option<Id<GuildMarker>>>,
}
impl Framework {
    /// Empty router.
    pub fn new() -> Self {
        Self::default()
    }
    /// Add a macro-generated command.
    pub fn command(self, f: impl FnOnce() -> Route) -> Self {
        self.route(f())
    }
    /// Register a configured route.
    pub fn route(mut self, r: Route) -> Self {
        self.routes.push((None, r));
        self
    }
    /// Add a slash subcommand under a shared parent.
    pub fn subcommand(mut self, name: &str, description: &str, r: Route) -> Self {
        self.routes
            .push((Some((name.into(), description.into())), r));
        self
    }
    /// Run a fallible asynchronous check before each command.
    pub fn middleware<F, Fut>(mut self, f: F) -> Self
    where
        F: Fn(CommandContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<()>> + Send + 'static,
    {
        self.checks.push(Arc::new(move |c| Box::pin(f(c))));
        self
    }
    /// Handle command failures centrally.
    pub fn on_error<F, Fut>(mut self, f: F) -> Self
    where
        F: Fn(CommandContext, Error) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<()>> + Send + 'static,
    {
        self.error = Some(Arc::new(move |c, e| Box::pin(f(c, e))));
        self
    }
    /// On READY reconcile all commands globally (None) or in one guild.
    pub fn auto_sync(mut self, guild: Option<Id<GuildMarker>>) -> Self {
        self.sync = Some(guild);
        self
    }
    /// Validate and collect registration definitions.
    pub fn definitions(&self) -> Result<Vec<Command>> {
        let mut out: Vec<Command> = vec![];
        for (parent, r) in &self.routes {
            let d = &r.definition;
            if let Some((name, desc)) = parent {
                let idx = out.iter().position(|v| v.name == *name).unwrap_or_else(|| {
                    out.push(Command::chat_input(name, desc));
                    out.len() - 1
                });
                let root = &mut out[idx];
                if root.description != *desc
                    || root.options.iter().any(|o| o.name == d.name)
                    || self
                        .routes
                        .iter()
                        .any(|(p, r)| p.is_none() && r.definition.name == *name)
                {
                    return Err(Error::other("conflicting subcommands"));
                }
                root.options.push(CommandOption::subcommand(
                    &d.name,
                    &d.description,
                    d.options.clone(),
                ));
            } else {
                if out.iter().any(|v| v.name == d.name) {
                    return Err(Error::other("duplicate command"));
                }
                out.push(d.clone());
            }
        }
        for d in &out {
            d.validate().map_err(|e| Error::other(e.to_string()))?
        }
        Ok(out)
    }
    /// Execute one interaction. Returns false for unregistered interactions.
    pub async fn dispatch(&self, c: CommandContext) -> Result<bool> {
        let i = &c.interaction;
        if i.kind != InteractionType::ApplicationCommand {
            return Ok(false);
        }
        let Some(name) = i.command_name() else {
            return Ok(false);
        };
        let sub = i.subcommand().map(|o| o.name.as_str());
        let Some((_, r)) = self.routes.iter().find(|(parent, r)| match parent {
            None => sub.is_none() && r.definition.name == name,
            Some((p, _)) => p == name && sub == Some(r.definition.name.as_str()),
        }) else {
            return Ok(false);
        };
        let result = async {
            for check in &self.checks {
                check(c.clone()).await?
            }
            r.check(&c)?;
            (r.action)(c.clone()).await
        }
        .await;
        if let Err(e) = result {
            if let Some(h) = &self.error {
                h(c, e).await?
            } else {
                return Err(e);
            }
        }
        Ok(true)
    }
    async fn sync(&self, c: &Context, r: &Ready) -> Result<()> {
        let Some(scope) = self.sync else {
            return Ok(());
        };
        let id = r
            .application_id()
            .or_else(|| c.cache().application_id())
            .ok_or_else(|| Error::other("missing application id"))?;
        let defs = self.definitions()?;
        if defs.is_empty() {
            return Err(Error::other("empty command list"));
        }
        match scope {
            None => c.rest().sync_global_commands(id, &defs).await?,
            Some(g) => c.rest().sync_guild_commands(id, g, &defs).await?,
        };
        Ok(())
    }
}
#[async_trait]
impl EventHandler for Framework {
    async fn ready(&self, c: &Context, r: &Ready) {
        if let Err(e) = self.sync(c, r).await {
            EventHandler::on_error(self, c, &e).await
        }
    }
    async fn interaction_create(&self, c: &Context, i: &Interaction) {
        if let Err(e) = self.dispatch(CommandContext::new(c, i)).await {
            EventHandler::on_error(self, c, &e).await
        }
    }
    async fn on_error(&self, _: &Context, e: &Error) {
        tracing::error!(%e,"framework error")
    }
}
