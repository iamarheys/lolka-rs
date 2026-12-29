//! Rich embeds and a small builder for them.

use serde::{Deserialize, Serialize};

/// Common embed colors.
pub mod color {
    /// Rust brand orange.
    pub const RUST_ORANGE: u32 = 0xF74C00;
    /// Clippy's warning amber.
    pub const CLIPPY_AMBER: u32 = 0xF59E0B;
    /// Error red.
    pub const RED: u32 = 0xDC2626;
    /// Success green.
    pub const GREEN: u32 = 0x16A34A;
    /// Info blue.
    pub const BLUE: u32 = 0x2563EB;
    /// Neutral gray.
    pub const GRAY: u32 = 0x6B7280;
    /// Embed background color (dark).
    pub const DARK: u32 = 0x1F2937;
}

/// Footer of an embed.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct EmbedFooter {
    /// Footer text.
    #[serde(default)]
    pub text: String,
    /// URL of the footer icon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_url: Option<String>,
    /// Proxied URL of the footer icon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy_icon_url: Option<String>,
}

/// Image or thumbnail of an embed.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct EmbedImage {
    /// Source URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Proxied URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy_url: Option<String>,
    /// Height.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// Width.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
}

impl EmbedImage {
    /// Create an image from a URL.
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: Some(url.into()),
            ..Self::default()
        }
    }
}

/// Author block of an embed.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct EmbedAuthor {
    /// Author name.
    #[serde(default)]
    pub name: String,
    /// URL the author name links to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Author icon URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_url: Option<String>,
    /// Proxied icon URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy_icon_url: Option<String>,
}

/// Provider block of an embed.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct EmbedProvider {
    /// Provider name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Provider URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// Video block of an embed.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct EmbedVideo {
    /// Video URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Proxied URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy_url: Option<String>,
    /// Height.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// Width.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
}

/// A single field of an embed.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct EmbedField {
    /// Field name.
    #[serde(default)]
    pub name: String,
    /// Field value.
    #[serde(default)]
    pub value: String,
    /// Whether the field is displayed inline.
    #[serde(default)]
    pub inline: bool,
}

impl EmbedField {
    /// Create a new embed field.
    pub fn new(name: impl Into<String>, value: impl Into<String>, inline: bool) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
            inline,
        }
    }
}

/// A rich embed.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Embed {
    /// Embed title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Embed description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// URL of the title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// ISO8601 timestamp shown in the footer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<String>,
    /// Color of the embed's side bar (0xRRGGBB).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<u32>,
    /// Embed footer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footer: Option<EmbedFooter>,
    /// Embed image.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<EmbedImage>,
    /// Embed thumbnail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail: Option<EmbedImage>,
    /// Embed author.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<EmbedAuthor>,
    /// Embed provider.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<EmbedProvider>,
    /// Embed video.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video: Option<EmbedVideo>,
    /// Embed fields.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fields: Option<Vec<EmbedField>>,
    /// Embed type (always `"rich"` for regular embeds).
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}

impl Embed {
    /// Embed limits enforced by the API.
    pub const TITLE_LIMIT: usize = 256;
    /// Maximum description length.
    pub const DESCRIPTION_LIMIT: usize = 4096;
    /// Maximum number of fields.
    pub const FIELD_COUNT_LIMIT: usize = 25;
    /// Maximum field name length.
    pub const FIELD_NAME_LIMIT: usize = 256;
    /// Maximum field value length.
    pub const FIELD_VALUE_LIMIT: usize = 1024;
    /// Maximum footer length.
    pub const FOOTER_LIMIT: usize = 2048;
    /// Maximum author name length.
    pub const AUTHOR_LIMIT: usize = 256;
    /// Maximum total length of all text in an embed.
    pub const TOTAL_LIMIT: usize = 6000;

    /// Create an empty embed.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the title.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Set the description.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Set the title URL.
    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }

    /// Set the timestamp.
    pub fn timestamp(mut self, timestamp: impl Into<String>) -> Self {
        self.timestamp = Some(timestamp.into());
        self
    }

    /// Set the sidebar color.
    pub fn color(mut self, color: u32) -> Self {
        self.color = Some(color & 0x00FF_FFFF);
        self
    }

    /// Set the footer text.
    pub fn footer(mut self, text: impl Into<String>) -> Self {
        let mut footer = self.footer.take().unwrap_or_default();
        footer.text = text.into();
        self.footer = Some(footer);
        self
    }

    /// Set the footer text and icon.
    pub fn footer_with_icon(
        mut self,
        text: impl Into<String>,
        icon_url: impl Into<String>,
    ) -> Self {
        self = self.footer(text);
        if let Some(footer) = self.footer.as_mut() {
            footer.icon_url = Some(icon_url.into());
        }
        self
    }

    /// Set the image URL.
    pub fn image(mut self, url: impl Into<String>) -> Self {
        self.image = Some(EmbedImage::new(url));
        self
    }

    /// Set the thumbnail URL.
    pub fn thumbnail(mut self, url: impl Into<String>) -> Self {
        self.thumbnail = Some(EmbedImage::new(url));
        self
    }

    /// Set the author name.
    pub fn author(mut self, name: impl Into<String>) -> Self {
        self.author = Some(EmbedAuthor {
            name: name.into(),
            ..EmbedAuthor::default()
        });
        self
    }

    /// Set the author name with optional URL and icon.
    pub fn author_full(
        mut self,
        name: impl Into<String>,
        url: Option<impl Into<String>>,
        icon_url: Option<impl Into<String>>,
    ) -> Self {
        self.author = Some(EmbedAuthor {
            name: name.into(),
            url: url.map(Into::into),
            icon_url: icon_url.map(Into::into),
            proxy_icon_url: None,
        });
        self
    }

    /// Set the author icon URL, keeping the existing author name.
    pub fn author_icon(mut self, icon_url: impl Into<String>) -> Self {
        self.author
            .get_or_insert_with(EmbedAuthor::default)
            .icon_url = Some(icon_url.into());
        self
    }

    /// Append a field.
    pub fn field(
        mut self,
        name: impl Into<String>,
        value: impl Into<String>,
        inline: bool,
    ) -> Self {
        self.fields
            .get_or_insert_with(Vec::new)
            .push(EmbedField::new(name, value, inline));
        self
    }

    /// Append multiple fields.
    pub fn fields(mut self, fields: impl IntoIterator<Item = EmbedField>) -> Self {
        self.fields.get_or_insert_with(Vec::new).extend(fields);
        self
    }

    /// Total number of characters across all embed text, as counted by the API.
    pub fn text_length(&self) -> usize {
        let mut total = 0;
        if let Some(title) = &self.title {
            total += title.chars().count();
        }
        if let Some(description) = &self.description {
            total += description.chars().count();
        }
        if let Some(fields) = &self.fields {
            for field in fields {
                total += field.name.chars().count() + field.value.chars().count();
            }
        }
        if let Some(footer) = &self.footer {
            total += footer.text.chars().count();
        }
        if let Some(author) = &self.author {
            total += author.name.chars().count();
        }
        total
    }

    /// Check the embed against Lolka/Discord size limits.
    pub fn validate(&self) -> Result<(), EmbedValidationError> {
        fn check(
            field: &'static str,
            len: usize,
            limit: usize,
        ) -> Result<(), EmbedValidationError> {
            if len > limit {
                Err(EmbedValidationError {
                    field,
                    length: len,
                    limit,
                })
            } else {
                Ok(())
            }
        }

        check(
            "title",
            self.title.as_deref().map_or(0, |s| s.chars().count()),
            Self::TITLE_LIMIT,
        )?;
        check(
            "description",
            self.description.as_deref().map_or(0, |s| s.chars().count()),
            Self::DESCRIPTION_LIMIT,
        )?;
        check(
            "footer",
            self.footer.as_ref().map_or(0, |f| f.text.chars().count()),
            Self::FOOTER_LIMIT,
        )?;
        check(
            "author",
            self.author.as_ref().map_or(0, |a| a.name.chars().count()),
            Self::AUTHOR_LIMIT,
        )?;
        if let Some(fields) = &self.fields {
            check("fields", fields.len(), Self::FIELD_COUNT_LIMIT)?;
            for field in fields {
                check(
                    "field.name",
                    field.name.chars().count(),
                    Self::FIELD_NAME_LIMIT,
                )?;
                check(
                    "field.value",
                    field.value.chars().count(),
                    Self::FIELD_VALUE_LIMIT,
                )?;
            }
        }
        check("embed", self.text_length(), Self::TOTAL_LIMIT)?;
        Ok(())
    }
}

/// Returned by [`Embed::validate`] when a limit is exceeded.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("embed {field} is too long: {length} > {limit} characters")]
pub struct EmbedValidationError {
    /// Which part of the embed is too long.
    pub field: &'static str,
    /// Actual length.
    pub length: usize,
    /// Allowed limit.
    pub limit: usize,
}
