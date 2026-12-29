//! The [`EventHandler`] trait.
//!
//! Implement only the methods you care about: every method has a default
//! no-op implementation. Use `#[lolka::async_trait]` on your `impl` block.

use async_trait::async_trait;

use crate::client::Context;
use crate::error::Error;
use crate::event::Event;
use crate::model::*;

/// Receives Gateway events from a [`Client`](crate::Client).
///
/// By default handlers run sequentially after cache updates. Configure
/// [`DispatchOptions`](crate::DispatchOptions) for concurrent message and
/// interaction handling. Gateway heartbeats run independently of handlers.
/// Use blocking workers for CPU-intensive operations.
#[async_trait]
pub trait EventHandler: Send + Sync {
    /// `READY` — the session is established and the bot user is known.
    async fn ready(&self, _ctx: &Context, _ready: &Ready) {}

    /// `RESUMED` — the session was resumed after a reconnect.
    async fn resumed(&self, _ctx: &Context) {}

    /// `GUILD_CREATE` — a guild became available.
    async fn guild_create(&self, _ctx: &Context, _guild: &Guild) {}

    /// `GUILD_UPDATE` — a guild was updated.
    async fn guild_update(&self, _ctx: &Context, _guild: &Guild) {}

    /// `GUILD_DELETE` — the bot was removed from a guild, or the guild is unavailable.
    async fn guild_delete(&self, _ctx: &Context, _event: &GuildDeleteEvent) {}

    /// `CHANNEL_CREATE`.
    async fn channel_create(&self, _ctx: &Context, _channel: &Channel) {}

    /// `CHANNEL_UPDATE`.
    async fn channel_update(&self, _ctx: &Context, _channel: &Channel) {}

    /// `CHANNEL_DELETE`.
    async fn channel_delete(&self, _ctx: &Context, _channel: &Channel) {}

    /// `GUILD_MEMBER_ADD`.
    async fn guild_member_add(&self, _ctx: &Context, _member: &Member) {}

    /// `GUILD_MEMBER_UPDATE`.
    async fn guild_member_update(&self, _ctx: &Context, _member: &Member) {}

    /// `GUILD_MEMBER_REMOVE`.
    async fn guild_member_remove(&self, _ctx: &Context, _event: &MemberRemoveEvent) {}

    /// `GUILD_ROLE_CREATE`.
    async fn guild_role_create(&self, _ctx: &Context, _event: &RoleEvent) {}

    /// `GUILD_ROLE_UPDATE`.
    async fn guild_role_update(&self, _ctx: &Context, _event: &RoleEvent) {}

    /// `GUILD_ROLE_DELETE`.
    async fn guild_role_delete(&self, _ctx: &Context, _event: &RoleDeleteEvent) {}

    /// `MESSAGE_CREATE`.
    async fn message_create(&self, _ctx: &Context, _message: &Message) {}

    /// `MESSAGE_UPDATE`.
    async fn message_update(&self, _ctx: &Context, _event: &MessageUpdateEvent) {}

    /// `MESSAGE_DELETE`.
    async fn message_delete(&self, _ctx: &Context, _event: &MessageDeleteEvent) {}

    /// `INTERACTION_CREATE`.
    async fn interaction_create(&self, _ctx: &Context, _interaction: &Interaction) {}

    /// `USER_UPDATE` for the bot user.
    async fn user_update(&self, _ctx: &Context, _user: &User) {}

    /// Called for every event after the typed handler method.
    ///
    /// This is the place to observe events that do not have a dedicated method
    /// (or `Event::Raw` for events that are not typed yet).
    async fn on_event(&self, _ctx: &Context, _event: &Event) {}

    /// Called when an event could not be parsed or the Gateway stopped with an error.
    async fn on_error(&self, _ctx: &Context, _error: &Error) {}

    /// Called once when the client shuts down gracefully.
    async fn shutdown(&self, _ctx: &Context) {}
}

/// An [`EventHandler`] that ignores every event.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoopHandler;

#[async_trait]
impl EventHandler for NoopHandler {}
