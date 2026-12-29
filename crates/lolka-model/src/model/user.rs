//! User and application models.

use serde::{Deserialize, Serialize};
use sonic_rs::Value;

use crate::id::*;

/// A Lolka user (or bot).
///
/// Unlike Discord, Lolka returns `avatar` and `banner` as ready-to-use URLs
/// (or `null`), and `discriminator` is always `"0"`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct User {
    /// The user's snowflake.
    pub id: Id<UserMarker>,
    /// The user's username.
    #[serde(default)]
    pub username: String,
    /// Legacy discriminator; Lolka currently always sends `"0"` (or `"0000"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discriminator: Option<String>,
    /// Display name shown in the UI.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub global_name: Option<String>,
    /// Full avatar URL or `null`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar: Option<String>,
    /// Decoration data for the avatar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar_decoration_data: Option<Value>,
    /// Whether this user is a bot.
    #[serde(default)]
    pub bot: bool,
    /// Whether this user is an official system user.
    #[serde(default)]
    pub system: bool,
    /// Public flags.
    #[serde(default)]
    pub flags: u64,
    /// Public flags (duplicate field sent by Lolka).
    #[serde(default)]
    pub public_flags: u64,
    /// Full banner URL or `null`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub banner: Option<String>,
    /// Accent color for the profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent_color: Option<u32>,
    /// Primary guild of the user.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary_guild: Option<Value>,
    /// Clan of the user.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clan: Option<Value>,
    /// Email (only for the current user with the right scope).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// Whether the email is verified.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verified: Option<bool>,
    /// User locale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    /// Whether MFA is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mfa_enabled: Option<bool>,
    /// User bio.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bio: Option<String>,
}

impl User {
    /// The name that should be displayed: `global_name` if present, else `username`.
    pub fn display_name(&self) -> &str {
        match self.global_name.as_deref() {
            Some(name) if !name.is_empty() => name,
            _ => &self.username,
        }
    }

    /// The classic tag (`username#discriminator`) when the discriminator is not `"0"`.
    pub fn tag(&self) -> String {
        match self.discriminator.as_deref() {
            Some(disc) if disc != "0" && disc != "0000" => format!("{}#{disc}", self.username),
            _ => self.username.clone(),
        }
    }

    /// The avatar URL, if the user has one.
    pub fn avatar_url(&self) -> Option<&str> {
        self.avatar.as_deref().filter(|url| !url.is_empty())
    }

    /// A mention that pings this user (`<@id>`).
    pub fn mention(&self) -> String {
        format!("<@{}>", self.id)
    }
}

/// Parameters for adding a bot to a guild.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct InstallParams {
    /// Permissions to request.
    #[serde(default)]
    pub permissions: Option<crate::permissions::Permissions>,
    /// OAuth2 scopes to request.
    #[serde(default)]
    pub scopes: Vec<String>,
}

/// An application (bot) object returned by `/oauth2/applications/@me` and READY.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Application {
    /// The application's snowflake.
    pub id: Id<ApplicationMarker>,
    /// Application name.
    #[serde(default)]
    pub name: String,
    /// Application description.
    #[serde(default)]
    pub description: String,
    /// Application flags.
    #[serde(default)]
    pub flags: u64,
    /// Full icon URL, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Whether the bot is public.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot_public: Option<bool>,
    /// Whether the bot requires the code grant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot_require_code_grant: Option<bool>,
    /// Owner of the application.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<User>,
    /// Install parameters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install_params: Option<InstallParams>,
    /// Approximate number of guilds the bot is in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approximate_guild_count: Option<u64>,
    /// Whether the application is a webhook-only application.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook: Option<bool>,
    /// Verification key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verify_key: Option<String>,
    /// Tags of the application.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Redirect URIs.
    #[serde(default)]
    pub redirect_uris: Vec<String>,
    /// Privacy policy URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub privacy_policy_url: Option<String>,
    /// Terms of service URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terms_of_service_url: Option<String>,
}

impl Application {
    /// Build the OAuth2 invite URL for this bot.
    ///
    /// `permissions` is a decimal permission bitfield.
    pub fn invite_url(&self, permissions: u64) -> String {
        format!(
            "https://lolka.app/oauth2/authorize?client_id={}&permissions={}&scope=bot+applications.commands",
            self.id, permissions
        )
    }
}
