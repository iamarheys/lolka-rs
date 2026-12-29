//! Interaction models and interaction response helpers.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use sonic_rs::{JsonValueTrait, Value};

use super::{
    json_number, json_string, to_value, Channel, CommandOptionType, CommandType, Component, Member,
    Message, MessagePayload, Role, User,
};
use crate::error::Result;
use crate::id::*;
use crate::permissions::Permissions;
#[cfg(feature = "rest")]
#[async_trait::async_trait]
/// Operations used by interaction replies. Implemented by the HTTP client.
pub trait InteractionTransport: Sync {
    async fn create_interaction_response(
        &self,
        id: InteractionId,
        token: &str,
        response: &InteractionResponse,
    ) -> Result<()>;
    async fn create_followup_message(
        &self,
        id: ApplicationId,
        token: &str,
        payload: &MessagePayload,
    ) -> Result<Message>;
    async fn edit_original_interaction_response(
        &self,
        id: ApplicationId,
        token: &str,
        payload: &MessagePayload,
    ) -> Result<Message>;
    async fn delete_original_interaction_response(
        &self,
        id: ApplicationId,
        token: &str,
    ) -> Result<()>;
}

open_enum! {
    /// Type of an interaction.
    #[derive(Default)]
    pub enum InteractionType: u8 {
        /// A PING interaction.
        Ping = 1,
        /// A slash command invocation.
        #[default]
        ApplicationCommand = 2,
        /// A message component (button/select) click.
        MessageComponent = 3,
        /// An autocomplete request.
        ApplicationCommandAutocomplete = 4,
        /// A modal submit.
        ModalSubmit = 5,
    }
}

/// Data resolved by an interaction (users, members, roles, channels, messages).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ResolvedData {
    /// Resolved users.
    #[serde(default)]
    pub users: HashMap<Id<UserMarker>, User>,
    /// Resolved members (without embedded `user` objects).
    #[serde(default)]
    pub members: HashMap<Id<UserMarker>, Member>,
    /// Resolved roles.
    #[serde(default)]
    pub roles: HashMap<Id<RoleMarker>, Role>,
    /// Resolved channels.
    #[serde(default)]
    pub channels: HashMap<Id<ChannelMarker>, Channel>,
    /// Resolved messages.
    #[serde(default)]
    pub messages: HashMap<Id<MessageMarker>, Message>,
    /// Resolved attachments.
    #[serde(default)]
    pub attachments: HashMap<Id<AttachmentMarker>, Value>,
}

impl ResolvedData {
    /// A user by id, enriched with member data if present.
    pub fn user(&self, id: Id<UserMarker>) -> Option<&User> {
        self.users.get(&id)
    }

    /// A member's nickname/roles by user id.
    pub fn member(&self, id: Id<UserMarker>) -> Option<&Member> {
        self.members.get(&id)
    }
}

/// One option (or subcommand) supplied to a slash command.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct InteractionOption {
    /// Option name.
    #[serde(default)]
    pub name: String,
    /// Option type.
    #[serde(rename = "type", default)]
    pub kind: CommandOptionType,
    /// Option value (string, integer, boolean, number, or snowflake).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    /// Nested options for subcommands and subcommand groups.
    #[serde(default)]
    pub options: Vec<InteractionOption>,
    /// Whether this option is currently focused (autocomplete).
    #[serde(default)]
    pub focused: bool,
    /// Resolved id for channel options.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<Id<ChannelMarker>>,
    /// Resolved id for user options.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<Id<UserMarker>>,
    /// Resolved id for role options.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role_id: Option<Id<RoleMarker>>,
    /// Resolved id for attachment options.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachment_id: Option<Id<AttachmentMarker>>,
    /// Resolved member for user options.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub member: Option<Member>,
    /// Resolved user for user options.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<User>,
}

impl InteractionOption {
    /// The value as a string.
    pub fn as_str(&self) -> Option<&str> {
        self.value.as_ref().and_then(|value| value.as_str())
    }

    /// The value as an integer.
    pub fn as_i64(&self) -> Option<i64> {
        self.value.as_ref().and_then(|value| value.as_i64())
    }

    /// The value as a boolean.
    pub fn as_bool(&self) -> Option<bool> {
        self.value.as_ref().and_then(|value| value.as_bool())
    }

    /// The value as a floating point number.
    pub fn as_f64(&self) -> Option<f64> {
        self.value.as_ref().and_then(|value| value.as_f64())
    }
}

/// Data of an interaction (command options, component ids, modal values, ...).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct InteractionData {
    /// Id of the invoked command (for application commands).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Id<CommandMarker>>,
    /// Name of the invoked command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Type of the invoked command.
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<CommandType>,
    /// Resolved entities referenced by options.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved: Option<ResolvedData>,
    /// Command options.
    #[serde(default)]
    pub options: Vec<InteractionOption>,
    /// `custom_id` of the clicked component or submitted modal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_id: Option<String>,
    /// Type of the clicked component.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub component_type: Option<super::ComponentKind>,
    /// Values selected in a select menu.
    #[serde(default)]
    pub values: Vec<String>,
    /// Target id of a context menu command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_id: Option<GenericId>,
    /// Components of a submitted modal (with filled-in values).
    #[serde(default)]
    pub components: Vec<Component>,
    /// Modal fields (newer V2 format).
    #[serde(default)]
    pub fields: Vec<Value>,
    /// Guild id for context menu commands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<Id<GuildMarker>>,
    /// Target type for context menu commands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_type: Option<u8>,
}

impl InteractionData {
    /// Find a text input value in a submitted modal by `custom_id`.
    pub fn modal_value(&self, custom_id: &str) -> Option<&str> {
        fn find<'a>(components: &'a [Component], custom_id: &str) -> Option<&'a str> {
            for component in components {
                if component.custom_id.as_deref() == Some(custom_id) {
                    if let Some(value) = &component.value {
                        return Some(value.as_str());
                    }
                }
                if let Some(children) = &component.components {
                    if let Some(found) = find(children, custom_id) {
                        return Some(found);
                    }
                }
            }
            None
        }
        find(&self.components, custom_id)
    }
}

/// An incoming interaction.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Interaction {
    /// Interaction id.
    pub id: Id<InteractionMarker>,
    /// Application id of the bot.
    #[serde(default)]
    pub application_id: Id<ApplicationMarker>,
    /// Interaction type.
    #[serde(rename = "type", default)]
    pub kind: InteractionType,
    /// Interaction data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<InteractionData>,
    /// Guild id (for guild interactions).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<Id<GuildMarker>>,
    /// Channel the interaction was sent in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<Channel>,
    /// Channel id (if sent separately).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<Id<ChannelMarker>>,
    /// Guild member who invoked the interaction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub member: Option<Member>,
    /// User who invoked the interaction (in DMs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<User>,
    /// Interaction token.
    #[serde(default)]
    pub token: String,
    /// API version.
    #[serde(default)]
    pub version: u32,
    /// Message the component is attached to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<Message>,
    /// Permissions of the bot in the guild.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_permissions: Option<Permissions>,
    /// User locale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    /// Guild locale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guild_locale: Option<String>,
    /// Context in which the interaction was invoked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<u8>,
    /// Maximum attachment size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachment_size_limit: Option<u64>,
    /// Authorizing integration owners.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authorizing_integration_owners: Option<Value>,
    /// Entitlements.
    #[serde(default)]
    pub entitlements: Vec<Value>,
}

fn find_option<'a>(options: &'a [InteractionOption], name: &str) -> Option<&'a InteractionOption> {
    for option in options {
        if option.name == name {
            return Some(option);
        }
        if let Some(found) = find_option(&option.options, name) {
            return Some(found);
        }
    }
    None
}

impl Interaction {
    /// The invoking user (from `user` or `member.user`).
    pub fn user(&self) -> Option<&User> {
        self.user
            .as_ref()
            .or_else(|| self.member.as_ref().and_then(|member| member.user.as_ref()))
    }

    /// Id of the invoking user.
    pub fn user_id(&self) -> Option<Id<UserMarker>> {
        self.user().map(|user| user.id)
    }

    /// Channel id of the interaction (from `channel_id` or `channel.id`).
    pub fn channel_id(&self) -> Option<Id<ChannelMarker>> {
        self.channel_id
            .or_else(|| self.channel.as_ref().map(|channel| channel.id))
    }

    /// Name of the invoked slash command.
    pub fn command_name(&self) -> Option<&str> {
        self.data.as_ref().and_then(|data| data.name.as_deref())
    }

    /// `custom_id` of a component or modal interaction.
    pub fn custom_id(&self) -> Option<&str> {
        self.data
            .as_ref()
            .and_then(|data| data.custom_id.as_deref())
    }

    /// Values selected in a select menu.
    pub fn values(&self) -> &[String] {
        self.data
            .as_ref()
            .map(|data| data.values.as_slice())
            .unwrap_or(&[])
    }

    /// The first (or top-level) option with the given name.
    pub fn option(&self, name: &str) -> Option<&InteractionOption> {
        self.data
            .as_ref()
            .and_then(|data| find_option(&data.options, name))
    }

    /// String value of the option with the given name.
    pub fn string_option(&self, name: &str) -> Option<&str> {
        self.option(name).and_then(InteractionOption::as_str)
    }

    /// Integer value of the option with the given name.
    pub fn integer_option(&self, name: &str) -> Option<i64> {
        self.option(name).and_then(InteractionOption::as_i64)
    }

    /// Boolean value of the option with the given name.
    pub fn bool_option(&self, name: &str) -> Option<bool> {
        self.option(name).and_then(InteractionOption::as_bool)
    }

    /// The invoked subcommand (first option of type `SubCommand` or `SubCommandGroup`).
    pub fn subcommand(&self) -> Option<&InteractionOption> {
        self.data.as_ref().and_then(|data| {
            data.options
                .iter()
                .find(|option| option.kind == CommandOptionType::SubCommand)
        })
    }

    /// Resolved entities of this interaction, if any.
    pub fn resolved(&self) -> Option<&ResolvedData> {
        self.data.as_ref().and_then(|data| data.resolved.as_ref())
    }

    /// Respond to the interaction via the callback endpoint.
    ///
    /// The initial response has to be sent within 3 seconds after receiving the
    /// interaction.
    #[cfg(feature = "rest")]
    pub async fn respond(
        &self,
        rest: &impl InteractionTransport,
        response: &InteractionResponse,
    ) -> Result<()> {
        rest.create_interaction_response(self.id, &self.token, response)
            .await
    }

    /// Reply with a message (interaction callback type 4).
    #[cfg(feature = "rest")]
    pub async fn reply(
        &self,
        rest: &impl InteractionTransport,
        payload: &MessagePayload,
    ) -> Result<()> {
        let response = InteractionResponse::message(payload)?;
        self.respond(rest, &response).await
    }

    /// Acknowledge the interaction and show a "thinking..." state (type 5).
    #[cfg(feature = "rest")]
    pub async fn defer(&self, rest: &impl InteractionTransport, ephemeral: bool) -> Result<()> {
        self.respond(rest, &InteractionResponse::defer(ephemeral))
            .await
    }

    /// Acknowledge a component interaction and keep the current message (type 6).
    #[cfg(feature = "rest")]
    pub async fn defer_update(&self, rest: &impl InteractionTransport) -> Result<()> {
        self.respond(rest, &InteractionResponse::defer_update())
            .await
    }

    /// Update the message a component is attached to (type 7).
    #[cfg(feature = "rest")]
    pub async fn update_message(
        &self,
        rest: &impl InteractionTransport,
        payload: &MessagePayload,
    ) -> Result<()> {
        let response = InteractionResponse::update_message(payload)?;
        self.respond(rest, &response).await
    }

    /// Send a followup message to the interaction.
    #[cfg(feature = "rest")]
    pub async fn followup(
        &self,
        rest: &impl InteractionTransport,
        payload: &MessagePayload,
    ) -> Result<Message> {
        rest.create_followup_message(self.application_id, &self.token, payload)
            .await
    }

    /// Edit the initial interaction response (`@original`).
    #[cfg(feature = "rest")]
    pub async fn edit_original(
        &self,
        rest: &impl InteractionTransport,
        payload: &MessagePayload,
    ) -> Result<Message> {
        rest.edit_original_interaction_response(self.application_id, &self.token, payload)
            .await
    }

    /// Delete the initial interaction response (`@original`).
    #[cfg(feature = "rest")]
    pub async fn delete_original(&self, rest: &impl InteractionTransport) -> Result<()> {
        rest.delete_original_interaction_response(self.application_id, &self.token)
            .await
    }
}

open_enum! {
    /// Type of an interaction callback response.
    pub enum InteractionResponseType: u8 {
        /// Acknowledge a PING.
        Pong = 1,
        /// Respond with a message immediately.
        ChannelMessage = 4,
        /// Acknowledge and send a message later (via `@original`).
        DeferredChannelMessage = 5,
        /// Acknowledge a component interaction and update the message later.
        DeferredUpdateMessage = 6,
        /// Update the message immediately.
        UpdateMessage = 7,
        /// Respond to an autocomplete request.
        Autocomplete = 8,
        /// Respond with a modal dialog.
        Modal = 9,
    }
}

/// A choice returned from an autocomplete interaction.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AutocompleteChoice {
    /// Displayed name.
    pub name: String,
    /// Value sent to the bot when chosen.
    pub value: Value,
}

impl AutocompleteChoice {
    /// A string choice.
    pub fn string(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: json_string(value),
        }
    }

    /// An integer choice.
    pub fn integer(name: impl Into<String>, value: i64) -> Self {
        Self {
            name: name.into(),
            value: Value::from(value),
        }
    }

    /// A floating point choice.
    pub fn number(name: impl Into<String>, value: f64) -> Self {
        Self {
            name: name.into(),
            value: json_number(value),
        }
    }
}

/// A response to an interaction callback.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InteractionResponse {
    /// Response type.
    #[serde(rename = "type")]
    pub kind: InteractionResponseType,
    /// Response data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

impl InteractionResponse {
    /// Respond with a PONG (for PING interactions).
    pub fn pong() -> Self {
        Self {
            kind: InteractionResponseType::Pong,
            data: None,
        }
    }

    /// Respond with a message immediately.
    pub fn message(payload: &MessagePayload) -> Result<Self> {
        Ok(Self {
            kind: InteractionResponseType::ChannelMessage,
            data: Some(to_value(payload)?),
        })
    }

    /// Respond with an already converted message data object.
    pub fn message_value(data: Value) -> Self {
        Self {
            kind: InteractionResponseType::ChannelMessage,
            data: Some(data),
        }
    }

    /// Respond with an ephemeral message immediately (only the invoking user sees it).
    pub fn ephemeral_message(payload: &MessagePayload) -> Result<Self> {
        let mut payload = payload.clone();
        payload.flags = Some(payload.flags.unwrap_or(0) | super::flags::EPHEMERAL);
        Self::message(&payload)
    }

    /// Acknowledge the interaction; send the real answer later via `@original`.
    pub fn defer(ephemeral: bool) -> Self {
        let data = if ephemeral {
            to_value(&MessagePayload::new().ephemeral(true)).ok()
        } else {
            None
        };
        Self {
            kind: InteractionResponseType::DeferredChannelMessage,
            data,
        }
    }

    /// Acknowledge a component interaction without changing the message yet.
    pub fn defer_update() -> Self {
        Self {
            kind: InteractionResponseType::DeferredUpdateMessage,
            data: None,
        }
    }

    /// Update the message a component is attached to.
    pub fn update_message(payload: &MessagePayload) -> Result<Self> {
        Ok(Self {
            kind: InteractionResponseType::UpdateMessage,
            data: Some(to_value(payload)?),
        })
    }

    /// Respond to an autocomplete request with choices.
    pub fn autocomplete(choices: Vec<AutocompleteChoice>) -> Result<Self> {
        #[derive(Serialize)]
        struct Data {
            choices: Vec<AutocompleteChoice>,
        }
        Ok(Self {
            kind: InteractionResponseType::Autocomplete,
            data: Some(to_value(&Data { choices })?),
        })
    }

    /// Respond with a modal dialog. `components` must contain top-level action rows.
    pub fn modal(
        custom_id: impl Into<String>,
        title: impl Into<String>,
        components: Vec<Component>,
    ) -> Result<Self> {
        #[derive(Serialize)]
        struct Data {
            custom_id: String,
            title: String,
            components: Vec<Component>,
        }
        Ok(Self {
            kind: InteractionResponseType::Modal,
            data: Some(to_value(&Data {
                custom_id: custom_id.into(),
                title: title.into(),
                components,
            })?),
        })
    }
}
