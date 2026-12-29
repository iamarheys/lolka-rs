//! Application (slash) command models, builders and a command registry.

use serde::{Deserialize, Serialize};
use sonic_rs::Value;

use super::{json_number, json_string, ChannelKind};
use crate::id::*;
use crate::permissions::Permissions;

open_enum! {
    /// Type of an application command.
    #[derive(Default)]
    pub enum CommandType: u8 {
        /// A chat input (slash) command.
        #[default]
        ChatInput = 1,
        /// A user context menu command.
        User = 2,
        /// A message context menu command.
        Message = 3,
        /// A primary entry point command.
        PrimaryEntryPoint = 4,
    }
}

/// Alias matching the Lolka documentation name.
pub type ApplicationCommandType = CommandType;

open_enum! {
    /// Type of a command option.
    #[derive(Default)]
    pub enum CommandOptionType: u8 {
        /// A subcommand.
        SubCommand = 1,
        /// A group of subcommands.
        SubCommandGroup = 2,
        /// A string option.
        #[default]
        String = 3,
        /// An integer option.
        Integer = 4,
        /// A boolean option.
        Boolean = 5,
        /// A user option.
        User = 6,
        /// A channel option.
        Channel = 7,
        /// A role option.
        Role = 8,
        /// A mentionable (user or role) option.
        Mentionable = 9,
        /// A floating point number option.
        Number = 10,
        /// An attachment option.
        Attachment = 11,
    }
}

/// A static choice of an option.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CommandChoice {
    /// Displayed name.
    pub name: String,
    /// Value sent to the bot.
    pub value: Value,
    /// Localized names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_localizations: Option<Value>,
}

impl CommandChoice {
    /// A string choice.
    pub fn string(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: json_string(value),
            name_localizations: None,
        }
    }

    /// An integer choice.
    pub fn integer(name: impl Into<String>, value: i64) -> Self {
        Self {
            name: name.into(),
            value: Value::from(value),
            name_localizations: None,
        }
    }

    /// A floating point choice.
    pub fn number(name: impl Into<String>, value: f64) -> Self {
        Self {
            name: name.into(),
            value: json_number(value),
            name_localizations: None,
        }
    }
}

/// An option (or subcommand) of an application command.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CommandOption {
    /// Option type.
    #[serde(rename = "type", default)]
    pub kind: CommandOptionType,
    /// Option name (1–32 characters).
    #[serde(default)]
    pub name: String,
    /// Option description (1–100 characters).
    #[serde(default)]
    pub description: String,
    /// Whether the option is required.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    /// Nested options of subcommands and subcommand groups.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<CommandOption>,
    /// Static choices (mutually exclusive with `autocomplete`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<CommandChoice>,
    /// Whether the option supports autocomplete.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub autocomplete: Option<bool>,
    /// Allowed channel types (for channel options).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_types: Option<Vec<ChannelKind>>,
    /// Minimum value (number or integer options).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_value: Option<Value>,
    /// Maximum value (number or integer options).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_value: Option<Value>,
    /// Minimum input length (string options).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_length: Option<u64>,
    /// Maximum input length (string options).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_length: Option<u64>,
    /// Localized option names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_localizations: Option<Value>,
    /// Localized option descriptions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description_localizations: Option<Value>,
}

impl CommandOption {
    /// Create an option of any type.
    pub fn new(
        kind: CommandOptionType,
        name: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            name: name.into(),
            description: description.into(),
            ..Self::default()
        }
    }

    /// Create a string option.
    pub fn string(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self::new(CommandOptionType::String, name, description)
    }

    /// Create an integer option.
    pub fn integer(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self::new(CommandOptionType::Integer, name, description)
    }

    /// Create a boolean option.
    pub fn boolean(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self::new(CommandOptionType::Boolean, name, description)
    }

    /// Create a user option.
    pub fn user(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self::new(CommandOptionType::User, name, description)
    }

    /// Create a channel option.
    pub fn channel(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self::new(CommandOptionType::Channel, name, description)
    }

    /// Create a role option.
    pub fn role(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self::new(CommandOptionType::Role, name, description)
    }

    /// Create a mentionable option.
    pub fn mentionable(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self::new(CommandOptionType::Mentionable, name, description)
    }

    /// Create a floating point number option.
    pub fn number(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self::new(CommandOptionType::Number, name, description)
    }

    /// Create a subcommand with its own options.
    pub fn subcommand(
        name: impl Into<String>,
        description: impl Into<String>,
        options: Vec<CommandOption>,
    ) -> Self {
        Self {
            kind: CommandOptionType::SubCommand,
            name: name.into(),
            description: description.into(),
            options,
            ..Self::default()
        }
    }

    /// Mark the option as required (or optional).
    pub fn required(mut self, required: bool) -> Self {
        self.required = Some(required);
        self
    }

    /// Add a nested option.
    pub fn option(mut self, option: CommandOption) -> Self {
        self.options.push(option);
        self
    }

    /// Set the choices of the option.
    pub fn choices(mut self, choices: Vec<CommandChoice>) -> Self {
        self.choices = choices;
        self
    }

    /// Enable or disable autocomplete.
    pub fn autocomplete(mut self, autocomplete: bool) -> Self {
        self.autocomplete = Some(autocomplete);
        self
    }

    /// Set the allowed channel types.
    pub fn channel_types(mut self, channel_types: Vec<ChannelKind>) -> Self {
        self.channel_types = Some(channel_types);
        self
    }

    /// Set the minimum integer value.
    pub fn min_int(mut self, value: i64) -> Self {
        self.min_value = Some(Value::from(value));
        self
    }

    /// Set the maximum integer value.
    pub fn max_int(mut self, value: i64) -> Self {
        self.max_value = Some(Value::from(value));
        self
    }

    /// Set the minimum string length.
    pub fn min_length(mut self, length: u64) -> Self {
        self.min_length = Some(length);
        self
    }

    /// Set the maximum string length.
    pub fn max_length(mut self, length: u64) -> Self {
        self.max_length = Some(length);
        self
    }
}

/// An application (slash) command definition.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Command {
    /// Command id (set by the API).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Id<CommandMarker>>,
    /// Application id (set by the API).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application_id: Option<Id<ApplicationMarker>>,
    /// Guild id for guild-specific commands (Lolka may call it `server_id`).
    #[serde(default, alias = "server_id", skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<Id<GuildMarker>>,
    /// Command name (1–32 characters).
    pub name: String,
    /// Command description (1–100 characters for chat input commands).
    #[serde(default)]
    pub description: String,
    /// Command type.
    #[serde(rename = "type", default)]
    pub kind: CommandType,
    /// Command options (up to 25).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<CommandOption>,
    /// Permissions required to use the command by default (`None` = everyone).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_member_permissions: Option<Permissions>,
    /// Localized names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_localizations: Option<Value>,
    /// Localized descriptions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description_localizations: Option<Value>,
    /// Installation contexts (global commands only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub integration_types: Option<Vec<u8>>,
    /// Interaction contexts (global commands only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contexts: Option<Vec<u8>>,
    /// Version of the command (set by the API).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<Value>,
    /// Creation timestamp (set by the API).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    /// Update timestamp (set by the API).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    /// Whether the command is age-restricted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nsfw: Option<bool>,
}

impl Default for Command {
    fn default() -> Self {
        Self {
            id: None,
            application_id: None,
            guild_id: None,
            name: String::new(),
            description: String::new(),
            kind: CommandType::ChatInput,
            options: Vec::new(),
            default_member_permissions: None,
            name_localizations: None,
            description_localizations: None,
            integration_types: None,
            contexts: None,
            version: None,
            created_at: None,
            updated_at: None,
            nsfw: None,
        }
    }
}

impl Command {
    /// Maximum command name length.
    pub const NAME_LIMIT: usize = 32;
    /// Maximum command description length.
    pub const DESCRIPTION_LIMIT: usize = 100;
    /// Maximum number of options.
    pub const OPTIONS_LIMIT: usize = 25;

    /// Create a chat input (slash) command.
    pub fn chat_input(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            kind: CommandType::ChatInput,
            ..Self::default()
        }
    }

    /// Create a user context menu command.
    pub fn user_command(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: CommandType::User,
            ..Self::default()
        }
    }

    /// Create a message context menu command.
    pub fn message_command(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind: CommandType::Message,
            ..Self::default()
        }
    }

    /// Add an option.
    pub fn option(mut self, option: CommandOption) -> Self {
        self.options.push(option);
        self
    }

    /// Replace all options.
    pub fn options(mut self, options: Vec<CommandOption>) -> Self {
        self.options = options;
        self
    }

    /// Restrict the command to members with the given permissions.
    pub fn default_member_permissions(mut self, permissions: Permissions) -> Self {
        self.default_member_permissions = Some(permissions);
        self
    }

    /// Mark the command as age-restricted.
    pub fn nsfw(mut self, nsfw: bool) -> Self {
        self.nsfw = Some(nsfw);
        self
    }

    /// Validate the command against the documented limits.
    pub fn validate(&self) -> Result<(), CommandValidationError> {
        fn check_name(field: &'static str, name: &str) -> Result<(), CommandValidationError> {
            let len = name.chars().count();
            if len == 0 || len > Command::NAME_LIMIT {
                return Err(CommandValidationError::InvalidLength {
                    field,
                    value: name.to_string(),
                    length: len,
                    min: 1,
                    max: Command::NAME_LIMIT,
                });
            }
            if !name
                .chars()
                .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
            {
                return Err(CommandValidationError::InvalidName {
                    field,
                    value: name.to_string(),
                });
            }
            if name.chars().any(|c| c.is_uppercase()) {
                return Err(CommandValidationError::UppercaseName {
                    field,
                    value: name.to_string(),
                });
            }
            Ok(())
        }

        fn check_description(
            field: &'static str,
            description: &str,
        ) -> Result<(), CommandValidationError> {
            let len = description.chars().count();
            if len == 0 || len > Command::DESCRIPTION_LIMIT {
                return Err(CommandValidationError::InvalidLength {
                    field,
                    value: description.to_string(),
                    length: len,
                    min: 1,
                    max: Command::DESCRIPTION_LIMIT,
                });
            }
            Ok(())
        }

        fn check_options(options: &[CommandOption]) -> Result<(), CommandValidationError> {
            if options.len() > Command::OPTIONS_LIMIT {
                return Err(CommandValidationError::TooManyOptions {
                    count: options.len(),
                    limit: Command::OPTIONS_LIMIT,
                });
            }
            let mut optional_seen = false;
            for option in options {
                check_name("option.name", &option.name)?;
                check_description("option.description", &option.description)?;
                let required = option.required.unwrap_or(false);
                if option.kind == CommandOptionType::SubCommand
                    || option.kind == CommandOptionType::SubCommandGroup
                {
                    if required {
                        return Err(CommandValidationError::SubcommandRequired(
                            option.name.clone(),
                        ));
                    }
                    check_options(&option.options)?;
                } else {
                    if required && optional_seen {
                        return Err(CommandValidationError::RequiredAfterOptional(
                            option.name.clone(),
                        ));
                    }
                    if !required {
                        optional_seen = true;
                    }
                }
                if required && option.kind != CommandOptionType::SubCommand {
                    // fine: required non-subcommand option
                }
            }
            Ok(())
        }

        check_name("name", &self.name)?;
        if self.kind == CommandType::ChatInput {
            check_description("description", &self.description)?;
        }
        check_options(&self.options)?;
        Ok(())
    }

    /// A comparable projection of the command definition.
    ///
    /// Read-only fields (`id`, timestamps, version, ...) are ignored so that a
    /// local command can be compared with one returned by the API.
    pub fn definition(&self) -> CommandDefinition {
        CommandDefinition {
            name: self.name.clone(),
            description: self.description.clone(),
            kind: self.kind,
            options: self.options.iter().map(CommandOption::definition).collect(),
            default_member_permissions: self.default_member_permissions,
            name_localizations: self.name_localizations.clone(),
            description_localizations: self.description_localizations.clone(),
            nsfw: self.nsfw.filter(|value| *value),
        }
    }
}

impl CommandOption {
    fn definition(&self) -> CommandOptionDefinition {
        CommandOptionDefinition {
            kind: self.kind,
            name: self.name.clone(),
            description: self.description.clone(),
            required: self.required.filter(|value| *value),
            options: self.options.iter().map(CommandOption::definition).collect(),
            choices: self.choices.clone(),
            autocomplete: self.autocomplete.filter(|value| *value),
            channel_types: self.channel_types.clone(),
            min_value: self.min_value.clone(),
            max_value: self.max_value.clone(),
            min_length: self.min_length,
            max_length: self.max_length,
            name_localizations: self.name_localizations.clone(),
            description_localizations: self.description_localizations.clone(),
        }
    }
}

/// Canonical comparable form of a [`Command`].
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct CommandDefinition {
    /// Command name.
    pub name: String,
    /// Command description.
    pub description: String,
    /// Command type.
    #[serde(rename = "type")]
    pub kind: CommandType,
    /// Options.
    pub options: Vec<CommandOptionDefinition>,
    /// Default member permissions.
    pub default_member_permissions: Option<Permissions>,
    /// Localized names.
    pub name_localizations: Option<Value>,
    /// Localized descriptions.
    pub description_localizations: Option<Value>,
    /// Age restriction.
    pub nsfw: Option<bool>,
}

/// Canonical comparable form of a [`CommandOption`].
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct CommandOptionDefinition {
    /// Option type.
    #[serde(rename = "type")]
    pub kind: CommandOptionType,
    /// Option name.
    pub name: String,
    /// Option description.
    pub description: String,
    /// Required flag (`None` when false).
    pub required: Option<bool>,
    /// Nested options.
    pub options: Vec<CommandOptionDefinition>,
    /// Static choices.
    pub choices: Vec<CommandChoice>,
    /// Autocomplete flag (`None` when false).
    pub autocomplete: Option<bool>,
    /// Channel types.
    pub channel_types: Option<Vec<ChannelKind>>,
    /// Minimum value.
    pub min_value: Option<Value>,
    /// Maximum value.
    pub max_value: Option<Value>,
    /// Minimum string length.
    pub min_length: Option<u64>,
    /// Maximum string length.
    pub max_length: Option<u64>,
    /// Localized names.
    pub name_localizations: Option<Value>,
    /// Localized descriptions.
    pub description_localizations: Option<Value>,
}

/// Errors returned by [`Command::validate`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CommandValidationError {
    /// A name or description has an invalid length.
    #[error(
        "{field} {:?} has invalid length {length} (expected {min}..={max})",
        value
    )]
    InvalidLength {
        /// Which field failed.
        field: &'static str,
        /// The offending value.
        value: String,
        /// Actual length.
        length: usize,
        /// Minimum allowed length.
        min: usize,
        /// Maximum allowed length.
        max: usize,
    },
    /// A name contains characters outside `[a-z0-9_-]` (and unicode letters/digits).
    #[error(
        "{field} {:?} contains invalid characters (allowed: letters, digits, '-' and '_')",
        value
    )]
    InvalidName {
        /// Which field failed.
        field: &'static str,
        /// The offending value.
        value: String,
    },
    /// A name contains uppercase characters.
    #[error("{field} {:?} must be lowercase", value)]
    UppercaseName {
        /// Which field failed.
        field: &'static str,
        /// The offending value.
        value: String,
    },
    /// Too many options.
    #[error("too many options: {count} > {limit}")]
    TooManyOptions {
        /// Actual count.
        count: usize,
        /// Allowed limit.
        limit: usize,
    },
    /// A subcommand was marked as required.
    #[error("subcommand {0:?} cannot be required")]
    SubcommandRequired(String),
    /// A required option appears after an optional one.
    #[error("required option {0:?} must be declared before optional options")]
    RequiredAfterOptional(String),
}

/// Result of comparing local commands with the ones registered on Lolka.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommandSyncReport {
    /// Names of commands that were created.
    pub created: Vec<String>,
    /// Names of commands whose definition changed.
    pub updated: Vec<String>,
    /// Names of commands that were removed.
    pub removed: Vec<String>,
    /// Number of commands that did not change.
    pub unchanged: usize,
    /// Whether a bulk overwrite request was sent to the API.
    pub applied: bool,
}

impl CommandSyncReport {
    /// Whether the remote command list already matched the local one.
    pub fn is_up_to_date(&self) -> bool {
        !self.applied
            && self.created.is_empty()
            && self.updated.is_empty()
            && self.removed.is_empty()
    }
}

/// An ordered collection of command definitions.
#[derive(Debug, Clone, Default)]
pub struct CommandRegistry {
    commands: Vec<Command>,
}

impl CommandRegistry {
    /// Create an empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a command (builder style).
    pub fn with(mut self, command: Command) -> Self {
        self.commands.push(command);
        self
    }

    /// Register a command.
    pub fn register(&mut self, command: Command) -> &mut Self {
        self.commands.push(command);
        self
    }

    /// All registered commands.
    pub fn commands(&self) -> &[Command] {
        &self.commands
    }

    /// Find a command by name.
    pub fn get(&self, name: &str) -> Option<&Command> {
        self.commands.iter().find(|command| command.name == name)
    }

    /// Consume the registry and return its commands.
    pub fn into_commands(self) -> Vec<Command> {
        self.commands
    }
}
