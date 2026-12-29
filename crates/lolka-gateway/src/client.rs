//! The high-level [`Client`]: REST + Gateway + cache + event handler.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use futures_util::{stream::FuturesUnordered, StreamExt};
use tokio::sync::{mpsc, oneshot, watch};

use crate::cache::Cache;
use crate::error::{Error, Result};
use crate::event::Event;
use crate::gateway::{run_gateway, Dispatch, GatewayConfig};
use crate::handler::{EventHandler, NoopHandler};
use crate::intents::Intents;
use crate::model::{IdentifyProperties, UpdatePresence};
use crate::rest::Rest;

/// Shared state passed to every [`EventHandler`] method.
///
/// Cloning a `Context` is cheap: the REST client and the cache are both
/// reference-counted handles.
#[derive(Clone)]
pub struct Context {
    rest: Rest,
    cache: Cache,
}

impl Context {
    /// Create a context from a REST client and a cache.
    pub fn new(rest: Rest, cache: Cache) -> Self {
        Self { rest, cache }
    }

    /// The REST client for calling the Lolka Bot API.
    pub fn rest(&self) -> &Rest {
        &self.rest
    }

    /// The in-memory cache, already updated with the current event.
    pub fn cache(&self) -> &Cache {
        &self.cache
    }

    /// The underlying `reqwest` HTTP client (shared with the REST client).
    pub fn http(&self) -> &reqwest::Client {
        self.rest.http()
    }
}

/// Configures and creates a [`Client`].
///
/// ```no_run
/// use lolka_gateway::{Client, Intents};
///
/// # fn build() -> lolka_gateway::Result<Client> {
/// let client = Client::builder("token")
///     .intents(Intents::GUILDS | Intents::GUILD_MESSAGES)
///     .build()?;
/// # Ok(client)
/// # }
/// ```
pub struct ClientBuilder {
    token: String,
    intents: Intents,
    shard: Option<(u64, u64)>,
    presence: Option<UpdatePresence>,
    properties: IdentifyProperties,
    large_threshold: Option<u16>,
    gateway_url: Option<String>,
    reconnect_base_delay: Duration,
    reconnect_max_delay: Duration,
    handler: Option<Arc<dyn EventHandler>>,
    rest: Option<Rest>,
    api_base: Option<String>,
    base_url: Option<String>,
    user_agent: Option<String>,
    dispatch: DispatchOptions,
    cache: Option<Cache>,
}

impl ClientBuilder {
    /// Start building a client for the given bot token.
    pub fn new(token: impl Into<String>) -> Self {
        Self {
            token: token.into(),
            intents: Intents::DEFAULT,
            shard: None,
            presence: None,
            properties: IdentifyProperties::default(),
            large_threshold: None,
            gateway_url: None,
            reconnect_base_delay: Duration::from_secs(1),
            reconnect_max_delay: Duration::from_secs(30),
            handler: None,
            rest: None,
            api_base: None,
            base_url: None,
            user_agent: None,
            cache: None,
            dispatch: Default::default(),
        }
    }

    /// Set the Gateway intents (default: [`Intents::DEFAULT`]).
    pub fn intents(mut self, intents: Intents) -> Self {
        self.intents = intents;
        self
    }

    /// Set the event handler.
    pub fn handler<H: EventHandler + 'static>(mut self, handler: H) -> Self {
        self.handler = Some(Arc::new(handler));
        self
    }

    /// Set the shard `(id, count)` sent with `IDENTIFY`. Omit it to receive all events.
    pub fn shard(mut self, id: u64, count: u64) -> Self {
        self.shard = Some((id, count));
        self
    }

    /// Set the initial presence sent with `IDENTIFY`.
    pub fn presence(mut self, presence: UpdatePresence) -> Self {
        self.presence = Some(presence);
        self
    }

    /// Set the connection properties sent with `IDENTIFY`.
    pub fn properties(mut self, properties: IdentifyProperties) -> Self {
        self.properties = properties;
        self
    }

    /// Set `large_threshold` (50–250) sent with `IDENTIFY`.
    pub fn large_threshold(mut self, large_threshold: u16) -> Self {
        self.large_threshold = Some(large_threshold);
        self
    }

    /// Override the Gateway URL (useful for mock servers; skips `GET /gateway/bot`).
    pub fn gateway(mut self, url: impl Into<String>) -> Self {
        self.gateway_url = Some(url.into());
        self
    }

    /// Base delay of the reconnect backoff (default: 1 second).
    pub fn reconnect_base_delay(mut self, delay: Duration) -> Self {
        self.reconnect_base_delay = delay;
        self
    }

    /// Maximum delay of the reconnect backoff (default: 30 seconds).
    pub fn reconnect_max_delay(mut self, delay: Duration) -> Self {
        self.reconnect_max_delay = delay;
        self
    }

    /// Use an existing REST client instead of creating one from the token.
    pub fn rest(mut self, rest: Rest) -> Self {
        self.rest = Some(rest);
        self
    }

    /// Set the Lolka API base without version (default: `https://lolka.app/api/bot`).
    pub fn api_base(mut self, api_base: impl Into<String>) -> Self {
        self.api_base = Some(api_base.into());
        self
    }

    /// Set the full API base URL including the version suffix.
    pub fn base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = Some(base_url.into());
        self
    }

    /// Set the `User-Agent` header of the REST client.
    pub fn user_agent(mut self, user_agent: impl Into<String>) -> Self {
        self.user_agent = Some(user_agent.into());
        self
    }

    /// Use an existing cache (its clones share data with the client).
    pub fn cache(mut self, cache: Cache) -> Self {
        self.cache = Some(cache);
        self
    }

    /// Configure event processing.
    pub fn dispatch(mut self, options: DispatchOptions) -> Self {
        self.dispatch = options;
        self
    }
    /// Install a command framework as the event handler.
    pub fn framework(self, framework: impl EventHandler + 'static) -> Self {
        self.handler(framework)
    }
    /// Build the client.
    pub fn build(self) -> Result<Client> {
        let rest = match self.rest {
            Some(rest) => rest,
            None => {
                let mut builder = Rest::builder(self.token);
                if let Some(api_base) = self.api_base {
                    builder = builder.api_base(api_base);
                }
                if let Some(base_url) = self.base_url {
                    builder = builder.base_url(base_url);
                }
                if let Some(user_agent) = self.user_agent {
                    builder = builder.user_agent(user_agent);
                }
                builder.build()?
            }
        };
        let cache = self.cache.unwrap_or_default();
        let handler: Arc<dyn EventHandler> = self
            .handler
            .unwrap_or_else(|| Arc::new(NoopHandler) as Arc<dyn EventHandler>);
        let config = GatewayConfig {
            intents: self.intents,
            shard: self.shard,
            presence: self.presence,
            gateway_url: self.gateway_url,
            large_threshold: self.large_threshold,
            properties: self.properties,
            reconnect_base_delay: self.reconnect_base_delay,
            reconnect_max_delay: self.reconnect_max_delay,
        };
        let context = Context::new(rest.clone(), cache.clone());
        Ok(Client {
            dispatch: self.dispatch,
            metrics: Default::default(),
            rest,
            cache,
            config: Arc::new(config),
            handler,
            context,
        })
    }
}

/// The high-level Lolka client.
///
/// A `Client` owns a REST client, a [`Cache`], the Gateway settings and an
/// [`EventHandler`]. Call [`Client::run`] (or [`Client::run_until`]) to connect
/// to the Gateway and start processing events.
#[derive(Clone)]
pub struct Client {
    dispatch: DispatchOptions,
    metrics: Arc<GatewayMetrics>,
    rest: Rest,
    cache: Cache,
    config: Arc<GatewayConfig>,
    handler: Arc<dyn EventHandler>,
    context: Context,
}

impl Client {
    /// Create a client with default settings and a no-op handler.
    pub fn new(token: impl Into<String>) -> Result<Self> {
        Self::builder(token).build()
    }

    /// Start configuring a client.
    pub fn builder(token: impl Into<String>) -> ClientBuilder {
        ClientBuilder::new(token)
    }

    /// The REST client.
    pub fn rest(&self) -> &Rest {
        &self.rest
    }

    /// The cache shared with the client.
    pub fn cache(&self) -> &Cache {
        &self.cache
    }

    /// A clone of the handler context (REST + cache).
    pub fn context(&self) -> Context {
        self.context.clone()
    }

    /// The Gateway configuration.
    pub fn config(&self) -> &GatewayConfig {
        &self.config
    }

    /// Connect to the Gateway and process events until the process receives
    /// Ctrl+C, the Gateway closes with a fatal code, or the handler fails.
    pub async fn run(self) -> Result<()> {
        self.run_until(shutdown_signal()).await
    }

    /// Like [`Client::run`], but stops gracefully when `shutdown` resolves.
    ///
    /// ```no_run
    /// # async fn demo() -> lolka_gateway::Result<()> {
    /// let client = lolka_gateway::Client::new("token")?;
    /// let (tx, rx) = tokio::sync::oneshot::channel::<()>();
    /// // ... call `tx.send(())` from somewhere to stop the bot.
    /// client
    ///     .run_until(async move {
    ///         let _ = rx.await;
    ///     })
    ///     .await
    /// # }
    /// ```
    pub async fn run_until<F: Future<Output = ()>>(self, shutdown: F) -> Result<()> {
        tokio::pin!(shutdown);
        let initial_url = match self.config.gateway_url.clone() {
            Some(url) => url,
            None => {
                let info = tokio::select! {info=self.rest.gateway_bot()=>info?,_=&mut shutdown=>return Ok(())};
                if info.url.is_empty() {
                    return Err(Error::Gateway(
                        "GET /gateway/bot returned an empty URL".into(),
                    ));
                }
                info.url
            }
        };

        let (sender, dispatch_rx) = mpsc::channel(
            self.dispatch
                .capacity
                .clamp(1, tokio::sync::Semaphore::MAX_PERMITS),
        );
        let dispatch_tx = DispatchSender {
            sender,
            metrics: self.metrics.clone(),
            overflow: self.dispatch.overflow,
        };
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let (done_tx, done_rx) = oneshot::channel();

        let gateway_task = tokio::spawn(run_gateway(
            (*self.config).clone(),
            self.rest.token().to_string(),
            initial_url,
            self.cache.clone(),
            dispatch_tx,
            shutdown_rx,
            done_tx,
        ));

        // A fatal Gateway exit starts the same drain deadline as an external
        // signal, even when a handler is currently blocked.
        let (stopped_tx, stopped_rx) = oneshot::channel();
        let work = async {
            let status = async {
                let result = into_client_result(done_rx.await);
                let _ = stopped_tx.send(());
                result
            };
            let ((), result) = tokio::join!(self.consume(dispatch_rx), status);
            match &result {
                Ok(()) => self.handler.shutdown(&self.context).await,
                Err(e) => self.handler.on_error(&self.context, e).await,
            }
            result
        };
        tokio::pin!(work);
        tokio::select! {
            result = &mut work => return result,
            _ = &mut shutdown => { let _ = shutdown_tx.send(true); }
            _ = stopped_rx => {}
        }
        match tokio::time::timeout(self.dispatch.shutdown_timeout, &mut work).await {
            Ok(result) => result,
            Err(_) => {
                gateway_task.abort();
                Err(Error::Gateway("shutdown deadline exceeded".into()))
            }
        }
    }

    /// Shared counters, including events refused at capacity.
    pub fn metrics(&self) -> Arc<GatewayMetrics> {
        self.metrics.clone()
    }

    async fn consume(&self, mut rx: mpsc::Receiver<Dispatch>) {
        let mut jobs = FuturesUnordered::new();
        let limit = match self.dispatch.mode {
            DispatchMode::Sequential => 1,
            DispatchMode::Concurrent { limit } | DispatchMode::PerGuild { limit } => limit.max(1),
        };
        let mut lanes = std::collections::HashSet::new();
        loop {
            let raw = tokio::select! {
                Some(key) = jobs.next(), if !jobs.is_empty() => {
                    lanes.remove(&key);
                    continue;
                }
                item = rx.recv(), if jobs.len() < limit => match item {
                    Some(raw) => raw,
                    None => break,
                }
            };
            let parsed = Event::from_dispatch(raw.name(), raw.data());
            let guild = match &parsed {
                Ok(Event::MessageCreate(m)) => Some(m.guild_id.map(|x| x.get())),
                Ok(Event::InteractionCreate(i)) => Some(i.guild_id.map(|x| x.get())),
                _ => None,
            };
            let key = guild.flatten().unwrap_or(0);
            let ordered = matches!(self.dispatch.mode, DispatchMode::PerGuild { .. });
            // Cache-changing events are barriers, so handlers see a consistent snapshot.
            while !jobs.is_empty() && (guild.is_none() || (ordered && lanes.contains(&key))) {
                if let Some(done) = jobs.next().await {
                    lanes.remove(&done);
                }
            }
            if guild.is_none() || limit == 1 {
                self.process(parsed).await;
            } else {
                lanes.insert(key);
                jobs.push(async move {
                    self.process(parsed).await;
                    key
                });
            }
        }
        while jobs.next().await.is_some() {}
    }
    async fn process(&self, event: Result<Event>) {
        let future = async {
            match event {
                Ok(event) => self.handle_event(event).await,
                Err(e) => self.handler.on_error(&self.context, &e).await,
            }
        };
        if let Some(timeout) = self.dispatch.handler_timeout {
            if tokio::time::timeout(timeout, future).await.is_err() {
                self.metrics.timeouts.fetch_add(1, Ordering::Relaxed);
                tracing::warn!("event handler timed out");
            }
        } else {
            future.await
        }
    }
    async fn handle_event(&self, event: Event) {
        self.cache.update(&event);
        let ctx = &self.context;
        match &event {
            Event::Ready(ready) => self.handler.ready(ctx, ready).await,
            Event::Resumed => self.handler.resumed(ctx).await,
            Event::GuildCreate(guild) => self.handler.guild_create(ctx, guild).await,
            Event::GuildUpdate(guild) => self.handler.guild_update(ctx, guild).await,
            Event::GuildDelete(event) => self.handler.guild_delete(ctx, event).await,
            Event::ChannelCreate(channel) => self.handler.channel_create(ctx, channel).await,
            Event::ChannelUpdate(channel) => self.handler.channel_update(ctx, channel).await,
            Event::ChannelDelete(channel) => self.handler.channel_delete(ctx, channel).await,
            Event::GuildMemberAdd(member) => self.handler.guild_member_add(ctx, member).await,
            Event::GuildMemberUpdate(member) => self.handler.guild_member_update(ctx, member).await,
            Event::GuildMemberRemove(event) => self.handler.guild_member_remove(ctx, event).await,
            Event::GuildRoleCreate(event) => self.handler.guild_role_create(ctx, event).await,
            Event::GuildRoleUpdate(event) => self.handler.guild_role_update(ctx, event).await,
            Event::GuildRoleDelete(event) => self.handler.guild_role_delete(ctx, event).await,
            Event::MessageCreate(message) => self.handler.message_create(ctx, message).await,
            Event::MessageUpdate(event) => self.handler.message_update(ctx, event).await,
            Event::MessageDelete(event) => self.handler.message_delete(ctx, event).await,
            Event::MessageDeleteBulk(_) => {}
            Event::InteractionCreate(interaction) => {
                self.handler.interaction_create(ctx, interaction).await
            }
            Event::UserUpdate(user) => self.handler.user_update(ctx, user).await,
            Event::Raw { .. } => {}
        }
        self.handler.on_event(ctx, &event).await;
    }
}

fn into_client_result(
    result: std::result::Result<Result<()>, oneshot::error::RecvError>,
) -> Result<()> {
    match result {
        Ok(result) => result,
        Err(_) => Err(Error::Gateway("gateway task stopped unexpectedly".into())),
    }
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("shutdown signal received");
}

use std::sync::atomic::{AtomicU64, Ordering};
/// Execution policy for messages and interactions.
#[derive(Clone, Copy, Debug, Default)]
pub enum DispatchMode {
    /// Strict event order.
    #[default]
    Sequential,
    /// Independent handlers.
    Concurrent {
        /// Maximum active handlers.
        limit: usize,
    },
    /// Preserve order within a guild. Direct messages share a lane.
    PerGuild {
        /// Maximum active guilds.
        limit: usize,
    },
}
/// What to do when the dispatcher is overloaded.
#[derive(Clone, Copy, Debug, Default)]
pub enum Overflow {
    /// Surface a fatal error instead of silently losing events.
    #[default]
    Stop,
    /// Discard newest event and count it.
    DropNewest,
}
/// Dispatcher settings.
#[derive(Clone, Debug)]
pub struct DispatchOptions {
    /// Buffered events, default 1024.
    pub capacity: usize,
    /// Queue overload policy.
    pub overflow: Overflow,
    /// Handler scheduling.
    pub mode: DispatchMode,
    /// Optional cancellation deadline per handler.
    pub handler_timeout: Option<Duration>,
    /// Time to drain and finish after an external shutdown request.
    pub shutdown_timeout: Duration,
}
impl Default for DispatchOptions {
    fn default() -> Self {
        Self {
            capacity: 1024,
            overflow: Overflow::Stop,
            mode: DispatchMode::Sequential,
            handler_timeout: None,
            shutdown_timeout: Duration::from_secs(5),
        }
    }
}
/// Cumulative Gateway metrics.
#[derive(Default)]
pub struct GatewayMetrics {
    /// Maximum observed queue occupancy.
    pub high_water: AtomicU64,
    /// Rejected events.
    pub overflow: AtomicU64,
    /// Handlers cancelled by deadline.
    pub timeouts: AtomicU64,
    /// Reconnect attempts.
    pub reconnects: AtomicU64,
}
pub(crate) struct DispatchSender {
    sender: mpsc::Sender<Dispatch>,
    pub metrics: Arc<GatewayMetrics>,
    overflow: Overflow,
}
impl DispatchSender {
    pub fn push(&self, item: Dispatch) -> Result<bool> {
        match self.sender.try_reserve() {
            Ok(slot) => {
                self.metrics.high_water.fetch_max(
                    (self.sender.max_capacity() - self.sender.capacity()) as u64,
                    Ordering::Relaxed,
                );
                slot.send(item);
                Ok(true)
            }
            Err(mpsc::error::TrySendError::Closed(_)) => Ok(false),
            Err(mpsc::error::TrySendError::Full(_)) => {
                self.metrics.overflow.fetch_add(1, Ordering::Relaxed);
                match self.overflow {
                    Overflow::Stop => Err(Error::Gateway("dispatch queue full".into())),
                    Overflow::DropNewest => Ok(true),
                }
            }
        }
    }
}
