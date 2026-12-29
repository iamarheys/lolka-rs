//! Channel and permission overwrite models.

use serde::{Deserialize, Serialize};
use sonic_rs::Value;

use crate::id::*;
use crate::permissions::Permissions;

open_enum! {
    /// Type of a channel.
    #[derive(Default)]
    pub enum ChannelKind: u8 {
        /// A guild text channel.
        #[default]
        Text = 0,
        /// A direct message channel.
        Dm = 1,
        /// A guild voice channel.
        Voice = 2,
        /// A group direct message channel.
        GroupDm = 3,
        /// A channel category.
        Category = 4,
        /// A guild announcement channel.
        Announcement = 5,
        /// A thread inside an announcement channel.
        AnnouncementThread = 10,
        /// A public thread.
        PublicThread = 11,
        /// A private thread.
        PrivateThread = 12,
        /// A stage voice channel.
        StageVoice = 13,
        /// A guild directory channel.
        Directory = 14,
        /// A forum channel.
        Forum = 15,
        /// A media channel.
        Media = 16,
    }
}

/// Alias matching the Lolka documentation name.
pub type ChannelType = ChannelKind;

impl ChannelKind {
    /// Whether this channel kind is a thread.
    pub const fn is_thread(self) -> bool {
        matches!(
            self,
            Self::PublicThread | Self::PrivateThread | Self::AnnouncementThread
        )
    }

    /// Whether messages can be sent in this channel kind.
    pub const fn is_text(self) -> bool {
        matches!(
            self,
            Self::Text
                | Self::Announcement
                | Self::PublicThread
                | Self::PrivateThread
                | Self::AnnouncementThread
                | Self::Dm
                | Self::GroupDm
        )
    }

    /// Whether this channel kind is a voice channel.
    pub const fn is_voice(self) -> bool {
        matches!(self, Self::Voice | Self::StageVoice)
    }
}

open_enum! {
    /// Type of a permission overwrite target.
    #[derive(Default)]
    pub enum OverwriteKind: u8 {
        /// Overwrite applies to a role.
        #[default]
        Role = 0,
        /// Overwrite applies to a member.
        Member = 1,
    }
}

/// A channel permission overwrite.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct PermissionOverwrite {
    /// Role or user id.
    pub id: GenericId,
    /// Whether this overwrite targets a role or a member.
    #[serde(rename = "type", default)]
    pub kind: OverwriteKind,

    /// Allowed permissions.
    #[serde(default)]
    pub allow: Permissions,
    /// Denied permissions.
    #[serde(default)]
    pub deny: Permissions,
}

/// A guild channel or a direct message channel.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Channel {
    /// Channel snowflake.
    pub id: Id<ChannelMarker>,
    /// Channel type.
    #[serde(rename = "type", default)]
    pub kind: ChannelKind,
    /// Guild the channel belongs to (`None` for DMs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<Id<GuildMarker>>,
    /// Sorting position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<i64>,
    /// Explicit permission overwrites.
    #[serde(default)]
    pub permission_overwrites: Vec<PermissionOverwrite>,
    /// Channel name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Channel topic.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topic: Option<String>,
    /// Whether the channel is NSFW.
    #[serde(default)]
    pub nsfw: bool,
    /// Id of the last message sent in this channel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_message_id: Option<Id<MessageMarker>>,
    /// Parent category or parent channel (for threads).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<Id<ChannelMarker>>,
    /// Slowmode in seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_limit_per_user: Option<u64>,
    /// Voice bitrate in bits per second.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bitrate: Option<u64>,
    /// Voice user limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_limit: Option<u64>,
    /// Voice region.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rtc_region: Option<String>,
    /// Channel flags.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flags: Option<u64>,
    /// Default auto archive duration for threads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_auto_archive_duration: Option<u64>,
    /// Time when the last pinned message was pinned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_pin_timestamp: Option<String>,
    /// Available tags of a forum channel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub available_tags: Option<Vec<Value>>,
    /// Default reaction emoji of a forum channel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_reaction_emoji: Option<Value>,
    /// Default sort order of a forum channel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_sort_order: Option<u8>,
    /// Default layout of a forum channel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_forum_layout: Option<u8>,
    /// Thread metadata (only for threads).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_metadata: Option<Value>,
    /// Member-specific thread settings (only for threads).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub member: Option<Value>,
    /// Recipients of a DM/group DM.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipients: Option<Vec<crate::model::User>>,
    /// Owner of a group DM.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_id: Option<Id<UserMarker>>,
}

impl Channel {
    /// Channel name or an empty string.
    pub fn name(&self) -> &str {
        self.name.as_deref().unwrap_or("")
    }

    /// Whether this is a guild text-like channel where messages can be sent.
    pub fn is_text(&self) -> bool {
        self.kind.is_text()
    }

    /// Whether this is a voice channel.
    pub fn is_voice(&self) -> bool {
        self.kind.is_voice()
    }

    /// Whether this is a category.
    pub fn is_category(&self) -> bool {
        self.kind == ChannelKind::Category
    }

    /// Whether this channel is a thread.
    pub fn is_thread(&self) -> bool {
        self.kind.is_thread()
    }

    /// A mention that links to this channel (`<#id>`).
    pub fn mention(&self) -> String {
        format!("<#{}>", self.id)
    }
}
