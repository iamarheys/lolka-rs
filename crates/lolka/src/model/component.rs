//! Message components (buttons, select menus, modals) and their builders.
//!
//! [`Component`] is a single flexible struct that covers classic components
//! (`type` 1–8) as well as the newer V2 components (10–17). Optional fields
//! are omitted from JSON when they are `None`.

use serde::{Deserialize, Serialize};
use sonic_rs::Value;

use super::Emoji;

open_enum! {
    /// Component type numbers.
    pub enum ComponentKind: u8 {
        /// Container for other components (classic action row).
        ActionRow = 1,
        /// A clickable button.
        Button = 2,
        /// A string select menu.
        StringSelect = 3,
        /// A text input (modal only).
        TextInput = 4,
        /// A user select menu.
        UserSelect = 5,
        /// A role select menu.
        RoleSelect = 6,
        /// A mentionable select menu.
        MentionableSelect = 7,
        /// A channel select menu.
        ChannelSelect = 8,
        /// V2 text display block.
        TextDisplay = 10,
        /// V2 thumbnail block.
        Thumbnail = 11,
        /// V2 section block.
        Section = 12,
        /// V2 separator block.
        Separator = 13,
        /// V2 file block.
        File = 14,
        /// V2 media gallery block.
        MediaGallery = 15,
        /// V2 container block.
        Container = 17,
    }
}

open_enum! {
    /// Visual style of a button.
    pub enum ButtonStyle: u8 {
        /// Blurple primary button.
        Primary = 1,
        /// Gray secondary button.
        Secondary = 2,
        /// Green success button.
        Success = 3,
        /// Red danger button.
        Danger = 4,
        /// Link button (opens `url`).
        Link = 5,
        /// Premium button.
        Premium = 6,
    }
}

open_enum! {
    /// Visual style of a text input.
    pub enum TextInputStyle: u8 {
        /// Single-line input.
        Short = 1,
        /// Multi-line input.
        Paragraph = 2,
    }
}

/// An option of a select menu.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SelectOption {
    /// User-visible label.
    #[serde(default)]
    pub label: String,
    /// Value sent back in the interaction.
    #[serde(default)]
    pub value: String,
    /// Additional description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Emoji shown next to the label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emoji: Option<Emoji>,
    /// Whether this option is selected by default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<bool>,
}

impl SelectOption {
    /// Create a new select option.
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            ..Self::default()
        }
    }

    /// Set the option description.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Set the option emoji.
    pub fn emoji(mut self, emoji: Emoji) -> Self {
        self.emoji = Some(emoji);
        self
    }

    /// Mark the option as selected by default.
    pub fn default_selected(mut self, selected: bool) -> Self {
        self.default = Some(selected);
        self
    }
}

/// A message component.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Component {
    /// Component type.
    #[serde(rename = "type")]
    pub kind: ComponentKind,
    /// Optional V2 component id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// Button or text input style.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<ButtonStyle>,
    /// Button label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Button or option emoji.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emoji: Option<Emoji>,
    /// Developer-defined identifier of interactive components.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_id: Option<String>,
    /// URL of a link button.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Whether the component is disabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disabled: Option<bool>,
    /// Placeholder of a select or text input.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
    /// Minimum number of selected values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_values: Option<u8>,
    /// Maximum number of selected values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_values: Option<u8>,
    /// Options of a select menu.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<SelectOption>>,
    /// Value of a text input.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// Minimum input length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_length: Option<u16>,
    /// Maximum input length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_length: Option<u16>,
    /// Whether a text input is required.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    /// Child components (action row, section, container, ...).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub components: Option<Vec<Component>>,
    /// Selected values sent back by a select menu interaction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub values: Option<Vec<String>>,
    /// Allowed channel types of a channel select.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_types: Option<Vec<u8>>,
    /// Default values of a select menu.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_values: Option<Vec<Value>>,
    /// Text content of a V2 text display.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// Accessory component of a V2 section.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accessory: Option<Box<Component>>,
    /// Whether a V2 separator is a divider.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub divider: Option<bool>,
    /// Spacing of a V2 separator.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<u8>,
    /// Media of a V2 thumbnail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<Value>,
    /// Items of a V2 media gallery.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<Vec<Value>>,
    /// File of a V2 file component.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<Value>,
    /// Whether a V2 file is a spoiler.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spoiler: Option<bool>,
}

impl Default for Component {
    fn default() -> Self {
        Self {
            kind: ComponentKind::ActionRow,
            id: None,
            style: None,
            label: None,
            emoji: None,
            custom_id: None,
            url: None,
            disabled: None,
            placeholder: None,
            min_values: None,
            max_values: None,
            options: None,
            value: None,
            min_length: None,
            max_length: None,
            required: None,
            components: None,
            values: None,
            channel_types: None,
            default_values: None,
            content: None,
            accessory: None,
            divider: None,
            spacing: None,
            media: None,
            items: None,
            file: None,
            spoiler: None,
        }
    }
}

impl Component {
    /// Create an action row from child components.
    pub fn action_row(components: Vec<Component>) -> Self {
        Self {
            kind: ComponentKind::ActionRow,
            components: Some(components),
            ..Self::default()
        }
    }

    /// Create a button with a `custom_id` (Primary style by default).
    pub fn button(
        style: ButtonStyle,
        custom_id: impl Into<String>,
        label: impl Into<String>,
    ) -> Self {
        Self {
            kind: ComponentKind::Button,
            style: Some(style),
            custom_id: Some(custom_id.into()),
            label: Some(label.into()),
            ..Self::default()
        }
    }

    /// Create a blurple primary button.
    pub fn primary(custom_id: impl Into<String>, label: impl Into<String>) -> Self {
        Self::button(ButtonStyle::Primary, custom_id, label)
    }

    /// Create a gray secondary button.
    pub fn secondary(custom_id: impl Into<String>, label: impl Into<String>) -> Self {
        Self::button(ButtonStyle::Secondary, custom_id, label)
    }

    /// Create a green success button.
    pub fn success(custom_id: impl Into<String>, label: impl Into<String>) -> Self {
        Self::button(ButtonStyle::Success, custom_id, label)
    }

    /// Create a red danger button.
    pub fn danger(custom_id: impl Into<String>, label: impl Into<String>) -> Self {
        Self::button(ButtonStyle::Danger, custom_id, label)
    }

    /// Create a link button.
    pub fn link(url: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            kind: ComponentKind::Button,
            style: Some(ButtonStyle::Link),
            url: Some(url.into()),
            label: Some(label.into()),
            ..Self::default()
        }
    }

    /// Create a string select menu.
    pub fn string_select(
        custom_id: impl Into<String>,
        placeholder: impl Into<String>,
        options: Vec<SelectOption>,
    ) -> Self {
        Self {
            kind: ComponentKind::StringSelect,
            custom_id: Some(custom_id.into()),
            placeholder: Some(placeholder.into()),
            options: Some(options),
            ..Self::default()
        }
    }

    /// Create a text input for a modal.
    pub fn text_input(
        custom_id: impl Into<String>,
        style: TextInputStyle,
        label: impl Into<String>,
    ) -> Self {
        Self {
            kind: ComponentKind::TextInput,
            custom_id: Some(custom_id.into()),
            // Text input styles reuse the same numeric space (1 = short, 2 = paragraph).
            style: Some(ButtonStyle::from_raw(style.to_raw())),
            label: Some(label.into()),
            ..Self::default()
        }
    }

    /// Create a V2 text display block.
    pub fn text_display(content: impl Into<String>) -> Self {
        Self {
            kind: ComponentKind::TextDisplay,
            content: Some(content.into()),
            ..Self::default()
        }
    }

    /// Set the emoji of a button or option.
    pub fn emoji(mut self, emoji: Emoji) -> Self {
        self.emoji = Some(emoji);
        self
    }

    /// Set the disabled flag.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = Some(disabled);
        self
    }

    /// Set the text input placeholder.
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// Set the text input value.
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// Set the minimum input length.
    pub fn min_length(mut self, min_length: u16) -> Self {
        self.min_length = Some(min_length);
        self
    }

    /// Set the maximum input length.
    pub fn max_length(mut self, max_length: u16) -> Self {
        self.max_length = Some(max_length);
        self
    }

    /// Set the required flag.
    pub fn required(mut self, required: bool) -> Self {
        self.required = Some(required);
        self
    }

    /// Set min/max selected values of a select menu.
    pub fn value_range(mut self, min_values: u8, max_values: u8) -> Self {
        self.min_values = Some(min_values);
        self.max_values = Some(max_values);
        self
    }
}
