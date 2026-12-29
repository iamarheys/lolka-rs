//! Permission bitfields and channel overwrites.
//!
//! Lolka transmits permissions as decimal strings (`"7718575921164023"`),
//! using Discord-compatible bit positions. [`Permissions`] parses them once and
//! gives cheap bit tests.

use std::fmt;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXor, BitXorAssign, Not};
use std::str::FromStr;

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A set of permission flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Permissions(u64);

#[allow(non_upper_case_globals)]
impl Permissions {
    /// No permissions.
    pub const NONE: Self = Self(0);
    /// Allows creation of instant invites.
    pub const CREATE_INSTANT_INVITE: Self = Self(1 << 0);
    /// Allows kicking members.
    pub const KICK_MEMBERS: Self = Self(1 << 1);
    /// Allows banning members.
    pub const BAN_MEMBERS: Self = Self(1 << 2);
    /// Allows all permissions and bypasses channel overwrites.
    pub const ADMINISTRATOR: Self = Self(1 << 3);
    /// Allows management and editing of channels.
    pub const MANAGE_CHANNELS: Self = Self(1 << 4);
    /// Allows management and editing of the guild.
    pub const MANAGE_GUILD: Self = Self(1 << 5);
    /// Allows adding reactions to messages.
    pub const ADD_REACTIONS: Self = Self(1 << 6);
    /// Allows viewing the audit log.
    pub const VIEW_AUDIT_LOG: Self = Self(1 << 7);
    /// Allows for using priority speaker in a voice channel.
    pub const PRIORITY_SPEAKER: Self = Self(1 << 8);
    /// Allows the user to go live.
    pub const STREAM: Self = Self(1 << 9);
    /// Allows viewing channels.
    pub const VIEW_CHANNEL: Self = Self(1 << 10);
    /// Allows sending messages in text channels.
    pub const SEND_MESSAGES: Self = Self(1 << 11);
    /// Allows sending TTS messages.
    pub const SEND_TTS_MESSAGES: Self = Self(1 << 12);
    /// Allows deleting and pinning messages.
    pub const MANAGE_MESSAGES: Self = Self(1 << 13);
    /// Allows embedding links.
    pub const EMBED_LINKS: Self = Self(1 << 14);
    /// Allows uploading files.
    pub const ATTACH_FILES: Self = Self(1 << 15);
    /// Allows reading message history.
    pub const READ_MESSAGE_HISTORY: Self = Self(1 << 16);
    /// Allows mentioning `@everyone` and all roles.
    pub const MENTION_EVERYONE: Self = Self(1 << 17);
    /// Allows using external emojis.
    pub const USE_EXTERNAL_EMOJIS: Self = Self(1 << 18);
    /// Allows viewing guild insights.
    pub const VIEW_GUILD_INSIGHTS: Self = Self(1 << 19);
    /// Allows connecting to voice channels.
    pub const CONNECT: Self = Self(1 << 20);
    /// Allows speaking in voice channels.
    pub const SPEAK: Self = Self(1 << 21);
    /// Allows muting members in voice channels.
    pub const MUTE_MEMBERS: Self = Self(1 << 22);
    /// Allows deafening members in voice channels.
    pub const DEAFEN_MEMBERS: Self = Self(1 << 23);
    /// Allows moving members between voice channels.
    pub const MOVE_MEMBERS: Self = Self(1 << 24);
    /// Allows using voice activity detection.
    pub const USE_VAD: Self = Self(1 << 25);
    /// Allows changing your own nickname.
    pub const CHANGE_NICKNAME: Self = Self(1 << 26);
    /// Allows managing nicknames of other members.
    pub const MANAGE_NICKNAMES: Self = Self(1 << 27);
    /// Allows managing roles.
    pub const MANAGE_ROLES: Self = Self(1 << 28);
    /// Allows managing webhooks.
    pub const MANAGE_WEBHOOKS: Self = Self(1 << 29);
    /// Allows managing emojis, stickers and soundboard sounds.
    pub const MANAGE_GUILD_EXPRESSIONS: Self = Self(1 << 30);
    /// Allows using application (slash) commands.
    pub const USE_APPLICATION_COMMANDS: Self = Self(1 << 31);
    /// Allows requesting to speak in stage channels.
    pub const REQUEST_TO_SPEAK: Self = Self(1 << 32);
    /// Allows creating, editing and deleting scheduled events.
    pub const MANAGE_EVENTS: Self = Self(1 << 33);
    /// Allows managing threads.
    pub const MANAGE_THREADS: Self = Self(1 << 34);
    /// Allows creating public threads.
    pub const CREATE_PUBLIC_THREADS: Self = Self(1 << 35);
    /// Allows creating private threads.
    pub const CREATE_PRIVATE_THREADS: Self = Self(1 << 36);
    /// Allows using external stickers.
    pub const USE_EXTERNAL_STICKERS: Self = Self(1 << 37);
    /// Allows sending messages in threads.
    pub const SEND_MESSAGES_IN_THREADS: Self = Self(1 << 38);
    /// Allows using embedded activities.
    pub const USE_EMBEDDED_ACTIVITIES: Self = Self(1 << 39);
    /// Allows timing out members.
    pub const MODERATE_MEMBERS: Self = Self(1 << 40);
    /// Allows viewing creator monetization analytics.
    pub const VIEW_CREATOR_MONETIZATION_ANALYTICS: Self = Self(1 << 41);
    /// Allows using soundboard sounds.
    pub const USE_SOUNDBOARD: Self = Self(1 << 42);
    /// Allows creating guild expressions (emojis, stickers, sounds).
    pub const CREATE_GUILD_EXPRESSIONS: Self = Self(1 << 43);
    /// Allows creating scheduled events.
    pub const CREATE_EVENTS: Self = Self(1 << 44);
    /// Allows using external soundboard sounds.
    pub const USE_EXTERNAL_SOUNDS: Self = Self(1 << 45);
    /// Allows sending voice messages.
    pub const SEND_VOICE_MESSAGES: Self = Self(1 << 46);
    /// Allows sending polls.
    pub const SEND_POLLS: Self = Self(1 << 49);
    /// Allows using external applications.
    pub const USE_EXTERNAL_APPS: Self = Self(1 << 50);

    /// Lolka alias covering member management permissions
    /// (`KICK_MEMBERS | BAN_MEMBERS`).
    pub const MANAGE_MEMBERS: Self = Self(Self::KICK_MEMBERS.0 | Self::BAN_MEMBERS.0);

    /// All bits known to this crate.
    pub const ALL: Self = Self((1 << 51) - 1);

    /// Build a permission set from raw bits, keeping unknown bits.
    #[inline]
    pub const fn from_bits_retain(bits: u64) -> Self {
        Self(bits)
    }

    /// Build a permission set from raw bits, dropping unknown bits.
    #[inline]
    pub const fn from_bits_truncate(bits: u64) -> Self {
        Self(bits & Self::ALL.0)
    }

    /// The raw bit representation.
    #[inline]
    pub const fn bits(self) -> u64 {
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

    /// Returns `true` if the set includes `ADMINISTRATOR`.
    #[inline]
    pub const fn is_administrator(self) -> bool {
        self.contains(Self::ADMINISTRATOR)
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

    /// Does `self` grant `needed`, either directly or via `ADMINISTRATOR`?
    #[inline]
    pub const fn has(self, needed: Self) -> bool {
        self.is_administrator() || self.contains(needed)
    }
}

impl fmt::Display for Permissions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl FromStr for Permissions {
    type Err = std::num::ParseIntError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.trim().parse::<u64>().map(Self)
    }
}

impl From<u64> for Permissions {
    fn from(value: u64) -> Self {
        Self(value)
    }
}

impl From<Permissions> for u64 {
    fn from(value: Permissions) -> Self {
        value.0
    }
}

impl Serialize for Permissions {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.collect_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for Permissions {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct PermissionsVisitor;

        impl Visitor<'_> for PermissionsVisitor {
            type Value = Permissions;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a permission bitfield as a decimal string or integer")
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                value
                    .trim()
                    .parse::<u64>()
                    .map(Permissions)
                    .map_err(|_| E::custom(format!("invalid permissions bitfield: {value:?}")))
            }

            fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                Ok(Permissions(value))
            }

            fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                u64::try_from(value)
                    .map(Permissions)
                    .map_err(|_| E::custom(format!("negative permissions bitfield: {value}")))
            }
        }

        deserializer.deserialize_any(PermissionsVisitor)
    }
}

impl BitOr for Permissions {
    type Output = Self;
    #[inline]
    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for Permissions {
    #[inline]
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for Permissions {
    type Output = Self;
    #[inline]
    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for Permissions {
    #[inline]
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

impl BitXor for Permissions {
    type Output = Self;
    #[inline]
    fn bitxor(self, rhs: Self) -> Self::Output {
        Self(self.0 ^ rhs.0)
    }
}

impl BitXorAssign for Permissions {
    #[inline]
    fn bitxor_assign(&mut self, rhs: Self) {
        self.0 ^= rhs.0;
    }
}

impl Not for Permissions {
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
    fn parses_string_and_integer() {
        let from_str: Permissions = sonic_rs::from_str("\"7718575921164023\"").unwrap();
        let from_num: Permissions = sonic_rs::from_str("7718575921164023").unwrap();
        assert_eq!(from_str, from_num);
        assert!(from_str.contains(Permissions::SEND_MESSAGES));
        assert!(!from_str.contains(Permissions::ADMINISTRATOR));
    }

    #[test]
    fn serializes_as_decimal_string() {
        let perms = Permissions::VIEW_CHANNEL | Permissions::SEND_MESSAGES;
        assert_eq!(sonic_rs::to_string(&perms).unwrap(), "\"3072\"");
        assert_eq!(perms.to_string(), "3072");
    }

    #[test]
    fn administrator_grants_everything() {
        let admin = Permissions::ADMINISTRATOR;
        assert!(admin.has(Permissions::MANAGE_GUILD));
        assert!(!Permissions::SEND_MESSAGES.has(Permissions::MANAGE_GUILD));
    }

    #[test]
    fn retains_unknown_bits() {
        let custom = Permissions::from_bits_retain(1 << 60);
        assert_eq!(custom.bits(), 1 << 60);
        assert!(!custom.is_empty());
    }
}
