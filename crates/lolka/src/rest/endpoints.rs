//! Typed wrappers for the Lolka Bot API v10 endpoints.
//!
//! Every method is a thin, allocation-conscious shim over [`Rest::send_raw`].
//! Payload objects that are not modelled with a dedicated struct accept any
//! `serde::Serialize` value, so the client stays flexible when the platform
//! adds new fields.

use reqwest::Method;
use serde::Serialize;

use super::{encode_path_segment, to_body, Rest};
use crate::error::{Error, Result};
use crate::id::*;
use crate::model::*;

fn query_push(query: &mut Vec<(&'static str, String)>, key: &'static str, value: Option<String>) {
    if let Some(value) = value {
        query.push((key, value));
    }
}

impl Rest {
    // ------------------------------------------------------------------
    // Current user, application and gateway
    // ------------------------------------------------------------------

    /// `GET /users/@me` — the bot user.
    pub async fn current_user(&self) -> Result<User> {
        self.request_json(Method::GET, "/users/@me", &[], None, true)
            .await
    }

    /// `GET /users/{user_id}` — any user by id.
    pub async fn user(&self, user_id: Id<UserMarker>) -> Result<User> {
        let path = format!("/users/{user_id}");
        self.request_json(Method::GET, &path, &[], None, true).await
    }

    /// `GET /oauth2/applications/@me` — the application owning this token.
    pub async fn current_application(&self) -> Result<Application> {
        self.request_json(Method::GET, "/oauth2/applications/@me", &[], None, true)
            .await
    }

    /// `GET /gateway/bot` — Gateway URL, recommended shard count and session limits.
    pub async fn gateway_bot(&self) -> Result<GatewayBot> {
        self.request_json(Method::GET, "/gateway/bot", &[], None, true)
            .await
    }

    /// `GET /gateway` — the plain Gateway URL.
    pub async fn gateway_url(&self) -> Result<String> {
        #[derive(serde::Deserialize)]
        struct Gateway {
            #[serde(default)]
            url: String,
        }
        let gateway: Gateway = self
            .request_json(Method::GET, "/gateway", &[], None, true)
            .await?;
        Ok(gateway.url)
    }

    /// `GET /users/@me/guilds?limit=200&with_counts=true` — all guilds of the bot.
    pub async fn current_user_guilds(&self) -> Result<Vec<PartialGuild>> {
        self.current_user_guilds_with(200, None, true).await
    }

    /// `GET /users/@me/guilds` with explicit pagination and counts.
    pub async fn current_user_guilds_with(
        &self,
        limit: u32,
        after: Option<Id<GuildMarker>>,
        with_counts: bool,
    ) -> Result<Vec<PartialGuild>> {
        let mut query: Vec<(&str, String)> = Vec::new();
        query.push(("limit", limit.to_string()));
        query.push(("with_counts", with_counts.to_string()));
        if let Some(after) = after {
            query.push(("after", after.to_string()));
        }
        self.request_json(Method::GET, "/users/@me/guilds", &query, None, true)
            .await
    }

    // ------------------------------------------------------------------
    // Guilds, channels, members and roles
    // ------------------------------------------------------------------

    /// `GET /guilds/{guild_id}` — a full guild object.
    pub async fn guild(&self, guild_id: Id<GuildMarker>) -> Result<Guild> {
        self.guild_with_counts(guild_id, false).await
    }

    /// `GET /guilds/{guild_id}?with_counts=...`.
    pub async fn guild_with_counts(
        &self,
        guild_id: Id<GuildMarker>,
        with_counts: bool,
    ) -> Result<Guild> {
        let path = format!("/guilds/{guild_id}");
        let query: Vec<(&str, String)> = if with_counts {
            vec![("with_counts", "true".to_string())]
        } else {
            Vec::new()
        };
        self.request_json(Method::GET, &path, &query, None, true)
            .await
    }

    /// `GET /guilds/{guild_id}/channels` — all channels of a guild.
    pub async fn guild_channels(&self, guild_id: Id<GuildMarker>) -> Result<Vec<Channel>> {
        let path = format!("/guilds/{guild_id}/channels");
        self.request_json(Method::GET, &path, &[], None, true).await
    }

    /// `GET /channels/{channel_id}` — a single channel.
    pub async fn channel(&self, channel_id: Id<ChannelMarker>) -> Result<Channel> {
        let path = format!("/channels/{channel_id}");
        self.request_json(Method::GET, &path, &[], None, true).await
    }

    /// `POST /guilds/{guild_id}/channels` — create a channel.
    pub async fn create_channel(
        &self,
        guild_id: Id<GuildMarker>,
        payload: &impl Serialize,
    ) -> Result<Channel> {
        let path = format!("/guilds/{guild_id}/channels");
        let body = to_body(payload)?;
        self.request_json(Method::POST, &path, &[], Some(&body), true)
            .await
    }

    /// `PATCH /channels/{channel_id}` — edit a channel.
    pub async fn edit_channel(
        &self,
        channel_id: Id<ChannelMarker>,
        payload: &impl Serialize,
    ) -> Result<Channel> {
        let path = format!("/channels/{channel_id}");
        let body = to_body(payload)?;
        self.request_json(Method::PATCH, &path, &[], Some(&body), true)
            .await
    }

    /// `DELETE /channels/{channel_id}` — delete a channel.
    pub async fn delete_channel(&self, channel_id: Id<ChannelMarker>) -> Result<Channel> {
        let path = format!("/channels/{channel_id}");
        self.request_json(Method::DELETE, &path, &[], None, true)
            .await
    }

    /// `GET /guilds/{guild_id}/members/{user_id}` — a single guild member.
    pub async fn guild_member(
        &self,
        guild_id: Id<GuildMarker>,
        user_id: Id<UserMarker>,
    ) -> Result<Member> {
        let path = format!("/guilds/{guild_id}/members/{user_id}");
        self.request_json(Method::GET, &path, &[], None, true).await
    }

    /// `GET /guilds/{guild_id}/members?limit=...&after=...` — list guild members.
    pub async fn guild_members(
        &self,
        guild_id: Id<GuildMarker>,
        limit: Option<u32>,
        after: Option<Id<UserMarker>>,
    ) -> Result<Vec<Member>> {
        let path = format!("/guilds/{guild_id}/members");
        let mut query: Vec<(&str, String)> = Vec::new();
        query_push(&mut query, "limit", limit.map(|value| value.to_string()));
        query_push(&mut query, "after", after.map(|value| value.to_string()));
        self.request_json(Method::GET, &path, &query, None, true)
            .await
    }

    /// `PUT /guilds/{guild_id}/members/{user_id}` — add a user to a guild.
    pub async fn add_guild_member(
        &self,
        guild_id: Id<GuildMarker>,
        user_id: Id<UserMarker>,
        payload: &impl Serialize,
    ) -> Result<Member> {
        let path = format!("/guilds/{guild_id}/members/{user_id}");
        let body = to_body(payload)?;
        self.request_json(Method::PUT, &path, &[], Some(&body), true)
            .await
    }

    /// `DELETE /guilds/{guild_id}/members/{user_id}` — kick a member.
    pub async fn remove_guild_member(
        &self,
        guild_id: Id<GuildMarker>,
        user_id: Id<UserMarker>,
    ) -> Result<()> {
        let path = format!("/guilds/{guild_id}/members/{user_id}");
        self.request_empty(Method::DELETE, &path, &[], None, true)
            .await
    }

    /// `GET /guilds/{guild_id}/roles` — all roles of a guild.
    pub async fn guild_roles(&self, guild_id: Id<GuildMarker>) -> Result<Vec<Role>> {
        let path = format!("/guilds/{guild_id}/roles");
        self.request_json(Method::GET, &path, &[], None, true).await
    }

    /// `POST /guilds/{guild_id}/roles` — create a role.
    pub async fn create_guild_role(
        &self,
        guild_id: Id<GuildMarker>,
        payload: &impl Serialize,
    ) -> Result<Role> {
        let path = format!("/guilds/{guild_id}/roles");
        let body = to_body(payload)?;
        self.request_json(Method::POST, &path, &[], Some(&body), true)
            .await
    }

    /// `PATCH /guilds/{guild_id}/roles/{role_id}` — edit a role.
    pub async fn edit_guild_role(
        &self,
        guild_id: Id<GuildMarker>,
        role_id: Id<RoleMarker>,
        payload: &impl Serialize,
    ) -> Result<Role> {
        let path = format!("/guilds/{guild_id}/roles/{role_id}");
        let body = to_body(payload)?;
        self.request_json(Method::PATCH, &path, &[], Some(&body), true)
            .await
    }

    /// `DELETE /guilds/{guild_id}/roles/{role_id}` — delete a role.
    pub async fn delete_guild_role(
        &self,
        guild_id: Id<GuildMarker>,
        role_id: Id<RoleMarker>,
    ) -> Result<()> {
        let path = format!("/guilds/{guild_id}/roles/{role_id}");
        self.request_empty(Method::DELETE, &path, &[], None, true)
            .await
    }

    /// `PUT /guilds/{guild_id}/bans/{user_id}` — ban a member.
    pub async fn ban_member(
        &self,
        guild_id: Id<GuildMarker>,
        user_id: Id<UserMarker>,
        delete_message_seconds: Option<u64>,
    ) -> Result<()> {
        let path = format!("/guilds/{guild_id}/bans/{user_id}");
        #[derive(Serialize)]
        struct BanBody {
            #[serde(skip_serializing_if = "Option::is_none")]
            delete_message_seconds: Option<u64>,
        }
        let body = match delete_message_seconds {
            Some(seconds) => Some(to_body(&BanBody {
                delete_message_seconds: Some(seconds),
            })?),
            None => None,
        };
        self.request_empty(Method::PUT, &path, &[], body.as_deref(), true)
            .await
    }

    /// `DELETE /guilds/{guild_id}/bans/{user_id}` — unban a user.
    pub async fn unban_member(
        &self,
        guild_id: Id<GuildMarker>,
        user_id: Id<UserMarker>,
    ) -> Result<()> {
        let path = format!("/guilds/{guild_id}/bans/{user_id}");
        self.request_empty(Method::DELETE, &path, &[], None, true)
            .await
    }

    // ------------------------------------------------------------------
    // Messages
    // ------------------------------------------------------------------

    /// `GET /channels/{channel_id}/messages` — message history.
    pub async fn channel_messages(
        &self,
        channel_id: Id<ChannelMarker>,
        limit: Option<u8>,
        before: Option<Id<MessageMarker>>,
        after: Option<Id<MessageMarker>>,
        around: Option<Id<MessageMarker>>,
    ) -> Result<Vec<Message>> {
        let path = format!("/channels/{channel_id}/messages");
        let mut query: Vec<(&str, String)> = Vec::new();
        query_push(&mut query, "limit", limit.map(|value| value.to_string()));
        query_push(&mut query, "before", before.map(|value| value.to_string()));
        query_push(&mut query, "after", after.map(|value| value.to_string()));
        query_push(&mut query, "around", around.map(|value| value.to_string()));
        self.request_json(Method::GET, &path, &query, None, true)
            .await
    }

    /// `GET /channels/{channel_id}/messages/{message_id}` — a single message.
    pub async fn channel_message(
        &self,
        channel_id: Id<ChannelMarker>,
        message_id: Id<MessageMarker>,
    ) -> Result<Message> {
        let path = format!("/channels/{channel_id}/messages/{message_id}");
        self.request_json(Method::GET, &path, &[], None, true).await
    }

    /// `POST /channels/{channel_id}/messages` — send a message.
    pub async fn create_message(
        &self,
        channel_id: Id<ChannelMarker>,
        payload: &MessagePayload,
    ) -> Result<Message> {
        let path = format!("/channels/{channel_id}/messages");
        let body = to_body(payload)?;
        self.request_json(Method::POST, &path, &[], Some(&body), true)
            .await
    }

    /// `POST /channels/{channel_id}/messages` with an arbitrary JSON body.
    pub async fn create_message_raw(
        &self,
        channel_id: Id<ChannelMarker>,
        payload: &impl Serialize,
    ) -> Result<Message> {
        let path = format!("/channels/{channel_id}/messages");
        let body = to_body(payload)?;
        self.request_json(Method::POST, &path, &[], Some(&body), true)
            .await
    }

    /// `PATCH /channels/{channel_id}/messages/{message_id}` — edit a message.
    pub async fn edit_message(
        &self,
        channel_id: Id<ChannelMarker>,
        message_id: Id<MessageMarker>,
        payload: &MessagePayload,
    ) -> Result<Message> {
        let path = format!("/channels/{channel_id}/messages/{message_id}");
        let body = to_body(payload)?;
        self.request_json(Method::PATCH, &path, &[], Some(&body), true)
            .await
    }

    /// `DELETE /channels/{channel_id}/messages/{message_id}` — delete a message.
    pub async fn delete_message(
        &self,
        channel_id: Id<ChannelMarker>,
        message_id: Id<MessageMarker>,
    ) -> Result<()> {
        let path = format!("/channels/{channel_id}/messages/{message_id}");
        self.request_empty(Method::DELETE, &path, &[], None, true)
            .await
    }

    /// `POST /channels/{channel_id}/messages/bulk-delete` — delete up to 100 messages.
    pub async fn bulk_delete_messages(
        &self,
        channel_id: Id<ChannelMarker>,
        message_ids: &[Id<MessageMarker>],
    ) -> Result<()> {
        let path = format!("/channels/{channel_id}/messages/bulk-delete");
        let body = to_body(&BulkDeleteBody {
            messages: message_ids,
        })?;
        self.request_empty(Method::POST, &path, &[], Some(&body), true)
            .await
    }

    /// `POST /channels/{channel_id}/typing` — show the typing indicator.
    pub async fn trigger_typing(&self, channel_id: Id<ChannelMarker>) -> Result<()> {
        let path = format!("/channels/{channel_id}/typing");
        self.request_empty(Method::POST, &path, &[], None, true)
            .await
    }

    /// `PUT /channels/{channel_id}/messages/{message_id}/reactions/{emoji}/@me`.
    pub async fn add_reaction(
        &self,
        channel_id: Id<ChannelMarker>,
        message_id: Id<MessageMarker>,
        emoji: &str,
    ) -> Result<()> {
        let path = format!(
            "/channels/{channel_id}/messages/{message_id}/reactions/{}/@me",
            encode_path_segment(emoji)
        );
        self.request_empty(Method::PUT, &path, &[], None, true)
            .await
    }

    /// `DELETE .../reactions/{emoji}/@me` — remove the bot's own reaction.
    pub async fn remove_reaction(
        &self,
        channel_id: Id<ChannelMarker>,
        message_id: Id<MessageMarker>,
        emoji: &str,
    ) -> Result<()> {
        let path = format!(
            "/channels/{channel_id}/messages/{message_id}/reactions/{}/@me",
            encode_path_segment(emoji)
        );
        self.request_empty(Method::DELETE, &path, &[], None, true)
            .await
    }

    /// `DELETE .../reactions/{emoji}/{user_id}` — remove a reaction of a user.
    pub async fn remove_user_reaction(
        &self,
        channel_id: Id<ChannelMarker>,
        message_id: Id<MessageMarker>,
        emoji: &str,
        user_id: Id<UserMarker>,
    ) -> Result<()> {
        let path = format!(
            "/channels/{channel_id}/messages/{message_id}/reactions/{}/{user_id}",
            encode_path_segment(emoji)
        );
        self.request_empty(Method::DELETE, &path, &[], None, true)
            .await
    }

    /// `GET .../reactions/{emoji}` — users that reacted with the emoji.
    pub async fn reactions(
        &self,
        channel_id: Id<ChannelMarker>,
        message_id: Id<MessageMarker>,
        emoji: &str,
        limit: Option<u32>,
        after: Option<Id<UserMarker>>,
    ) -> Result<Vec<User>> {
        let path = format!(
            "/channels/{channel_id}/messages/{message_id}/reactions/{}",
            encode_path_segment(emoji)
        );
        let mut query: Vec<(&str, String)> = Vec::new();
        query_push(&mut query, "limit", limit.map(|value| value.to_string()));
        query_push(&mut query, "after", after.map(|value| value.to_string()));
        self.request_json(Method::GET, &path, &query, None, true)
            .await
    }

    /// `DELETE .../reactions` — remove all reactions from a message.
    pub async fn clear_reactions(
        &self,
        channel_id: Id<ChannelMarker>,
        message_id: Id<MessageMarker>,
    ) -> Result<()> {
        let path = format!("/channels/{channel_id}/messages/{message_id}/reactions");
        self.request_empty(Method::DELETE, &path, &[], None, true)
            .await
    }

    /// `DELETE .../reactions/{emoji}` — remove all reactions with one emoji.
    pub async fn clear_emoji_reactions(
        &self,
        channel_id: Id<ChannelMarker>,
        message_id: Id<MessageMarker>,
        emoji: &str,
    ) -> Result<()> {
        let path = format!(
            "/channels/{channel_id}/messages/{message_id}/reactions/{}",
            encode_path_segment(emoji)
        );
        self.request_empty(Method::DELETE, &path, &[], None, true)
            .await
    }

    /// `PUT /channels/{channel_id}/messages/pins/{message_id}` — pin a message.
    pub async fn pin_message(
        &self,
        channel_id: Id<ChannelMarker>,
        message_id: Id<MessageMarker>,
    ) -> Result<()> {
        let path = format!("/channels/{channel_id}/messages/pins/{message_id}");
        self.request_empty(Method::PUT, &path, &[], None, true)
            .await
    }

    /// `DELETE /channels/{channel_id}/messages/pins/{message_id}` — unpin a message.
    pub async fn unpin_message(
        &self,
        channel_id: Id<ChannelMarker>,
        message_id: Id<MessageMarker>,
    ) -> Result<()> {
        let path = format!("/channels/{channel_id}/messages/pins/{message_id}");
        self.request_empty(Method::DELETE, &path, &[], None, true)
            .await
    }

    /// `GET /channels/{channel_id}/messages/pins` — pinned messages of a channel.
    pub async fn pinned_messages(
        &self,
        channel_id: Id<ChannelMarker>,
        limit: Option<u32>,
        before: Option<String>,
    ) -> Result<Vec<Message>> {
        let path = format!("/channels/{channel_id}/messages/pins");
        let mut query: Vec<(&str, String)> = Vec::new();
        query_push(&mut query, "limit", limit.map(|value| value.to_string()));
        query_push(&mut query, "before", before);
        self.request_json(Method::GET, &path, &query, None, true)
            .await
    }

    // ------------------------------------------------------------------
    // Interactions
    // ------------------------------------------------------------------

    /// `POST /interactions/{interaction_id}/{token}/callback?with_response=1`.
    ///
    /// This endpoint is called **without** the `Authorization` header, exactly
    /// like the official libraries do.
    pub async fn create_interaction_response(
        &self,
        interaction_id: Id<InteractionMarker>,
        token: &str,
        response: &InteractionResponse,
    ) -> Result<()> {
        let path = format!(
            "/interactions/{interaction_id}/{}/callback",
            encode_path_segment(token)
        );
        let query = [("with_response", "1".to_string())];
        let body = to_body(response)?;
        self.request_empty(Method::POST, &path, &query, Some(&body), false)
            .await
    }

    /// `POST /webhooks/{application_id}/{token}?wait=true` — send a followup message.
    pub async fn create_followup_message(
        &self,
        application_id: Id<ApplicationMarker>,
        token: &str,
        payload: &MessagePayload,
    ) -> Result<Message> {
        let path = format!("/webhooks/{application_id}/{}", encode_path_segment(token));
        let query = [
            ("wait", "true".to_string()),
            ("with_components", "true".to_string()),
        ];
        let body = to_body(payload)?;
        self.request_json(Method::POST, &path, &query, Some(&body), false)
            .await
    }

    /// `GET /webhooks/{application_id}/{token}/messages/@original`.
    pub async fn get_original_interaction_response(
        &self,
        application_id: Id<ApplicationMarker>,
        token: &str,
    ) -> Result<Message> {
        let path = format!(
            "/webhooks/{application_id}/{}/messages/@original",
            encode_path_segment(token)
        );
        self.request_json(Method::GET, &path, &[], None, false)
            .await
    }

    /// `PATCH /webhooks/{application_id}/{token}/messages/@original`.
    pub async fn edit_original_interaction_response(
        &self,
        application_id: Id<ApplicationMarker>,
        token: &str,
        payload: &MessagePayload,
    ) -> Result<Message> {
        let path = format!(
            "/webhooks/{application_id}/{}/messages/@original",
            encode_path_segment(token)
        );
        let body = to_body(payload)?;
        self.request_json(Method::PATCH, &path, &[], Some(&body), false)
            .await
    }

    /// `DELETE /webhooks/{application_id}/{token}/messages/@original`.
    pub async fn delete_original_interaction_response(
        &self,
        application_id: Id<ApplicationMarker>,
        token: &str,
    ) -> Result<()> {
        let path = format!(
            "/webhooks/{application_id}/{}/messages/@original",
            encode_path_segment(token)
        );
        self.request_empty(Method::DELETE, &path, &[], None, false)
            .await
    }

    /// `PATCH /webhooks/{application_id}/{token}/messages/{message_id}` — edit a followup.
    pub async fn edit_followup_message(
        &self,
        application_id: Id<ApplicationMarker>,
        token: &str,
        message_id: Id<MessageMarker>,
        payload: &MessagePayload,
    ) -> Result<Message> {
        let path = format!(
            "/webhooks/{application_id}/{}/messages/{message_id}",
            encode_path_segment(token)
        );
        let body = to_body(payload)?;
        self.request_json(Method::PATCH, &path, &[], Some(&body), false)
            .await
    }

    /// `DELETE /webhooks/{application_id}/{token}/messages/{message_id}` — delete a followup.
    pub async fn delete_followup_message(
        &self,
        application_id: Id<ApplicationMarker>,
        token: &str,
        message_id: Id<MessageMarker>,
    ) -> Result<()> {
        let path = format!(
            "/webhooks/{application_id}/{}/messages/{message_id}",
            encode_path_segment(token)
        );
        self.request_empty(Method::DELETE, &path, &[], None, false)
            .await
    }

    // ------------------------------------------------------------------
    // Application commands
    // ------------------------------------------------------------------

    /// `GET /applications/{application_id}/commands` — global commands.
    pub async fn global_commands(
        &self,
        application_id: Id<ApplicationMarker>,
    ) -> Result<Vec<Command>> {
        let path = format!("/applications/{application_id}/commands");
        self.request_json(Method::GET, &path, &[], None, true).await
    }

    /// `GET /applications/{application_id}/commands/{command_id}`.
    pub async fn global_command(
        &self,
        application_id: Id<ApplicationMarker>,
        command_id: Id<CommandMarker>,
    ) -> Result<Command> {
        let path = format!("/applications/{application_id}/commands/{command_id}");
        self.request_json(Method::GET, &path, &[], None, true).await
    }

    /// `POST /applications/{application_id}/commands` — create a global command.
    pub async fn create_global_command(
        &self,
        application_id: Id<ApplicationMarker>,
        command: &Command,
    ) -> Result<Command> {
        let path = format!("/applications/{application_id}/commands");
        let body = to_body(command)?;
        self.request_json(Method::POST, &path, &[], Some(&body), true)
            .await
    }

    /// `PATCH /applications/{application_id}/commands/{command_id}`.
    pub async fn edit_global_command(
        &self,
        application_id: Id<ApplicationMarker>,
        command_id: Id<CommandMarker>,
        command: &Command,
    ) -> Result<Command> {
        let path = format!("/applications/{application_id}/commands/{command_id}");
        let body = to_body(command)?;
        self.request_json(Method::PATCH, &path, &[], Some(&body), true)
            .await
    }

    /// `DELETE /applications/{application_id}/commands/{command_id}`.
    pub async fn delete_global_command(
        &self,
        application_id: Id<ApplicationMarker>,
        command_id: Id<CommandMarker>,
    ) -> Result<()> {
        let path = format!("/applications/{application_id}/commands/{command_id}");
        self.request_empty(Method::DELETE, &path, &[], None, true)
            .await
    }

    /// `PUT /applications/{application_id}/commands` — bulk overwrite global commands.
    pub async fn bulk_overwrite_global_commands(
        &self,
        application_id: Id<ApplicationMarker>,
        commands: &[Command],
    ) -> Result<Vec<Command>> {
        let path = format!("/applications/{application_id}/commands");
        let body = to_body(commands)?;
        self.request_json(Method::PUT, &path, &[], Some(&body), true)
            .await
    }

    /// `GET /applications/{application_id}/guilds/{guild_id}/commands`.
    pub async fn guild_commands(
        &self,
        application_id: Id<ApplicationMarker>,
        guild_id: Id<GuildMarker>,
    ) -> Result<Vec<Command>> {
        let path = format!("/applications/{application_id}/guilds/{guild_id}/commands");
        self.request_json(Method::GET, &path, &[], None, true).await
    }

    /// `POST /applications/{application_id}/guilds/{guild_id}/commands`.
    pub async fn create_guild_command(
        &self,
        application_id: Id<ApplicationMarker>,
        guild_id: Id<GuildMarker>,
        command: &Command,
    ) -> Result<Command> {
        let path = format!("/applications/{application_id}/guilds/{guild_id}/commands");
        let body = to_body(command)?;
        self.request_json(Method::POST, &path, &[], Some(&body), true)
            .await
    }

    /// `PATCH /applications/{application_id}/guilds/{guild_id}/commands/{command_id}`.
    pub async fn edit_guild_command(
        &self,
        application_id: Id<ApplicationMarker>,
        guild_id: Id<GuildMarker>,
        command_id: Id<CommandMarker>,
        command: &Command,
    ) -> Result<Command> {
        let path =
            format!("/applications/{application_id}/guilds/{guild_id}/commands/{command_id}");
        let body = to_body(command)?;
        self.request_json(Method::PATCH, &path, &[], Some(&body), true)
            .await
    }

    /// `DELETE /applications/{application_id}/guilds/{guild_id}/commands/{command_id}`.
    pub async fn delete_guild_command(
        &self,
        application_id: Id<ApplicationMarker>,
        guild_id: Id<GuildMarker>,
        command_id: Id<CommandMarker>,
    ) -> Result<()> {
        let path =
            format!("/applications/{application_id}/guilds/{guild_id}/commands/{command_id}");
        self.request_empty(Method::DELETE, &path, &[], None, true)
            .await
    }

    /// `PUT /applications/{application_id}/guilds/{guild_id}/commands` — bulk overwrite.
    pub async fn bulk_overwrite_guild_commands(
        &self,
        application_id: Id<ApplicationMarker>,
        guild_id: Id<GuildMarker>,
        commands: &[Command],
    ) -> Result<Vec<Command>> {
        let path = format!("/applications/{application_id}/guilds/{guild_id}/commands");
        let body = to_body(commands)?;
        self.request_json(Method::PUT, &path, &[], Some(&body), true)
            .await
    }

    /// Synchronize global commands with the API.
    ///
    /// The remote list is fetched first and compared with the local definitions
    /// ignoring server-assigned fields (`id`, `version`, timestamps, ...). The
    /// bulk overwrite (`PUT`) is sent only when something actually changed, so
    /// frequent bot restarts do not waste the command write budget.
    pub async fn sync_global_commands(
        &self,
        application_id: Id<ApplicationMarker>,
        commands: &[Command],
    ) -> Result<CommandSyncReport> {
        validate_commands(commands)?;
        let remote = self.global_commands(application_id).await?;
        let (report, changed) = diff_commands(&remote, commands);
        if changed {
            self.bulk_overwrite_global_commands(application_id, commands)
                .await?;
        }
        Ok(report)
    }

    /// Synchronize guild-specific commands with the API (see [`Rest::sync_global_commands`]).
    pub async fn sync_guild_commands(
        &self,
        application_id: Id<ApplicationMarker>,
        guild_id: Id<GuildMarker>,
        commands: &[Command],
    ) -> Result<CommandSyncReport> {
        validate_commands(commands)?;
        let remote = self.guild_commands(application_id, guild_id).await?;
        let (report, changed) = diff_commands(&remote, commands);
        if changed {
            self.bulk_overwrite_guild_commands(application_id, guild_id, commands)
                .await?;
        }
        Ok(report)
    }

    // ------------------------------------------------------------------
    // Automatic pagination helpers
    // ------------------------------------------------------------------

    /// Fetch up to `limit` most recent messages, transparently walking older
    /// pages with the `before` cursor.
    ///
    /// Messages stay in the order returned by the API (newest first). At most
    /// 100 messages are requested per HTTP call; `limit == 0` sends no request.
    /// Stops at the oldest available message or as soon as `limit` is reached.
    pub async fn recent_messages(
        &self,
        channel_id: Id<ChannelMarker>,
        limit: usize,
    ) -> Result<Vec<Message>> {
        const PAGE_LIMIT: usize = 100;
        if limit == 0 {
            return Ok(Vec::new());
        }
        let mut messages = Vec::with_capacity(limit.min(4096));
        let mut before: Option<Id<MessageMarker>> = None;
        while messages.len() < limit {
            let want = (limit - messages.len()).min(PAGE_LIMIT);
            let page = self
                .channel_messages(channel_id, Some(want as u8), before, None, None)
                .await?;
            let received = page.len();
            if received == 0 {
                break;
            }
            let next = page.last().map(|message| message.id);
            messages.extend(page);
            if messages.len() >= limit {
                messages.truncate(limit);
                break;
            }
            // A short page means the end of history. Advance only on a full
            // page whose last id is strictly older; otherwise stop instead of
            // spinning on a bad or repeating cursor.
            match next {
                Some(id) if received == want && before.is_none_or(|previous| id < previous) => {
                    before = Some(id);
                }
                _ => break,
            }
        }
        Ok(messages)
    }

    /// Fetch every guild member, following the `after` cursor automatically.
    ///
    /// Requests pages of up to 1000 members (the API maximum). Snowflake ids
    /// advance monotonically between pages, so the result contains each member
    /// once. A guild with more than 1000 members takes several sequential
    /// requests, each governed by the normal rate limiter and retries.
    pub async fn all_guild_members(&self, guild_id: Id<GuildMarker>) -> Result<Vec<Member>> {
        use futures_util::TryStreamExt;
        self.member_pages(guild_id)
            .try_fold(Vec::new(), |mut all, page| async move {
                all.extend(page);
                Ok(all)
            })
            .await
    }
    /// Lazily fetch pages of up to 1000 entries in ascending ID order.
    pub fn member_pages(
        &self,
        guild_id: Id<GuildMarker>,
    ) -> impl futures_util::Stream<Item = Result<Vec<Member>>> + '_ {
        futures_util::stream::try_unfold((None, false), move |(after, done)| async move {
            if done {
                return Ok(None);
            }
            let page = self.guild_members(guild_id, Some(1000), after).await?;
            if page.is_empty() {
                return Ok(None);
            }
            let next = page.iter().rev().find_map(Member::user_id);
            let done = page.len() != 1000 || next <= after;
            Ok(Some((page, (next, done))))
        })
    }

    /// Fetch every user who reacted with `emoji`, following `after` pages.
    ///
    /// The API returns users in ascending id order; pages of up to 100 are
    /// requested until a short or empty page arrives.
    pub async fn all_reaction_users(
        &self,
        channel_id: Id<ChannelMarker>,
        message_id: Id<MessageMarker>,
        emoji: &str,
    ) -> Result<Vec<User>> {
        use futures_util::TryStreamExt;
        self.reaction_pages(channel_id, message_id, emoji)
            .try_fold(Vec::new(), |mut all, page| async move {
                all.extend(page);
                Ok(all)
            })
            .await
    }
    /// Lazily fetch pages of up to 100 entries in ascending ID order.
    pub fn reaction_pages<'a>(
        &'a self,
        channel_id: Id<ChannelMarker>,
        message_id: Id<MessageMarker>,
        emoji: &'a str,
    ) -> impl futures_util::Stream<Item = Result<Vec<User>>> + 'a {
        futures_util::stream::try_unfold((None, false), move |(after, done)| async move {
            if done {
                return Ok(None);
            }
            let page = self
                .reactions(channel_id, message_id, emoji, Some(100), after)
                .await?;
            if page.is_empty() {
                return Ok(None);
            }
            let next = page.last().map(|u| u.id);
            let done = page.len() != 100 || next <= after;
            Ok(Some((page, (next, done))))
        })
    }

    /// Fetch every guild the current user belongs to, across all `after` pages.
    ///
    /// Uses the same `/users/@me/guilds` endpoint as
    /// [`current_user_guilds`](Self::current_user_guilds). Each page contains
    /// up to 200 guilds; `with_counts` asks the API for approximate member and
    /// online counts.
    pub async fn all_current_user_guilds(&self, with_counts: bool) -> Result<Vec<PartialGuild>> {
        use futures_util::TryStreamExt;
        self.guild_pages(with_counts)
            .try_fold(Vec::new(), |mut all, page| async move {
                all.extend(page);
                Ok(all)
            })
            .await
    }
    /// Lazily fetch pages of up to 200 entries in ascending ID order.
    pub fn guild_pages(
        &self,
        with_counts: bool,
    ) -> impl futures_util::Stream<Item = Result<Vec<PartialGuild>>> + '_ {
        futures_util::stream::try_unfold((None, false), move |(after, done)| async move {
            if done {
                return Ok(None);
            }
            let page = self
                .current_user_guilds_with(200, after, with_counts)
                .await?;
            if page.is_empty() {
                return Ok(None);
            }
            let next = page.last().map(|g| g.id);
            let done = page.len() != 200 || next <= after;
            Ok(Some((page, (next, done))))
        })
    }

    // ------------------------------------------------------------------
    // Raw escape hatch
    // ------------------------------------------------------------------

    /// Send an arbitrary authenticated request and return the raw body.
    ///
    /// Useful for endpoints that are not wrapped by a dedicated method yet.
    /// The path is relative to the API base (for example `/users/@me`).
    pub async fn request_raw(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<&[u8]>,
    ) -> Result<bytes::Bytes> {
        self.send_raw(method, path, query, body, true).await
    }

    /// Send an arbitrary authenticated request and deserialize the JSON response.
    pub async fn request_json_raw<T: serde::de::DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<&[u8]>,
    ) -> Result<T> {
        self.request_json(method, path, query, body, true).await
    }
}

#[derive(Serialize)]
struct BulkDeleteBody<'a> {
    messages: &'a [Id<MessageMarker>],
}

fn validate_commands(commands: &[Command]) -> Result<()> {
    for command in commands {
        command.validate().map_err(|error| {
            Error::Other(format!("invalid command {:?}: {error}", command.name))
        })?;
    }
    Ok(())
}

/// Compare remote and local commands and produce a sync report.
///
/// Returns the report and whether a bulk overwrite has to be sent.
fn diff_commands(remote: &[Command], local: &[Command]) -> (CommandSyncReport, bool) {
    let mut report = CommandSyncReport::default();
    for command in local {
        match remote.iter().find(|existing| existing.name == command.name) {
            None => report.created.push(command.name.clone()),
            Some(existing) => {
                if existing.definition() == command.definition() {
                    report.unchanged += 1;
                } else {
                    report.updated.push(command.name.clone());
                }
            }
        }
    }
    for existing in remote {
        if !local.iter().any(|command| command.name == existing.name) {
            report.removed.push(existing.name.clone());
        }
    }
    let changed =
        !report.created.is_empty() || !report.updated.is_empty() || !report.removed.is_empty();
    report.applied = changed;
    (report, changed)
}

impl Rest {
    /// Lazily fetch history in pages of at most 100, newest first.
    pub fn message_pages(
        &self,
        channel: Id<ChannelMarker>,
        limit: usize,
    ) -> impl futures_util::Stream<Item = Result<Vec<Message>>> + '_ {
        futures_util::stream::try_unfold((None, limit), move |(before, left)| async move {
            if left == 0 {
                return Ok(None);
            }
            let want = left.min(100);
            let mut page = self
                .channel_messages(channel, Some(want as u8), before, None, None)
                .await?;
            page.truncate(want);
            let Some(last) = page.last() else {
                return Ok(None);
            };
            let next = Some(last.id);
            if before.is_some() && next >= before {
                return Err(crate::Error::other("history cursor did not advance"));
            }
            let remaining = if page.len() < want {
                0
            } else {
                left - page.len()
            };
            Ok(Some((page, (next, remaining))))
        })
    }
}
