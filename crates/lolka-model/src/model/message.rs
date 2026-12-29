//! Message models and the outgoing message payload.

use serde::{Deserialize, Serialize};
use sonic_rs::Value;

use super::{
    AllowedMentions, Attachment, Channel, Component, Embed, Member, MessageReference, Reaction,
    ResolvedData, User,
};
use crate::id::*;

open_enum! {
    /// Type of a message.
    #[derive(Default)]
    pub enum MessageKind: u8 {
        /// A regular user message.
        #[default]
        Default = 0,
        /// A system message about adding a recipient.
        RecipientAdd = 1,
        /// A system message about removing a recipient.
        RecipientRemove = 2,
        /// A system message about a call.
        Call = 3,
        /// A system message about a channel name change.
        ChannelNameChange = 4,
        /// A system message about a channel icon change.
        ChannelIconChange = 5,
        /// A system message about a pinned message.
        ChannelPinnedMessage = 6,
        /// A system message about a user joining.
        UserJoin = 7,
        /// A boost message.
        GuildBoost = 8,
        /// A boost tier 1 message.
        GuildBoostTier1 = 9,
        /// A boost tier 2 message.
        GuildBoostTier2 = 10,
        /// A boost tier 3 message.
        GuildBoostTier3 = 11,
        /// A system message about a channel follow.
        ChannelFollowAdd = 12,
        /// A thread created message.
        ThreadCreated = 18,
        /// A reply message.
        Reply = 19,
        /// A slash command invocation message.
        ChatInputCommand = 20,
        /// A thread starter message.
        ThreadStarterMessage = 21,
        /// A guild invite reminder.
        GuildInviteReminder = 22,
        /// A context menu command invocation message.
        ContextMenuCommand = 23,
        /// An auto moderation action message.
        AutoModerationAction = 24,
        /// A role subscription purchase message.
        RoleSubscriptionPurchase = 25,
        /// An interaction premium upsell message.
        InteractionPremiumUpsell = 26,
        /// A stage start message.
        StageStart = 27,
        /// A stage end message.
        StageEnd = 28,
        /// A stage speaker message.
        StageSpeaker = 29,
        /// A stage topic message.
        StageTopic = 31,
        /// A guild application premium subscription message.
        GuildApplicationPremiumSubscription = 32,
    }
}

/// A message sent in a channel.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Message {
    /// Message snowflake.
    pub id: Id<MessageMarker>,
    /// Channel the message was sent in.
    #[serde(default)]
    pub channel_id: Id<ChannelMarker>,
    /// Guild the message was sent in (`None` for DMs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<Id<GuildMarker>>,
    /// Author of the message.
    #[serde(default)]
    pub author: User,
    /// Guild member data of the author (for messages in guilds).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub member: Option<Member>,
    /// Text content.
    #[serde(default)]
    pub content: String,
    /// When the message was sent (ISO8601).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<String>,
    /// When the message was last edited (ISO8601).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edited_timestamp: Option<String>,
    /// Whether the message was sent as TTS.
    #[serde(default)]
    pub tts: bool,
    /// Whether `@everyone` was mentioned.
    #[serde(default)]
    pub mention_everyone: bool,
    /// Users mentioned in the message.
    #[serde(default)]
    pub mentions: Vec<User>,
    /// Roles mentioned in the message.
    #[serde(default)]
    pub mention_roles: Vec<Id<RoleMarker>>,
    /// Channels mentioned in the message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mention_channels: Option<Vec<Value>>,
    /// Attachments of the message.
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    /// Embeds of the message.
    #[serde(default)]
    pub embeds: Vec<Embed>,
    /// Reactions on the message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reactions: Option<Vec<Reaction>>,
    /// Message nonce (string or integer).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nonce: Option<Value>,
    /// Whether the message is pinned.
    #[serde(default)]
    pub pinned: bool,
    /// Webhook that sent the message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webhook_id: Option<Id<WebhookMarker>>,
    /// Message type.
    #[serde(rename = "type", default)]
    pub kind: MessageKind,
    /// Reply / forward reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_reference: Option<MessageReference>,
    /// Message flags.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flags: Option<u64>,
    /// The message this message replies to (if present in the payload).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referenced_message: Option<Box<Message>>,
    /// Thread started from this message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<Box<Channel>>,
    /// Components attached to the message.
    #[serde(default)]
    pub components: Vec<Component>,
    /// Sticker items of the message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sticker_items: Option<Vec<Value>>,
    /// Position of the message in a thread.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<u64>,
    /// Resolved entities (interaction-like payloads).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved: Option<ResolvedData>,
    /// Poll attached to the message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poll: Option<Value>,
    /// Call information.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call: Option<Value>,
    /// Interaction metadata.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interaction: Option<Value>,
    /// Application id (for interaction responses).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application_id: Option<Id<ApplicationMarker>>,
    /// Activity metadata.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity: Option<Value>,
}

impl Message {
    /// Whether the message was sent in a DM (no guild).
    pub fn is_dm(&self) -> bool {
        self.guild_id.is_none()
    }

    /// Whether the message was sent by a bot.
    pub fn is_from_bot(&self) -> bool {
        self.author.bot
    }

    /// Whether the message was edited.
    pub fn is_edited(&self) -> bool {
        self.edited_timestamp.is_some()
    }

    /// Whether any of the bits in `flag` are set on this message.
    ///
    /// Flag constants live in [`flags`], for example
    /// `message.has_flag(flags::EPHEMERAL)`.
    pub fn has_flag(&self, flag: u64) -> bool {
        self.flags.is_some_and(|flags| flags & flag != 0)
    }

    /// Whether this message is an ephemeral interaction response.
    pub fn is_ephemeral(&self) -> bool {
        self.has_flag(flags::EPHEMERAL)
    }

    /// Whether the message has any components.
    pub fn has_components(&self) -> bool {
        !self.components.is_empty()
    }
}

/// Partial message data received in `MESSAGE_UPDATE` events.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MessageUpdateEvent {
    /// Message id.
    pub id: Id<MessageMarker>,
    /// Channel id.
    #[serde(default)]
    pub channel_id: Id<ChannelMarker>,
    /// Guild id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<Id<GuildMarker>>,
    /// Author (may be absent in partial updates).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<User>,
    /// New content, if changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// Timestamp.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<String>,
    /// Edit timestamp.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edited_timestamp: Option<String>,
    /// New embeds, if changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embeds: Option<Vec<Embed>>,
    /// New components, if changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub components: Option<Vec<Component>>,
    /// New attachments, if changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<Attachment>>,
    /// Pinned state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pinned: Option<bool>,
    /// Flags.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flags: Option<u64>,
    /// Mentions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mentions: Option<Vec<User>>,
    /// Role mentions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mention_roles: Option<Vec<Id<RoleMarker>>>,
    /// TTS flag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tts: Option<bool>,
    /// Message reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_reference: Option<MessageReference>,
}

/// Payload of a `MESSAGE_DELETE` event.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MessageDeleteEvent {
    /// Id of the deleted message.
    pub id: Id<MessageMarker>,
    /// Channel of the deleted message.
    #[serde(default)]
    pub channel_id: Id<ChannelMarker>,
    /// Guild of the deleted message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<Id<GuildMarker>>,
}

/// Payload of a `MESSAGE_DELETE_BULK` event.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MessageDeleteBulkEvent {
    /// Ids of the deleted messages.
    #[serde(default)]
    pub ids: Vec<Id<MessageMarker>>,
    /// Channel of the deleted messages.
    #[serde(default)]
    pub channel_id: Id<ChannelMarker>,
    /// Guild of the deleted messages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<Id<GuildMarker>>,
}

/// Message flags used by the API.
pub mod flags {
    /// Suppress embeds generated from links.
    pub const SUPPRESS_EMBEDS: u64 = 1 << 2;
    /// The message is ephemeral (only visible to the invoking user).
    pub const EPHEMERAL: u64 = 1 << 6;
    /// The message is a voice message.
    pub const IS_VOICE_MESSAGE: u64 = 1 << 13;
    /// The message uses components V2.
    pub const IS_COMPONENTS_V2: u64 = 1 << 15;
}

/// Outgoing message payload used for sending and editing messages.
///
/// ```
/// use lolka_model::{Embed, MessagePayload};
///
/// let payload = MessagePayload::new()
///     .content("Привет из Rust!")
///     .embed(Embed::new().title("clippy").description("Всё чисто"));
/// assert_eq!(payload.content.as_deref(), Some("Привет из Rust!"));
/// ```
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MessagePayload {
    /// Message text (up to 2000 characters).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// Nonce used to deduplicate messages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nonce: Option<Value>,
    /// Whether to send as TTS.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tts: Option<bool>,
    /// Embeds (up to 10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embeds: Option<Vec<Embed>>,
    /// Allowed mentions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed_mentions: Option<AllowedMentions>,
    /// Reply reference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_reference: Option<MessageReference>,
    /// Components (buttons, selects, ...).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub components: Option<Vec<Component>>,
    /// Sticker ids.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sticker_ids: Option<Vec<Id<GenericMarker>>>,
    /// Message flags (see [`flags`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flags: Option<u64>,
    /// Attachments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<Value>>,
    /// Poll.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poll: Option<Value>,
}

impl MessagePayload {
    /// Maximum message content length.
    pub const CONTENT_LIMIT: usize = 2000;
    /// Maximum number of embeds per message.
    pub const EMBED_COUNT_LIMIT: usize = 10;

    /// Create an empty payload.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a payload with text content.
    pub fn text(content: impl Into<String>) -> Self {
        Self::new().content(content)
    }

    /// Set the content.
    pub fn content(mut self, content: impl Into<String>) -> Self {
        self.content = Some(content.into());
        self
    }

    /// Add a single embed.
    pub fn embed(mut self, embed: Embed) -> Self {
        self.embeds.get_or_insert_with(Vec::new).push(embed);
        self
    }

    /// Replace the embeds.
    pub fn embeds(mut self, embeds: Vec<Embed>) -> Self {
        self.embeds = Some(embeds);
        self
    }

    /// Replace the components.
    pub fn components(mut self, components: Vec<Component>) -> Self {
        self.components = Some(components);
        self
    }

    /// Set the allowed mentions.
    pub fn allowed_mentions(mut self, allowed: AllowedMentions) -> Self {
        self.allowed_mentions = Some(allowed);
        self
    }

    /// Set a deduplication nonce (string or integer JSON value).
    ///
    /// Useful when automatically retrying a send: the server can reject a
    /// duplicate nonce instead of posting the same message twice. The nonce is
    /// sent as the `nonce` field and is not shown in message content.
    pub fn nonce(mut self, nonce: impl Into<Value>) -> Self {
        self.nonce = Some(nonce.into());
        self
    }

    /// Set raw message flags.
    pub fn flags(mut self, flags: u64) -> Self {
        self.flags = Some(flags);
        self
    }

    /// Set or clear a single flag bit.
    pub fn with_flag(mut self, flag: u64, enabled: bool) -> Self {
        let mut flags = self.flags.unwrap_or(0);
        if enabled {
            flags |= flag;
        } else {
            flags &= !flag;
        }
        self.flags = Some(flags);
        self
    }

    /// Make the message ephemeral ("Only you can see this").
    pub fn ephemeral(self, ephemeral: bool) -> Self {
        self.with_flag(flags::EPHEMERAL, ephemeral)
    }

    /// Suppress link embeds.
    pub fn suppress_embeds(self, suppress: bool) -> Self {
        self.with_flag(flags::SUPPRESS_EMBEDS, suppress)
    }

    /// Reply to the given message.
    pub fn reply_to(mut self, message_id: Id<MessageMarker>) -> Self {
        self.message_reference = Some(MessageReference::reply(message_id));
        self
    }

    /// Set the TTS flag.
    pub fn tts(mut self, tts: bool) -> Self {
        self.tts = Some(tts);
        self
    }

    /// Whether the payload has no content at all.
    pub fn is_empty(&self) -> bool {
        self.content.is_none()
            && self.embeds.as_ref().is_none_or(Vec::is_empty)
            && self.components.as_ref().is_none_or(Vec::is_empty)
            && self.sticker_ids.as_ref().is_none_or(Vec::is_empty)
    }

    /// Check the payload against basic API limits.
    pub fn validate(&self) -> Result<(), PayloadError> {
        if let Some(content) = &self.content {
            let len = content.chars().count();
            if len > Self::CONTENT_LIMIT {
                return Err(PayloadError::ContentTooLong {
                    length: len,
                    limit: Self::CONTENT_LIMIT,
                });
            }
        }
        if let Some(embeds) = &self.embeds {
            if embeds.len() > Self::EMBED_COUNT_LIMIT {
                return Err(PayloadError::TooManyEmbeds {
                    count: embeds.len(),
                    limit: Self::EMBED_COUNT_LIMIT,
                });
            }
            let total: usize = embeds.iter().map(Embed::text_length).sum();
            if total > Embed::TOTAL_LIMIT {
                return Err(PayloadError::EmbedsTooLong {
                    length: total,
                    limit: Embed::TOTAL_LIMIT,
                });
            }
            for embed in embeds {
                embed.validate().map_err(PayloadError::Embed)?;
            }
        }
        if self.is_empty() {
            return Err(PayloadError::Empty);
        }
        Ok(())
    }
}

/// Errors returned by [`MessagePayload::validate`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PayloadError {
    /// The message text is too long.
    #[error("message content is too long: {length} > {limit} characters")]
    ContentTooLong {
        /// Actual length.
        length: usize,
        /// Allowed limit.
        limit: usize,
    },
    /// Too many embeds.
    #[error("too many embeds: {count} > {limit}")]
    TooManyEmbeds {
        /// Actual count.
        count: usize,
        /// Allowed limit.
        limit: usize,
    },
    /// The embeds together are too long.
    #[error("embeds are too long in total: {length} > {limit} characters")]
    EmbedsTooLong {
        /// Actual length.
        length: usize,
        /// Allowed limit.
        limit: usize,
    },
    /// One of the embeds is invalid.
    #[error(transparent)]
    Embed(#[from] super::EmbedValidationError),
    /// The payload contains nothing to send.
    #[error("message payload is empty")]
    Empty,
}

/// Alias kept for users who prefer the "builder" naming.
pub type MessageBuilder = MessagePayload;
