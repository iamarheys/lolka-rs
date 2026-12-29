//! Guild, role and member models.

use serde::{Deserialize, Serialize};
use sonic_rs::Value;

use super::{Channel, Emoji, User};
use crate::id::*;
use crate::permissions::Permissions;

/// A guild returned by `GET /users/@me/guilds` (a lightweight partial guild).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct PartialGuild {
    /// Guild id.
    pub id: Id<GuildMarker>,
    /// Guild name.
    #[serde(default)]
    pub name: String,
    /// Full icon URL or `null`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Whether the current user owns the guild.
    #[serde(default)]
    pub owner: bool,
    /// Permissions of the current user in the guild.
    #[serde(default)]
    pub permissions: Permissions,
    /// Guild features.
    #[serde(default)]
    pub features: Vec<String>,
    /// Approximate member count (with `with_counts=true`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approximate_member_count: Option<u64>,
    /// Approximate online count (with `with_counts=true`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approximate_presence_count: Option<u64>,
}

/// Alternative gradient colors of a role.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct RoleColors {
    /// Primary color.
    #[serde(default)]
    pub primary_color: Option<u32>,
    /// Secondary color.
    #[serde(default)]
    pub secondary_color: Option<u32>,
    /// Tertiary color.
    #[serde(default)]
    pub tertiary_color: Option<u32>,
}

/// A guild role.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Role {
    /// Role id.
    pub id: Id<RoleMarker>,
    /// Role name.
    #[serde(default)]
    pub name: String,
    /// Role color (0xRRGGBB).
    #[serde(default)]
    pub color: u32,
    /// Gradient colors.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colors: Option<RoleColors>,
    /// Whether the role is shown separately in the member list.
    #[serde(default)]
    pub hoist: bool,
    /// Full role icon URL, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Unicode emoji of the role.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unicode_emoji: Option<String>,
    /// Role position.
    #[serde(default)]
    pub position: i64,
    /// Permissions granted by this role.
    #[serde(default)]
    pub permissions: Permissions,
    /// Whether this role is managed by an integration or bot.
    #[serde(default)]
    pub managed: bool,
    /// Whether this role can be mentioned.
    #[serde(default)]
    pub mentionable: bool,
    /// Role flags.
    #[serde(default)]
    pub flags: u64,
}

impl Role {
    /// A mention that pings this role (`<@&id>`).
    pub fn mention(&self) -> String {
        format!("<@&{}>", self.id)
    }
}

/// A guild member.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Member {
    /// User object (`None` for members inside `resolved.members`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<User>,
    /// Guild nickname.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nick: Option<String>,
    /// Full guild avatar URL, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar: Option<String>,
    /// Full guild banner URL, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub banner: Option<String>,
    /// Roles of the member.
    #[serde(default)]
    pub roles: Vec<Id<RoleMarker>>,
    /// When the member joined the guild.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joined_at: Option<String>,
    /// When the member started boosting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub premium_since: Option<String>,
    /// Whether the member is deafened.
    #[serde(default)]
    pub deaf: bool,
    /// Whether the member is muted.
    #[serde(default)]
    pub mute: bool,
    /// Whether the member has not yet passed the membership screening.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending: Option<bool>,
    /// Member flags.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flags: Option<u64>,
    /// When the member's timeout expires.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub communication_disabled_until: Option<String>,
    /// Guild id (present in gateway member events and interaction members).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<Id<GuildMarker>>,
    /// Avatar decoration data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar_decoration_data: Option<Value>,
}

impl Member {
    /// The member's user id, if the user object is embedded.
    pub fn user_id(&self) -> Option<Id<UserMarker>> {
        self.user.as_ref().map(|user| user.id)
    }

    /// The member's display name: nickname, then global name, then username.
    pub fn display_name(&self) -> Option<&str> {
        match &self.user {
            Some(user) => match self.nick.as_deref() {
                Some(nick) if !nick.is_empty() => Some(nick),
                _ => Some(user.display_name()),
            },
            None => self.nick.as_deref(),
        }
    }
}

/// A full guild object (also sent by `GUILD_CREATE`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Guild {
    /// Guild id.
    pub id: Id<GuildMarker>,
    /// Guild name.
    #[serde(default)]
    pub name: String,
    /// Full icon URL or `null`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Legacy icon hash.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_hash: Option<String>,
    /// Full splash URL or `null`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub splash: Option<String>,
    /// Full discovery splash URL or `null`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discovery_splash: Option<String>,
    /// Owner id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_id: Option<Id<UserMarker>>,
    /// AFK channel id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub afk_channel_id: Option<Id<ChannelMarker>>,
    /// AFK timeout in seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub afk_timeout: Option<u64>,
    /// Verification level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verification_level: Option<u8>,
    /// Default notification level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_message_notifications: Option<u8>,
    /// Explicit content filter level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explicit_content_filter: Option<u8>,
    /// Roles of the guild.
    #[serde(default)]
    pub roles: Vec<Role>,
    /// Custom emojis of the guild.
    #[serde(default)]
    pub emojis: Vec<Emoji>,
    /// Guild features.
    #[serde(default)]
    pub features: Vec<String>,
    /// MFA level required for moderation actions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mfa_level: Option<u8>,
    /// Application id of the guild creator (if applicable).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application_id: Option<Id<ApplicationMarker>>,
    /// System channel id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system_channel_id: Option<Id<ChannelMarker>>,
    /// System channel flags.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system_channel_flags: Option<u64>,
    /// Rules channel id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules_channel_id: Option<Id<ChannelMarker>>,
    /// When the current user joined the guild.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joined_at: Option<String>,
    /// Whether the guild is large.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub large: Option<bool>,
    /// Whether the guild is unavailable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unavailable: Option<bool>,
    /// Member count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub member_count: Option<u64>,
    /// Cached members (sent with `GUILD_CREATE`).
    #[serde(default)]
    pub members: Vec<Member>,
    /// Channels of the guild (sent with `GUILD_CREATE`).
    #[serde(default)]
    pub channels: Vec<Channel>,
    /// Active threads of the guild.
    #[serde(default)]
    pub threads: Vec<Channel>,
    /// Cached presences.
    #[serde(default)]
    pub presences: Vec<Value>,
    /// Cached voice states.
    #[serde(default)]
    pub voice_states: Vec<Value>,
    /// Maximum members.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_members: Option<u64>,
    /// Boost tier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub premium_tier: Option<u8>,
    /// Number of boosts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub premium_subscription_count: Option<u64>,
    /// Preferred locale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred_locale: Option<String>,
    /// Public updates channel id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_updates_channel_id: Option<Id<ChannelMarker>>,
    /// Guild description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Full banner URL or `null`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub banner: Option<String>,
    /// Voice region.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    /// Vanity URL code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vanity_url_code: Option<String>,
    /// NSFW level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nsfw_level: Option<u8>,
    /// Whether the guild is a premium progress bar hidden guild.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub premium_progress_bar_enabled: Option<bool>,
}

impl Guild {
    /// Find a cached channel by id.
    pub fn channel(&self, id: Id<ChannelMarker>) -> Option<&Channel> {
        self.channels.iter().find(|channel| channel.id == id)
    }

    /// Find a cached member by user id.
    pub fn member(&self, id: Id<UserMarker>) -> Option<&Member> {
        self.members
            .iter()
            .find(|member| member.user.as_ref().map(|u| u.id) == Some(id))
    }

    /// Find a role by id.
    pub fn role(&self, id: Id<RoleMarker>) -> Option<&Role> {
        self.roles.iter().find(|role| role.id == id)
    }

    /// The `@everyone` role.
    pub fn everyone_role(&self) -> Option<&Role> {
        self.roles
            .iter()
            .find(|role| role.id.get() == self.id.get())
    }

    /// Channels where messages can be sent (text, announcements, threads, DMs).
    pub fn text_channels(&self) -> impl Iterator<Item = &Channel> {
        self.channels.iter().filter(|channel| channel.is_text())
    }
}

/// Payload of `GUILD_DELETE`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct GuildDeleteEvent {
    /// Guild id.
    pub id: Id<GuildMarker>,
    /// `true` if the guild is temporarily unavailable (outage), absent/false if the bot was removed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unavailable: Option<bool>,
}

/// Payload of `GUILD_MEMBER_REMOVE`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MemberRemoveEvent {
    /// Guild id.
    #[serde(default)]
    pub guild_id: Id<GuildMarker>,
    /// The removed user.
    #[serde(default)]
    pub user: User,
}

/// Payload of role create/update events.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct RoleEvent {
    /// Guild id.
    #[serde(default)]
    pub guild_id: Id<GuildMarker>,
    /// The role.
    #[serde(default)]
    pub role: Role,
}

/// Payload of `GUILD_ROLE_DELETE`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct RoleDeleteEvent {
    /// Guild id.
    #[serde(default)]
    pub guild_id: Id<GuildMarker>,
    /// Id of the deleted role.
    #[serde(default)]
    pub role_id: Id<RoleMarker>,
}

/// Payload of ban add/remove events.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct BanEvent {
    /// Guild id.
    #[serde(default)]
    pub guild_id: Id<GuildMarker>,
    /// The banned/unbanned user.
    #[serde(default)]
    pub user: User,
}
