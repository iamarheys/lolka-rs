//! Typed data models for the Lolka API.
//!
//! All models are plain `serde` structs that can be deserialized straight from
//! API responses and serialized back when needed. Unknown fields are ignored,
//! and almost every optional field defaults gracefully so that new Lolka
//! fields never break deserialization.

/// Define a numeric enum with an `Unknown(raw)` variant for forward compatibility.
macro_rules! open_enum {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident : $repr:ty {
            $(
                $(#[$vmeta:meta])*
                $variant:ident = $value:expr
            ),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        $vis enum $name {
            $(
                $(#[$vmeta])*
                $variant,
            )+
            /// A raw value that is unknown to this version of the crate.
            Unknown($repr),
        }

        impl $name {
            /// Convert a raw numeric value into the enum.
            pub const fn from_raw(value: $repr) -> Self {
                match value {
                    $($value => Self::$variant,)+
                    other => Self::Unknown(other),
                }
            }

            /// The raw numeric value.
            pub const fn to_raw(self) -> $repr {
                match self {
                    $(Self::$variant => $value,)+
                    Self::Unknown(value) => value,
                }
            }

            /// The raw numeric value (alias for [`to_raw`](Self::to_raw)).
            pub const fn as_raw(self) -> $repr {
                self.to_raw()
            }
        }

        impl From<$repr> for $name {
            fn from(value: $repr) -> Self {
                Self::from_raw(value)
            }
        }

        impl From<$name> for $repr {
            fn from(value: $name) -> Self {
                value.to_raw()
            }
        }

        impl ::serde::Serialize for $name {
            fn serialize<S: ::serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_u64(self.to_raw() as u64)
            }
        }

        impl<'de> ::serde::Deserialize<'de> for $name {
            fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let raw = <u64 as ::serde::Deserialize>::deserialize(deserializer)?;
                Ok(Self::from_raw(raw as $repr))
            }
        }
    };
}

mod channel;
mod command;
mod component;
mod embed;
mod gateway;
mod guild;
mod interaction;
mod message;
mod user;

pub use channel::*;
pub use command::*;
pub use component::*;
pub use embed::*;
pub use gateway::*;
pub use guild::*;
pub use interaction::*;
pub use message::*;
pub use user::*;

use serde::{Deserialize, Serialize};
use sonic_rs::Value;

use crate::id::*;

/// Convert a [`serde::Serialize`] value into a [`sonic_rs::Value`].
pub(crate) fn to_value<T: Serialize + ?Sized>(value: &T) -> crate::Result<Value> {
    sonic_rs::to_value(value).map_err(Into::into)
}

/// Convert an owned string into a [`sonic_rs::Value`].
pub(crate) fn json_string(value: impl Into<String>) -> Value {
    let value = value.into();
    Value::from(value.as_str())
}

/// Convert a floating point number into a [`sonic_rs::Value`] (`null` if non-finite).
pub(crate) fn json_number(value: f64) -> Value {
    Value::try_from(value).unwrap_or_default()
}

/// A custom emoji or a unicode emoji.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Emoji {
    /// Snowflake of a custom emoji (`None` for unicode emojis).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Id<EmojiMarker>>,
    /// Name of the emoji, or the unicode character itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Roles allowed to use this emoji.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roles: Vec<Id<RoleMarker>>,
    /// User that created this emoji.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<User>,
    /// Whether this emoji must be wrapped in colons.
    #[serde(default)]
    pub require_colons: bool,
    /// Whether this emoji is managed.
    #[serde(default)]
    pub managed: bool,
    /// Whether this emoji is animated.
    #[serde(default)]
    pub animated: bool,
    /// Whether this emoji is available.
    #[serde(default)]
    pub available: bool,
}

impl Emoji {
    /// Create a unicode emoji value (useful for reactions and buttons).
    pub fn unicode(emoji: impl Into<String>) -> Self {
        Self {
            name: Some(emoji.into()),
            available: true,
            ..Self::default()
        }
    }

    /// Create a custom emoji reference by name and id.
    pub fn custom(name: impl Into<String>, id: Id<EmojiMarker>, animated: bool) -> Self {
        Self {
            id: Some(id),
            name: Some(name.into()),
            animated,
            available: true,
            ..Self::default()
        }
    }

    /// The identifier accepted by reaction endpoints (`name:id` for custom emojis).
    pub fn api_name(&self) -> String {
        match (self.id, self.name.as_deref()) {
            (Some(id), Some(name)) => {
                if self.animated {
                    format!("a:{name}:{id}")
                } else {
                    format!("{name}:{id}")
                }
            }
            (Some(id), None) => id.to_string(),
            (None, Some(name)) => name.to_string(),
            (None, None) => String::new(),
        }
    }

    /// A mention that renders this emoji in a message (`<:name:id>` or unicode).
    pub fn mention(&self) -> String {
        match (self.id, self.name.as_deref()) {
            (Some(id), Some(name)) => {
                if self.animated {
                    format!("<a:{name}:{id}>")
                } else {
                    format!("<:{name}:{id}>")
                }
            }
            _ => self.name.clone().unwrap_or_default(),
        }
    }
}

/// A file attached to a message.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Attachment {
    /// Attachment id.
    #[serde(default)]
    pub id: Id<AttachmentMarker>,
    /// Name of the file.
    #[serde(default)]
    pub filename: String,
    /// Size in bytes.
    #[serde(default)]
    pub size: u64,
    /// Download URL.
    #[serde(default)]
    pub url: String,
    /// Proxied URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy_url: Option<String>,
    /// MIME type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    /// Width (for images/videos).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u64>,
    /// Height (for images/videos).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u64>,
    /// Description (alt text).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Whether the attachment is ephemeral.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ephemeral: Option<bool>,
    /// Duration of a voice message in seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_secs: Option<f64>,
}

/// A reaction on a message.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Reaction {
    /// Times this emoji has been used to react.
    #[serde(default)]
    pub count: u64,
    /// Whether the current bot reacted.
    #[serde(default)]
    pub me: bool,
    /// The emoji used.
    #[serde(default)]
    pub emoji: Emoji,
    /// Count details for normal and burst reactions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count_details: Option<CountDetails>,
    /// Whether the current bot burst-reacted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub me_burst: Option<bool>,
    /// Colors of the burst reaction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub burst_colors: Option<Vec<String>>,
}

/// Normal and burst counters of a reaction.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CountDetails {
    /// Normal reactions.
    #[serde(default)]
    pub burst: u64,
    /// Normal reactions (non-burst).
    #[serde(default)]
    pub normal: u64,
}

/// Reference to another message (used for replies).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MessageReference {
    /// The message being replied to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_id: Option<Id<MessageMarker>>,
    /// The channel of the referenced message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<Id<ChannelMarker>>,
    /// The guild of the referenced message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<Id<GuildMarker>>,
    /// Reference type (0 = reply, 1 = forward).
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<u8>,
    /// Fail the request if the referenced message does not exist (default `true`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fail_if_not_exists: Option<bool>,
}

impl MessageReference {
    /// Create a reply reference to the given message.
    pub fn reply(message_id: Id<MessageMarker>) -> Self {
        Self {
            message_id: Some(message_id),
            fail_if_not_exists: Some(false),
            ..Self::default()
        }
    }
}

/// Controls which mentions are parsed in a message.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct AllowedMentions {
    /// Types of mentions to parse: `"roles"`, `"users"`, `"everyone"`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parse: Vec<String>,
    /// Roles to mention.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roles: Vec<Id<RoleMarker>>,
    /// Users to mention.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub users: Vec<Id<UserMarker>>,
    /// Whether to mention the replied user (default `true`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replied_user: Option<bool>,
}

impl AllowedMentions {
    /// Mention nobody.
    pub fn none() -> Self {
        Self {
            replied_user: Some(false),
            ..Self::default()
        }
    }

    /// Mention everyone, all roles and all users.
    pub fn all() -> Self {
        Self {
            parse: vec!["everyone".into(), "roles".into(), "users".into()],
            ..Self::default()
        }
    }

    /// Mention only users.
    pub fn users() -> Self {
        Self {
            parse: vec!["users".into()],
            ..Self::default()
        }
    }
}

/// An error detail object found in some Lolka responses.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ErrorDetail {
    /// Machine readable error code.
    #[serde(default)]
    pub code: Option<String>,
    /// Human readable message.
    #[serde(default)]
    pub message: Option<String>,
}

/// Extra payload container used by webhook-style responses.
pub type ExtraValue = Value;
