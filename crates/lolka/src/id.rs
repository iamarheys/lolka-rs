//! Typed 64-bit snowflake identifiers.
//!
//! Lolka sends snowflakes as decimal strings (for example `"1234567890123456"`).
//! Parsing them into `u64` once and keeping the type marker in [`Id<T>`] gives
//! us zero-cost, allocation-free, type-safe identifiers that still serialize
//! back to strings exactly like the API expects.

use std::fmt;
use std::marker::PhantomData;
use std::str::FromStr;

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A typed Lolka snowflake stored as a `u64`.
///
/// `Id<T>` is `Copy` and has no heap allocations. The type parameter `T` is a
/// zero-sized marker (see [`UserMarker`], [`GuildMarker`], ...) that prevents
/// accidentally passing a channel id where a message id is expected.
pub struct Id<T> {
    value: u64,
    _marker: PhantomData<fn() -> T>,
}

impl<T> Id<T> {
    /// Create a new identifier from its numeric value.
    #[inline]
    pub const fn new(value: u64) -> Self {
        Self {
            value,
            _marker: PhantomData,
        }
    }

    /// Return the numeric value.
    #[inline]
    pub const fn get(self) -> u64 {
        self.value
    }

    /// Alias for [`Id::get`].
    #[inline]
    pub const fn as_u64(self) -> u64 {
        self.value
    }
}

impl<T> Clone for Id<T> {
    #[inline]
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Id<T> {}

impl<T> Default for Id<T> {
    /// The zero identifier (used only by `Default` of model structs; a real
    /// snowflake is never zero).
    #[inline]
    fn default() -> Self {
        Self::new(0)
    }
}

impl<T> PartialEq for Id<T> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl<T> Eq for Id<T> {}

impl<T> PartialOrd for Id<T> {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl<T> Ord for Id<T> {
    #[inline]
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.value.cmp(&other.value)
    }
}

impl<T> std::hash::Hash for Id<T> {
    #[inline]
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.value.hash(state);
    }
}

impl<T> fmt::Debug for Id<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut buffer = itoa::Buffer::new();
        f.write_str(buffer.format(self.value))
    }
}

impl<T> fmt::Display for Id<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut buffer = itoa::Buffer::new();
        f.write_str(buffer.format(self.value))
    }
}

impl<T> From<u64> for Id<T> {
    #[inline]
    fn from(value: u64) -> Self {
        Self::new(value)
    }
}

impl<T> From<Id<T>> for u64 {
    #[inline]
    fn from(value: Id<T>) -> Self {
        value.value
    }
}

impl<T> FromStr for Id<T> {
    type Err = ParseIdError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        parse_snowflake(s)
            .map(Self::new)
            .ok_or_else(|| ParseIdError(s.to_owned()))
    }
}

/// Error returned when a string is not a valid snowflake.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseIdError(pub String);

impl fmt::Display for ParseIdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid snowflake: {:?}", self.0)
    }
}

impl std::error::Error for ParseIdError {}

impl<T> Serialize for Id<T> {
    #[inline]
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        // Lolka represents snowflakes as strings in JSON.
        let mut buffer = itoa::Buffer::new();
        serializer.serialize_str(buffer.format(self.value))
    }
}

/// Parse a decimal snowflake.
///
/// Real snowflakes have at most 19 digits and no surrounding whitespace. For
/// that common case an unchecked (but provably overflow-free) multiply-add
/// loop is about 20% faster than the generic `str::parse` state machine. All
/// other inputs use the standard parser, preserving trimming, `+` and full
/// `u64` range support.
#[inline]
fn parse_snowflake(value: &str) -> Option<u64> {
    let bytes = value.as_bytes();
    if bytes.is_empty()
        || bytes.len() > 19
        || !bytes[0].is_ascii_digit()
        || !bytes[bytes.len() - 1].is_ascii_digit()
    {
        return value.trim().parse::<u64>().ok();
    }
    let mut parsed = 0u64;
    for &byte in bytes {
        let digit = byte.wrapping_sub(b'0');
        if digit > 9 {
            return None;
        }
        // At most 19 decimal digits fit in u64: 10^19 - 1 < u64::MAX.
        parsed = parsed * 10 + u64::from(digit);
    }
    Some(parsed)
}

struct IdVisitor<T>(PhantomData<T>);

impl<T> Visitor<'_> for IdVisitor<T> {
    type Value = Id<T>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a snowflake as a decimal string or an integer")
    }

    fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        parse_snowflake(value)
            .map(Id::new)
            .ok_or_else(|| E::custom(format!("invalid snowflake: {value:?}")))
    }

    fn visit_string<E>(self, value: String) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        self.visit_str(&value)
    }

    fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(Id::new(value))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        u64::try_from(value)
            .map(Id::new)
            .map_err(|_| E::custom(format!("negative snowflake: {value}")))
    }

    fn visit_u128<E>(self, value: u128) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        u64::try_from(value)
            .map(Id::new)
            .map_err(|_| E::custom(format!("snowflake out of range: {value}")))
    }
}

impl<'de, T> Deserialize<'de> for Id<T> {
    #[inline]
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(IdVisitor(PhantomData))
    }
}

macro_rules! markers {
    ($($(#[$meta:meta])* $marker:ident => $alias:ident),+ $(,)?) => {
        $(
            $(#[$meta])*
            #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
            pub struct $marker;

            /// Typed snowflake alias.
            pub type $alias = Id<$marker>;
        )+
    };
}

markers! {
    /// Marker for user identifiers.
    UserMarker => UserId,
    /// Marker for guild (server) identifiers.
    GuildMarker => GuildId,
    /// Marker for channel identifiers.
    ChannelMarker => ChannelId,
    /// Marker for message identifiers.
    MessageMarker => MessageId,
    /// Marker for role identifiers.
    RoleMarker => RoleId,
    /// Marker for interaction identifiers.
    InteractionMarker => InteractionId,
    /// Marker for application command identifiers.
    CommandMarker => CommandId,
    /// Marker for application identifiers.
    ApplicationMarker => ApplicationId,
    /// Marker for emoji identifiers.
    EmojiMarker => EmojiId,
    /// Marker for attachment identifiers.
    AttachmentMarker => AttachmentId,
    /// Marker for webhook identifiers.
    WebhookMarker => WebhookId,
    /// Marker for identifiers whose type is unknown or mixed.
    GenericMarker => GenericId,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_is_copy_and_displayed_as_number() {
        let id: UserId = Id::new(1234567890123456);
        let copy = id;
        assert_eq!(copy, id);
        assert_eq!(id.to_string(), "1234567890123456");
        assert_eq!(id.get(), 1234567890123456);
    }

    #[test]
    fn id_deserializes_from_string_and_number() {
        let from_str: UserId = sonic_rs::from_str("\"123456789\"").unwrap();
        let from_num: UserId = sonic_rs::from_str("123456789").unwrap();
        assert_eq!(from_str, from_num);
        assert_eq!(from_str.get(), 123456789);
    }

    #[test]
    fn id_serializes_as_string() {
        let id = UserId::new(42);
        assert_eq!(sonic_rs::to_string(&id).unwrap(), "\"42\"");
    }

    #[test]
    fn id_parsing_rejects_garbage() {
        assert!("abc".parse::<UserId>().is_err());
        assert!("-1".parse::<UserId>().is_err());
        assert!("18446744073709551616".parse::<UserId>().is_err());
        assert_eq!(
            "18446744073709551615".parse::<UserId>().unwrap().get(),
            u64::MAX
        );
        assert!(" 77 ".parse::<UserId>().unwrap().get() == 77);
    }

    #[test]
    fn ids_of_different_types_are_distinct_types() {
        fn takes_user(_: UserId) {}
        takes_user(Id::new(1));
        // takes_user(Id::<GuildMarker>::new(1)); // must not compile
    }
}
