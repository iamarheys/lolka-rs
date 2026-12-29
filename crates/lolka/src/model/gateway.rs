//! Gateway connection models and protocol constants.

use serde::{Deserialize, Serialize};

use super::{Application, User};
use crate::id::*;

/// Response of `GET /gateway/bot`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct GatewayBot {
    /// WebSocket URL to connect to.
    #[serde(default)]
    pub url: String,
    /// Recommended number of shards.
    #[serde(default)]
    pub shards: u64,
    /// Session start limit information.
    #[serde(default)]
    pub session_start_limit: SessionStartLimit,
}

/// Session start limits returned with [`GatewayBot`].
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SessionStartLimit {
    /// Total session starts allowed per day.
    #[serde(default)]
    pub total: u64,
    /// Remaining session starts.
    #[serde(default)]
    pub remaining: u64,
    /// Time until the limit resets (milliseconds).
    #[serde(default)]
    pub reset_after: u64,
    /// Maximum number of shards that may connect at once.
    #[serde(default)]
    pub max_concurrency: u64,
}

/// A guild placeholder included in the `READY` event.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct UnavailableGuild {
    /// Guild id.
    pub id: Id<GuildMarker>,
    /// Whether the guild is currently unavailable.
    #[serde(default)]
    pub unavailable: bool,
}

/// The `READY` dispatch payload.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Ready {
    /// Gateway version.
    #[serde(default)]
    pub v: u32,
    /// The authenticated bot user.
    #[serde(default)]
    pub user: User,
    /// Guilds the bot is a member of (initially unavailable).
    #[serde(default)]
    pub guilds: Vec<UnavailableGuild>,
    /// Session id used for resuming.
    #[serde(default)]
    pub session_id: String,
    /// URL that should be used when resuming this session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume_gateway_url: Option<String>,
    /// Shard information `[shard_id, shard_count]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shard: Option<[u64; 2]>,
    /// Application information (at least `id` and `flags`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application: Option<Application>,
}

impl Ready {
    /// The application id reported in READY.
    pub fn application_id(&self) -> Option<Id<ApplicationMarker>> {
        self.application.as_ref().map(|app| app.id)
    }
}

/// Gateway opcodes.
pub mod opcode {
    /// Dispatch event.
    pub const DISPATCH: u8 = 0;
    /// Heartbeat.
    pub const HEARTBEAT: u8 = 1;
    /// Identify.
    pub const IDENTIFY: u8 = 2;
    /// Update presence.
    pub const PRESENCE_UPDATE: u8 = 3;
    /// Update voice state.
    pub const VOICE_STATE_UPDATE: u8 = 4;
    /// Resume.
    pub const RESUME: u8 = 6;
    /// Reconnect.
    pub const RECONNECT: u8 = 7;
    /// Request guild members.
    pub const REQUEST_GUILD_MEMBERS: u8 = 8;
    /// Invalid session.
    pub const INVALID_SESSION: u8 = 9;
    /// Hello.
    pub const HELLO: u8 = 10;
    /// Heartbeat ACK.
    pub const HEARTBEAT_ACK: u8 = 11;
}

/// Gateway close codes.
pub mod close_code {
    /// Normal closure.
    pub const NORMAL: u16 = 1000;
    /// Going away (server shutdown / browser navigating away).
    pub const GOING_AWAY: u16 = 1001;
    /// Unknown error.
    pub const UNKNOWN_ERROR: u16 = 4000;
    /// Unknown opcode.
    pub const UNKNOWN_OPCODE: u16 = 4001;
    /// Decode error.
    pub const DECODE_ERROR: u16 = 4002;
    /// Not authenticated.
    pub const NOT_AUTHENTICATED: u16 = 4003;
    /// Authentication failed.
    pub const AUTHENTICATION_FAILED: u16 = 4004;
    /// Already authenticated.
    pub const ALREADY_AUTHENTICATED: u16 = 4005;
    /// Invalid sequence.
    pub const INVALID_SEQ: u16 = 4007;
    /// Rate limited.
    pub const RATE_LIMITED: u16 = 4008;
    /// Session timed out.
    pub const SESSION_TIMED_OUT: u16 = 4009;
    /// Invalid shard.
    pub const INVALID_SHARD: u16 = 4010;
    /// Sharding required.
    pub const SHARDING_REQUIRED: u16 = 4011;
    /// Invalid API version.
    pub const INVALID_API_VERSION: u16 = 4012;
    /// Invalid intents.
    pub const INVALID_INTENTS: u16 = 4013;
    /// Disallowed intents.
    pub const DISALLOWED_INTENTS: u16 = 4014;

    /// Whether reconnecting after this close code is pointless.
    pub fn is_fatal(code: u16) -> bool {
        matches!(
            code,
            AUTHENTICATION_FAILED
                | INVALID_SHARD
                | SHARDING_REQUIRED
                | INVALID_API_VERSION
                | INVALID_INTENTS
                | DISALLOWED_INTENTS
        )
    }

    /// Whether the session should be discarded before reconnecting.
    pub fn invalidates_session(code: u16) -> bool {
        matches!(code, INVALID_SEQ | SESSION_TIMED_OUT)
    }
}

/// Connection properties sent in `IDENTIFY`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IdentifyProperties {
    /// Operating system name.
    pub os: String,
    /// Browser/library name.
    pub browser: String,
    /// Device name.
    pub device: String,
}

impl Default for IdentifyProperties {
    fn default() -> Self {
        Self {
            os: std::env::consts::OS.to_string(),
            browser: "lolka-rs".to_string(),
            device: "lolka-rs".to_string(),
        }
    }
}

/// A gateway activity (used in presence updates).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Activity {
    /// Activity name.
    pub name: String,
    /// Activity type (`0` playing, `1` streaming, `2` listening, `3` watching, `5` competing).
    #[serde(rename = "type", default)]
    pub kind: u8,
    /// Stream URL (only for type 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Creation timestamp.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<u64>,
    /// Activity details.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
    /// Activity state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
}

impl Activity {
    /// Create a "Playing ..." activity.
    pub fn playing(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// Create a "Watching ..." activity.
    pub fn watching(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: 3,
            ..Self::default()
        }
    }

    /// Create a "Listening to ..." activity.
    pub fn listening(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: 2,
            ..Self::default()
        }
    }

    /// Create a "Competing in ..." activity.
    pub fn competing(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: 5,
            ..Self::default()
        }
    }
}

/// Presence sent with `IDENTIFY` or via opcode 3.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UpdatePresence {
    /// Unix time (seconds) when the user went idle, or `None`.
    #[serde(default)]
    pub since: Option<u64>,
    /// Activities.
    #[serde(default)]
    pub activities: Vec<Activity>,
    /// Status: `"online"`, `"idle"`, `"dnd"` or `"offline"`.
    #[serde(default = "default_status")]
    pub status: String,
    /// Whether the user is AFK.
    #[serde(default)]
    pub afk: bool,
}

fn default_status() -> String {
    "online".to_string()
}

impl Default for UpdatePresence {
    fn default() -> Self {
        Self {
            since: None,
            activities: Vec::new(),
            status: default_status(),
            afk: false,
        }
    }
}

impl UpdatePresence {
    /// Create an online presence with the given activities.
    pub fn online(activities: Vec<Activity>) -> Self {
        Self {
            activities,
            ..Self::default()
        }
    }

    /// Set the status.
    pub fn status(mut self, status: impl Into<String>) -> Self {
        self.status = status.into();
        self
    }

    /// Add an activity.
    pub fn activity(mut self, activity: Activity) -> Self {
        self.activities.push(activity);
        self
    }
}
