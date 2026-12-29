//! Gateway dispatch events.
//!
//! `Event` is the typed representation of everything that arrives with opcode
//! `0` (DISPATCH). Frequently used events have dedicated typed variants;
//! everything else is preserved as [`Event::Raw`] with a parsed
//! [`sonic_rs::Value`].

use sonic_rs::Value;

use crate::error::{Error, Result};
use crate::model::*;

/// Map the event names we understand to static strings. This lets the Gateway
/// forward the common events without allocating their names, while unknown
/// events still keep their original name.
#[inline]
#[cfg(feature = "gateway")]
#[doc(hidden)]
pub fn canonical_name(name: &str) -> std::borrow::Cow<'static, str> {
    let known = match name {
        "READY" => "READY",
        "RESUMED" => "RESUMED",
        "GUILD_CREATE" => "GUILD_CREATE",
        "GUILD_UPDATE" => "GUILD_UPDATE",
        "GUILD_DELETE" => "GUILD_DELETE",
        "CHANNEL_CREATE" => "CHANNEL_CREATE",
        "CHANNEL_UPDATE" => "CHANNEL_UPDATE",
        "CHANNEL_DELETE" => "CHANNEL_DELETE",
        "GUILD_MEMBER_ADD" => "GUILD_MEMBER_ADD",
        "GUILD_MEMBER_UPDATE" => "GUILD_MEMBER_UPDATE",
        "GUILD_MEMBER_REMOVE" => "GUILD_MEMBER_REMOVE",
        "GUILD_ROLE_CREATE" => "GUILD_ROLE_CREATE",
        "GUILD_ROLE_UPDATE" => "GUILD_ROLE_UPDATE",
        "GUILD_ROLE_DELETE" => "GUILD_ROLE_DELETE",
        "MESSAGE_CREATE" => "MESSAGE_CREATE",
        "MESSAGE_UPDATE" => "MESSAGE_UPDATE",
        "MESSAGE_DELETE" => "MESSAGE_DELETE",
        "MESSAGE_DELETE_BULK" => "MESSAGE_DELETE_BULK",
        "INTERACTION_CREATE" => "INTERACTION_CREATE",
        "USER_UPDATE" => "USER_UPDATE",
        _ => return std::borrow::Cow::Owned(name.to_owned()),
    };
    std::borrow::Cow::Borrowed(known)
}

/// A typed Gateway dispatch event.
#[derive(Debug, Clone)]
pub enum Event {
    /// `READY` — the session was established.
    Ready(Box<Ready>),
    /// `RESUMED` — the session was resumed after a reconnect.
    Resumed,
    /// `GUILD_CREATE`.
    GuildCreate(Box<Guild>),
    /// `GUILD_UPDATE`.
    GuildUpdate(Box<Guild>),
    /// `GUILD_DELETE`.
    GuildDelete(GuildDeleteEvent),
    /// `CHANNEL_CREATE`.
    ChannelCreate(Box<Channel>),
    /// `CHANNEL_UPDATE`.
    ChannelUpdate(Box<Channel>),
    /// `CHANNEL_DELETE`.
    ChannelDelete(Box<Channel>),
    /// `GUILD_MEMBER_ADD`.
    GuildMemberAdd(Box<Member>),
    /// `GUILD_MEMBER_UPDATE`.
    GuildMemberUpdate(Box<Member>),
    /// `GUILD_MEMBER_REMOVE`.
    GuildMemberRemove(MemberRemoveEvent),
    /// `GUILD_ROLE_CREATE`.
    GuildRoleCreate(RoleEvent),
    /// `GUILD_ROLE_UPDATE`.
    GuildRoleUpdate(RoleEvent),
    /// `GUILD_ROLE_DELETE`.
    GuildRoleDelete(RoleDeleteEvent),
    /// `MESSAGE_CREATE`.
    MessageCreate(Box<Message>),
    /// `MESSAGE_UPDATE`.
    MessageUpdate(Box<MessageUpdateEvent>),
    /// `MESSAGE_DELETE`.
    MessageDelete(MessageDeleteEvent),
    /// `MESSAGE_DELETE_BULK`.
    MessageDeleteBulk(MessageDeleteBulkEvent),
    /// `INTERACTION_CREATE`.
    InteractionCreate(Box<Interaction>),
    /// `USER_UPDATE`.
    UserUpdate(Box<User>),
    /// Any other event, parsed into a dynamic value.
    Raw {
        /// Dispatch event name (for example `"TYPING_START"`).
        name: String,
        /// Event payload.
        data: Value,
    },
}

impl Event {
    /// The dispatch event name (`"MESSAGE_CREATE"`, `"READY"`, ...).
    pub fn name(&self) -> &str {
        match self {
            Self::Ready(_) => "READY",
            Self::Resumed => "RESUMED",
            Self::GuildCreate(_) => "GUILD_CREATE",
            Self::GuildUpdate(_) => "GUILD_UPDATE",
            Self::GuildDelete(_) => "GUILD_DELETE",
            Self::ChannelCreate(_) => "CHANNEL_CREATE",
            Self::ChannelUpdate(_) => "CHANNEL_UPDATE",
            Self::ChannelDelete(_) => "CHANNEL_DELETE",
            Self::GuildMemberAdd(_) => "GUILD_MEMBER_ADD",
            Self::GuildMemberUpdate(_) => "GUILD_MEMBER_UPDATE",
            Self::GuildMemberRemove(_) => "GUILD_MEMBER_REMOVE",
            Self::GuildRoleCreate(_) => "GUILD_ROLE_CREATE",
            Self::GuildRoleUpdate(_) => "GUILD_ROLE_UPDATE",
            Self::GuildRoleDelete(_) => "GUILD_ROLE_DELETE",
            Self::MessageCreate(_) => "MESSAGE_CREATE",
            Self::MessageUpdate(_) => "MESSAGE_UPDATE",
            Self::MessageDelete(_) => "MESSAGE_DELETE",
            Self::MessageDeleteBulk(_) => "MESSAGE_DELETE_BULK",
            Self::InteractionCreate(_) => "INTERACTION_CREATE",
            Self::UserUpdate(_) => "USER_UPDATE",
            Self::Raw { name, .. } => name,
        }
    }

    /// Parse a dispatch payload. Returns an error only if the payload is invalid JSON.
    pub fn from_dispatch(name: &str, data: &[u8]) -> Result<Self> {
        fn parse<T: serde::de::DeserializeOwned>(data: &[u8]) -> Result<T> {
            sonic_rs::from_slice(data).map_err(Error::from)
        }

        let event = match name {
            "READY" => Self::Ready(Box::new(parse::<Ready>(data)?)),
            "RESUMED" => Self::Resumed,
            "GUILD_CREATE" => Self::GuildCreate(Box::new(parse::<Guild>(data)?)),
            "GUILD_UPDATE" => Self::GuildUpdate(Box::new(parse::<Guild>(data)?)),
            "GUILD_DELETE" => Self::GuildDelete(parse::<GuildDeleteEvent>(data)?),
            "CHANNEL_CREATE" => Self::ChannelCreate(Box::new(parse::<Channel>(data)?)),
            "CHANNEL_UPDATE" => Self::ChannelUpdate(Box::new(parse::<Channel>(data)?)),
            "CHANNEL_DELETE" => Self::ChannelDelete(Box::new(parse::<Channel>(data)?)),
            "GUILD_MEMBER_ADD" => Self::GuildMemberAdd(Box::new(parse::<Member>(data)?)),
            "GUILD_MEMBER_UPDATE" => Self::GuildMemberUpdate(Box::new(parse::<Member>(data)?)),
            "GUILD_MEMBER_REMOVE" => Self::GuildMemberRemove(parse::<MemberRemoveEvent>(data)?),
            "GUILD_ROLE_CREATE" => Self::GuildRoleCreate(parse::<RoleEvent>(data)?),
            "GUILD_ROLE_UPDATE" => Self::GuildRoleUpdate(parse::<RoleEvent>(data)?),
            "GUILD_ROLE_DELETE" => Self::GuildRoleDelete(parse::<RoleDeleteEvent>(data)?),
            "MESSAGE_CREATE" => Self::MessageCreate(Box::new(parse::<Message>(data)?)),
            "MESSAGE_UPDATE" => Self::MessageUpdate(Box::new(parse::<MessageUpdateEvent>(data)?)),
            "MESSAGE_DELETE" => Self::MessageDelete(parse::<MessageDeleteEvent>(data)?),
            "MESSAGE_DELETE_BULK" => {
                Self::MessageDeleteBulk(parse::<MessageDeleteBulkEvent>(data)?)
            }
            "INTERACTION_CREATE" => Self::InteractionCreate(Box::new(parse::<Interaction>(data)?)),
            "USER_UPDATE" => Self::UserUpdate(Box::new(parse::<User>(data)?)),
            other => Self::Raw {
                name: other.to_string(),
                data: parse::<Value>(data)?,
            },
        };
        Ok(event)
    }

    /// The message if this is a `MESSAGE_CREATE` event.
    pub fn as_message(&self) -> Option<&Message> {
        match self {
            Self::MessageCreate(message) => Some(message),
            _ => None,
        }
    }

    /// The interaction if this is an `INTERACTION_CREATE` event.
    pub fn as_interaction(&self) -> Option<&Interaction> {
        match self {
            Self::InteractionCreate(interaction) => Some(interaction),
            _ => None,
        }
    }
}
