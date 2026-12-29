//! In-memory cache updated from Gateway events.
//!
//! The cache is intentionally simple and fast: a single `parking_lot::RwLock`
//! protects everything. Handlers can read from it concurrently while the
//! dispatcher updates it between events.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::RwLock;

use crate::event::Event;
use crate::id::*;
use crate::model::*;
use crate::permissions::Permissions;

#[derive(Default)]
struct CacheInner {
    touched: HashMap<Id<GuildMarker>, Instant>,
    user: Option<User>,
    application_id: Option<Id<ApplicationMarker>>,
    guilds: HashMap<Id<GuildMarker>, Guild>,
    channels: HashMap<Id<ChannelMarker>, Channel>,
}

impl CacheInner {
    fn insert_channel(&mut self, channel: Channel) {
        let id = channel.id;
        let guild_id = channel.guild_id;
        self.channels.insert(id, channel.clone());
        if let Some(guild) = guild_id.and_then(|guild_id| self.guilds.get_mut(&guild_id)) {
            if let Some(existing) = guild.channels.iter_mut().find(|existing| existing.id == id) {
                *existing = channel;
            } else if channel.kind.is_thread() {
                if let Some(existing) = guild.threads.iter_mut().find(|existing| existing.id == id)
                {
                    *existing = channel;
                } else {
                    guild.threads.push(channel);
                }
            } else {
                guild.channels.push(channel);
            }
        }
    }

    fn remove_channel(&mut self, channel_id: Id<ChannelMarker>) -> Option<Channel> {
        let channel = self.channels.remove(&channel_id)?;
        if let Some(guild) = channel
            .guild_id
            .and_then(|guild_id| self.guilds.get_mut(&guild_id))
        {
            guild.channels.retain(|existing| existing.id != channel_id);
            guild.threads.retain(|existing| existing.id != channel_id);
        }
        Some(channel)
    }

    fn remove_guild(&mut self, guild_id: Id<GuildMarker>) -> Option<Guild> {
        self.touched.remove(&guild_id);
        let guild = self.guilds.remove(&guild_id)?;
        self.channels
            .retain(|_, channel| channel.guild_id != Some(guild_id));
        Some(guild)
    }
}

struct CacheShared {
    limits: CacheLimits,
    inner: RwLock<CacheInner>,
    latency_ms: AtomicU32,
}

/// A snapshot cache of the bot user, guilds, channels, roles and members.
///
/// Cloning a `Cache` is cheap (`Arc` clone) and all clones share the same data,
/// so a task can keep a handle for reading while the client updates the cache
/// from Gateway events.
#[derive(Clone)]
pub struct Cache {
    shared: Arc<CacheShared>,
}

impl Default for Cache {
    fn default() -> Self {
        Self::new()
    }
}

impl Cache {
    /// Create an empty cache.
    pub fn new() -> Self {
        Self::with_limits(CacheLimits::default())
    }
    /// Configure optional guild snapshot eviction.
    pub fn with_limits(limits: CacheLimits) -> Self {
        Self {
            shared: Arc::new(CacheShared {
                limits,
                inner: RwLock::new(CacheInner::default()),
                latency_ms: AtomicU32::new(u32::MAX),
            }),
        }
    }

    fn snapshot(&self) -> parking_lot::RwLockReadGuard<'_, CacheInner> {
        if let Some(ttl) = self.shared.limits.ttl {
            let mut inner = self.shared.inner.write();
            let expired: Vec<_> = inner
                .touched
                .iter()
                .filter(|(_, t)| t.elapsed() >= ttl)
                .map(|(id, _)| *id)
                .collect();
            for id in expired {
                inner.remove_guild(id);
            }
            return parking_lot::RwLockWriteGuard::downgrade(inner);
        }
        self.shared.inner.read()
    }
    /// Current Gateway heartbeat latency in milliseconds (if known).
    pub fn latency(&self) -> Option<u32> {
        match self.shared.latency_ms.load(Ordering::Relaxed) {
            u32::MAX => None,
            value => Some(value),
        }
    }

    /// Update the Gateway latency (called by the Gateway heartbeat logic).
    pub fn set_latency(&self, latency_ms: u32) {
        self.shared.latency_ms.store(latency_ms, Ordering::Relaxed);
    }

    /// The authenticated bot user (available after `READY`).
    pub fn user(&self) -> Option<User> {
        self.snapshot().user.clone()
    }

    /// The bot user id (available after `READY`).
    pub fn user_id(&self) -> Option<Id<UserMarker>> {
        self.snapshot().user.as_ref().map(|user| user.id)
    }

    /// The application id from `READY`.
    pub fn application_id(&self) -> Option<Id<ApplicationMarker>> {
        self.snapshot().application_id
    }

    /// The number of cached guilds.
    pub fn guild_count(&self) -> usize {
        self.snapshot().guilds.len()
    }

    /// A guild by id.
    pub fn guild(&self, guild_id: Id<GuildMarker>) -> Option<Guild> {
        self.snapshot().guilds.get(&guild_id).cloned()
    }

    /// All cached guilds.
    pub fn guilds(&self) -> Vec<Guild> {
        let inner = self.snapshot();
        let mut guilds = Vec::with_capacity(inner.guilds.len());
        guilds.extend(inner.guilds.values().cloned());
        guilds
    }

    /// All cached channels (guild channels, threads and DMs).
    pub fn channels(&self) -> Vec<Channel> {
        let inner = self.snapshot();
        let mut channels = Vec::with_capacity(inner.channels.len());
        channels.extend(inner.channels.values().cloned());
        channels
    }

    /// The number of cached channels without cloning them.
    pub fn channel_count(&self) -> usize {
        self.snapshot().channels.len()
    }

    /// A channel by id.
    pub fn channel(&self, channel_id: Id<ChannelMarker>) -> Option<Channel> {
        self.snapshot().channels.get(&channel_id).cloned()
    }

    /// All channels of a guild.
    pub fn guild_channels(&self, guild_id: Id<GuildMarker>) -> Vec<Channel> {
        self.snapshot()
            .channels
            .values()
            .filter(|channel| channel.guild_id == Some(guild_id))
            .cloned()
            .collect()
    }

    /// All cached members of a guild (empty when the guild is not cached).
    pub fn guild_members(&self, guild_id: Id<GuildMarker>) -> Vec<Member> {
        self.snapshot()
            .guilds
            .get(&guild_id)
            .map(|guild| guild.members.clone())
            .unwrap_or_default()
    }

    /// All cached roles of a guild (empty when the guild is not cached).
    pub fn guild_roles(&self, guild_id: Id<GuildMarker>) -> Vec<Role> {
        self.snapshot()
            .guilds
            .get(&guild_id)
            .map(|guild| guild.roles.clone())
            .unwrap_or_default()
    }

    /// A member of a guild.
    pub fn member(&self, guild_id: Id<GuildMarker>, user_id: Id<UserMarker>) -> Option<Member> {
        self.snapshot()
            .guilds
            .get(&guild_id)
            .and_then(|guild| {
                guild
                    .members
                    .iter()
                    .find(|member| member.user_id() == Some(user_id))
            })
            .cloned()
    }

    /// A role of a guild.
    pub fn role(&self, guild_id: Id<GuildMarker>, role_id: Id<RoleMarker>) -> Option<Role> {
        self.snapshot()
            .guilds
            .get(&guild_id)
            .and_then(|guild| guild.roles.iter().find(|role| role.id == role_id))
            .cloned()
    }

    /// Compute the guild-level permissions of a member from cached roles.
    ///
    /// Returns `None` when the guild or member is not cached.
    pub fn member_permissions(
        &self,
        guild_id: Id<GuildMarker>,
        user_id: Id<UserMarker>,
    ) -> Option<Permissions> {
        let inner = self.snapshot();
        let guild = inner.guilds.get(&guild_id)?;
        if guild.owner_id == Some(user_id) {
            return Some(Permissions::ALL);
        }
        let member = guild
            .members
            .iter()
            .find(|member| member.user_id() == Some(user_id))?;
        let mut permissions = Permissions::NONE;
        for role in &guild.roles {
            if role.id.get() == guild.id.get() || member.roles.contains(&role.id) {
                permissions |= role.permissions;
            }
        }
        if permissions.is_administrator() {
            Some(Permissions::ALL)
        } else {
            Some(permissions)
        }
    }

    /// Whether the given user id belongs to the bot itself.
    pub fn is_bot(&self, user_id: Id<UserMarker>) -> bool {
        self.snapshot().user.as_ref().map(|user| user.id) == Some(user_id)
    }

    /// Apply a Gateway event to the cache.
    pub fn update(&self, event: &Event) {
        // Hot message/interaction events do not change this cache. Avoid
        // taking an exclusive lock for them: handlers may be reading the
        // cache concurrently while the dispatcher processes the next event.
        if matches!(
            event,
            Event::Resumed
                | Event::MessageCreate(_)
                | Event::MessageUpdate(_)
                | Event::MessageDelete(_)
                | Event::MessageDeleteBulk(_)
                | Event::InteractionCreate(_)
                | Event::Raw { .. }
        ) {
            return;
        }
        let mut inner = self.shared.inner.write();
        let limits = &self.shared.limits;
        let tracked = limits.ttl.is_some() || limits.max_guilds.is_some();
        match event {
            Event::Ready(ready) => {
                if ready.user.id.get() != 0 || !ready.user.username.is_empty() {
                    inner.user = Some(ready.user.clone());
                }
                if let Some(app) = &ready.application {
                    inner.application_id = Some(app.id);
                }
                for placeholder in &ready.guilds {
                    if tracked {
                        inner.touched.insert(placeholder.id, Instant::now());
                    }
                    inner
                        .guilds
                        .entry(placeholder.id)
                        .and_modify(|guild| guild.unavailable = Some(true))
                        .or_insert_with(|| Guild {
                            id: placeholder.id,
                            unavailable: Some(true),
                            ..Guild::default()
                        });
                }
            }
            Event::Resumed => {}
            Event::GuildCreate(guild) => {
                // Drop stale channels of this guild before re-inserting.
                inner
                    .channels
                    .retain(|_, channel| channel.guild_id != Some(guild.id));
                let mut guild = (**guild).clone();
                guild.unavailable = Some(false);
                for channel in guild.channels.iter_mut().chain(guild.threads.iter_mut()) {
                    if channel.guild_id.is_none() {
                        channel.guild_id = Some(guild.id);
                    }
                    inner.channels.insert(channel.id, channel.clone());
                }
                if tracked {
                    inner.touched.insert(guild.id, Instant::now());
                }
                inner.guilds.insert(guild.id, guild);
            }
            Event::GuildUpdate(incoming) => {
                let mut merged = (**incoming).clone();
                if !merged.channels.is_empty() {
                    for channel in &mut merged.channels {
                        if channel.guild_id.is_none() {
                            channel.guild_id = Some(merged.id);
                        }
                        inner.channels.insert(channel.id, channel.clone());
                    }
                }
                let old = inner.guilds.remove(&merged.id).unwrap_or_default();
                if merged.channels.is_empty() {
                    merged.channels = old.channels;
                }
                if merged.threads.is_empty() {
                    merged.threads = old.threads;
                }
                if merged.members.is_empty() {
                    merged.members = old.members;
                }
                if merged.roles.is_empty() {
                    merged.roles = old.roles;
                }
                merged.unavailable = incoming.unavailable.or(Some(false));
                if tracked {
                    inner.touched.insert(merged.id, Instant::now());
                }
                inner.guilds.insert(merged.id, merged);
            }
            Event::GuildDelete(delete) => {
                if delete.unavailable == Some(true) {
                    if let Some(guild) = inner.guilds.get_mut(&delete.id) {
                        guild.unavailable = Some(true);
                    }
                } else {
                    inner.remove_guild(delete.id);
                }
            }
            Event::ChannelCreate(channel) | Event::ChannelUpdate(channel) => {
                inner.insert_channel((**channel).clone());
            }
            Event::ChannelDelete(channel) => {
                inner.remove_channel(channel.id);
            }
            Event::GuildMemberAdd(member) => {
                if let (Some(guild_id), Some(user_id)) = (member.guild_id, member.user_id()) {
                    if let Some(guild) = inner.guilds.get_mut(&guild_id) {
                        if let Some(existing) = guild
                            .members
                            .iter_mut()
                            .find(|existing| existing.user_id() == Some(user_id))
                        {
                            *existing = (**member).clone();
                        } else {
                            guild.members.push((**member).clone());
                            guild.member_count = Some(
                                guild.member_count.unwrap_or(guild.members.len() as u64 - 1) + 1,
                            );
                        }
                    }
                }
            }
            Event::GuildMemberUpdate(member) => {
                if let (Some(guild_id), Some(user_id)) = (member.guild_id, member.user_id()) {
                    if let Some(guild) = inner.guilds.get_mut(&guild_id) {
                        if let Some(existing) = guild
                            .members
                            .iter_mut()
                            .find(|existing| existing.user_id() == Some(user_id))
                        {
                            let user = existing.user.clone();
                            *existing = (**member).clone();
                            if existing.user.is_none() {
                                existing.user = user;
                            }
                        } else {
                            guild.members.push((**member).clone());
                        }
                    }
                }
            }
            Event::GuildMemberRemove(remove) => {
                if let Some(guild) = inner.guilds.get_mut(&remove.guild_id) {
                    let before = guild.members.len();
                    guild
                        .members
                        .retain(|member| member.user_id() != Some(remove.user.id));
                    if guild.members.len() < before {
                        if let Some(count) = guild.member_count.as_mut() {
                            *count = count.saturating_sub(1);
                        }
                    }
                }
            }
            Event::GuildRoleCreate(role_event) => {
                if let Some(guild) = inner.guilds.get_mut(&role_event.guild_id) {
                    if let Some(existing) = guild
                        .roles
                        .iter_mut()
                        .find(|role| role.id == role_event.role.id)
                    {
                        *existing = role_event.role.clone();
                    } else {
                        guild.roles.push(role_event.role.clone());
                    }
                }
            }
            Event::GuildRoleUpdate(role_event) => {
                if let Some(guild) = inner.guilds.get_mut(&role_event.guild_id) {
                    if let Some(existing) = guild
                        .roles
                        .iter_mut()
                        .find(|role| role.id == role_event.role.id)
                    {
                        *existing = role_event.role.clone();
                    } else {
                        guild.roles.push(role_event.role.clone());
                    }
                }
            }
            Event::GuildRoleDelete(delete) => {
                if let Some(guild) = inner.guilds.get_mut(&delete.guild_id) {
                    guild.roles.retain(|role| role.id != delete.role_id);
                    for member in &mut guild.members {
                        member.roles.retain(|role_id| *role_id != delete.role_id);
                    }
                }
            }
            Event::UserUpdate(user)
                if inner.user.as_ref().map(|current| current.id) == Some(user.id) =>
            {
                inner.user = Some((**user).clone());
            }
            _ => {}
        }

        if let Some(max) = limits.max_guilds {
            if inner.guilds.len() > max {
                let mut order: Vec<_> = inner.touched.iter().map(|(id, t)| (*t, *id)).collect();
                order.sort_unstable();
                for (_, id) in order.into_iter().take(inner.guilds.len() - max) {
                    inner.remove_guild(id);
                }
            }
        }
    }
}
/// Limits on guild snapshots, disabled by default.
#[derive(Clone, Copy, Debug, Default)]
pub struct CacheLimits {
    /// Maximum retained guilds. Oldest snapshots are removed first.
    pub max_guilds: Option<usize>,
    /// Maximum age since READY or guild create/update. Checked lazily on reads.
    pub ttl: Option<Duration>,
}
