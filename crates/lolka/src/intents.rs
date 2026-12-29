//! Gateway intents.
//!
//! The bit layout matches the Discord-compatible intent bits used by Lolka.
//! `Intents::default()` subscribes to everything except the privileged
//! `GUILD_MEMBERS`, `GUILD_PRESENCES` and `MESSAGE_CONTENT` intents.

use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXor, BitXorAssign, Not};

use serde::{Deserialize, Serialize};

/// A set of Gateway intent flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Intents(pub u32);

impl Default for Intents {
    /// Returns [`Intents::DEFAULT`] (all non-privileged intents).
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[allow(non_upper_case_globals)]
impl Intents {
    /// No intents at all.
    pub const NONE: Self = Self(0);

    /// Guild and channel lifecycle events (also required for most guild events).
    pub const GUILDS: Self = Self(1 << 0);
    /// Member join/update/leave events. **Privileged.**
    pub const GUILD_MEMBERS: Self = Self(1 << 1);
    /// Moderation events such as bans and audit log entries.
    pub const GUILD_MODERATION: Self = Self(1 << 2);
    /// Emoji, sticker and soundboard events.
    pub const GUILD_EXPRESSIONS: Self = Self(1 << 3);
    /// Integration events.
    pub const GUILD_INTEGRATIONS: Self = Self(1 << 4);
    /// Webhook update events.
    pub const GUILD_WEBHOOKS: Self = Self(1 << 5);
    /// Invite create/delete events.
    pub const GUILD_INVITES: Self = Self(1 << 6);
    /// Voice state update events.
    pub const GUILD_VOICE_STATES: Self = Self(1 << 7);
    /// Presence update events. **Privileged.**
    pub const GUILD_PRESENCES: Self = Self(1 << 8);
    /// Guild message create/update/delete events.
    pub const GUILD_MESSAGES: Self = Self(1 << 9);
    /// Reaction events in guild messages.
    pub const GUILD_MESSAGE_REACTIONS: Self = Self(1 << 10);
    /// Typing start events in guild channels.
    pub const GUILD_MESSAGE_TYPING: Self = Self(1 << 11);
    /// Direct message create/update/delete events.
    pub const DIRECT_MESSAGES: Self = Self(1 << 12);
    /// Reaction events in direct messages.
    pub const DIRECT_MESSAGE_REACTIONS: Self = Self(1 << 13);
    /// Typing start events in direct messages.
    pub const DIRECT_MESSAGE_TYPING: Self = Self(1 << 14);
    /// Content of messages (required to read `content`, embeds, components, ...). **Privileged.**
    pub const MESSAGE_CONTENT: Self = Self(1 << 15);
    /// Scheduled event events.
    pub const GUILD_SCHEDULED_EVENTS: Self = Self(1 << 16);

    /// All defined intents (including privileged ones).
    pub const ALL: Self = Self(
        Self::GUILDS.0
            | Self::GUILD_MEMBERS.0
            | Self::GUILD_MODERATION.0
            | Self::GUILD_EXPRESSIONS.0
            | Self::GUILD_INTEGRATIONS.0
            | Self::GUILD_WEBHOOKS.0
            | Self::GUILD_INVITES.0
            | Self::GUILD_VOICE_STATES.0
            | Self::GUILD_PRESENCES.0
            | Self::GUILD_MESSAGES.0
            | Self::GUILD_MESSAGE_REACTIONS.0
            | Self::GUILD_MESSAGE_TYPING.0
            | Self::DIRECT_MESSAGES.0
            | Self::DIRECT_MESSAGE_REACTIONS.0
            | Self::DIRECT_MESSAGE_TYPING.0
            | Self::MESSAGE_CONTENT.0
            | Self::GUILD_SCHEDULED_EVENTS.0,
    );

    /// Intents enabled by default: everything except the three privileged ones.
    pub const DEFAULT: Self = Self(
        Self::ALL.0 & !(Self::GUILD_MEMBERS.0 | Self::GUILD_PRESENCES.0 | Self::MESSAGE_CONTENT.0),
    );

    /// Convenience constructor equivalent to [`Intents::NONE`].
    #[inline]
    pub const fn empty() -> Self {
        Self::NONE
    }

    /// All defined intents, including privileged ones.
    #[inline]
    pub const fn all() -> Self {
        Self::ALL
    }

    /// Build intents from raw bits, dropping unknown bits.
    #[inline]
    pub const fn from_bits_truncate(bits: u32) -> Self {
        Self(bits & Self::ALL.0)
    }

    /// Build intents from raw bits, returning `None` if unknown bits are set.
    #[inline]
    pub const fn from_bits(bits: u32) -> Option<Self> {
        if bits & !Self::ALL.0 == 0 {
            Some(Self(bits))
        } else {
            None
        }
    }

    /// The raw bit representation.
    #[inline]
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` if all flags of `other` are set in `self`.
    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// Returns `true` if any flag of `other` is set in `self`.
    #[inline]
    pub const fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    /// Returns `true` if no flags are set.
    #[inline]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Add flags from `other` to `self`.
    #[inline]
    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    /// Remove flags of `other` from `self`.
    #[inline]
    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }

    /// Combine two intent sets.
    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl BitOr for Intents {
    type Output = Self;
    #[inline]
    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for Intents {
    #[inline]
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for Intents {
    type Output = Self;
    #[inline]
    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for Intents {
    #[inline]
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

impl BitXor for Intents {
    type Output = Self;
    #[inline]
    fn bitxor(self, rhs: Self) -> Self::Output {
        Self(self.0 ^ rhs.0)
    }
}

impl BitXorAssign for Intents {
    #[inline]
    fn bitxor_assign(&mut self, rhs: Self) {
        self.0 ^= rhs.0;
    }
}

impl Not for Intents {
    type Output = Self;
    #[inline]
    fn not(self) -> Self::Output {
        Self(!self.0 & Self::ALL.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_excludes_privileged_intents() {
        let default = Intents::default();
        assert!(default.contains(Intents::GUILDS));
        assert!(default.contains(Intents::GUILD_MESSAGES));
        assert!(!default.contains(Intents::GUILD_MEMBERS));
        assert!(!default.contains(Intents::GUILD_PRESENCES));
        assert!(!default.contains(Intents::MESSAGE_CONTENT));
    }

    #[test]
    fn bits_match_documented_values() {
        assert_eq!(Intents::GUILDS.bits(), 1);
        assert_eq!(Intents::GUILD_MESSAGES.bits(), 1 << 9);
        assert_eq!((Intents::GUILDS | Intents::GUILD_MESSAGES).bits(), 513);
        assert_eq!(Intents::MESSAGE_CONTENT.bits(), 32768);
        // DEFAULT + the three privileged intents == ALL
        assert_eq!(
            Intents::DEFAULT.bits()
                | Intents::GUILD_MEMBERS.bits()
                | Intents::GUILD_PRESENCES.bits()
                | Intents::MESSAGE_CONTENT.bits(),
            Intents::ALL.bits()
        );
    }

    #[test]
    fn intents_serialize_as_plain_number() {
        let intents = Intents::GUILDS | Intents::GUILD_MESSAGES;
        assert_eq!(sonic_rs::to_string(&intents).unwrap(), "513");
        let parsed: Intents = sonic_rs::from_str("513").unwrap();
        assert_eq!(parsed, intents);
    }
}
