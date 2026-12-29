//! Integration tests for models, builders, serde and the cache.

use lolka::model::*;
use lolka::prelude::*;
use sonic_rs::{JsonValueTrait, Value};

const GUILD_CREATE: &[u8] = include_bytes!("fixtures/guild_create.json");

const MESSAGE_CREATE: &str = r#"{
  "id": "9000000000000000",
  "channel_id": "9000000000000001",
  "guild_id": "9000000000000002",
  "author": {
    "id": "9000000000000003",
    "username": "demo",
    "discriminator": "0000",
    "global_name": "Demo",
    "avatar": "https://cdn.lolka.app/avatars/9000000000000003.png",
    "bot": false,
    "system": false,
    "flags": 0,
    "public_flags": 64
  },
  "member": { "roles": [], "joined_at": "2026-01-01T00:00:00.000Z", "deaf": false, "mute": false },
  "content": "привет   мир!! как дела?",
  "timestamp": "2026-12-23T12:00:00.000Z",
  "edited_timestamp": null,
  "tts": false,
  "mention_everyone": false,
  "mentions": [],
  "mention_roles": [],
  "attachments": [],
  "embeds": [],
  "reactions": [
    { "count": 2, "me": true, "emoji": { "id": null, "name": "🔥" } }
  ],
  "pinned": false,
  "type": 0,
  "flags": 0,
  "components": [
    { "type": 1, "components": [ { "type": 2, "style": 1, "label": "Ок", "custom_id": "ok:1" } ] }
  ]
}"#;

#[test]
fn guild_create_fixture_parses() {
    let guild: Guild = sonic_rs::from_slice(GUILD_CREATE).expect("real GUILD_CREATE must parse");

    assert_eq!(guild.id, GuildId::new(9000000000000002));
    assert_eq!(guild.name, "Clippy");
    assert_eq!(guild.owner_id, Some(UserId::new(9000000000000003)));
    assert_eq!(guild.icon, None);
    assert_eq!(guild.unavailable, Some(false));
    assert!(guild.features.contains(&"COMMUNITY".to_string()));
    assert!(guild.features.contains(&"NEWS".to_string()));

    assert_eq!(guild.channels.len(), 5);
    assert_eq!(guild.channels.iter().filter(|c| c.is_text()).count(), 2);
    assert_eq!(guild.channels.iter().filter(|c| c.is_voice()).count(), 1);
    assert_eq!(guild.channels.iter().filter(|c| c.is_category()).count(), 2);
    assert_eq!(guild.text_channels().count(), 2);

    let general = guild
        .channel(ChannelId::new(9000000000000001))
        .expect("«общий» channel");
    assert_eq!(general.name(), "общий");
    assert_eq!(general.kind, ChannelKind::Text);
    assert!(!general.is_thread());
    assert!(!general.is_voice());
    assert_eq!(general.parent_id, Some(ChannelId::new(9000000000000005)));
    assert_eq!(general.mention(), "<#9000000000000001>");
    assert!(guild.channel(ChannelId::new(1)).is_none());

    assert_eq!(guild.roles.len(), 2);
    assert_eq!(guild.members.len(), 2);
    let everyone = guild.everyone_role().expect("@everyone role");
    assert_eq!(everyone.name, "@everyone");
    assert_eq!(everyone.permissions.bits(), 954378344451649);
    let bot_role = guild.role(RoleId::new(9000000000000006)).unwrap();
    assert!(bot_role.managed);

    let me = guild.member(UserId::new(9000000000000000)).unwrap();
    assert_eq!(me.display_name(), Some("demo_bot"));
    assert_eq!(me.roles, vec![RoleId::new(9000000000000006)]);
    assert_eq!(me.user_id(), Some(UserId::new(9000000000000000)));
    let owner = guild.member(UserId::new(9000000000000003)).unwrap();
    assert_eq!(owner.display_name(), Some("demo-user"));

    // Serializing back produces valid JSON with snowflakes as strings.
    let bytes = sonic_rs::to_vec(&guild).unwrap();
    let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(value["id"], "9000000000000002");
    assert_eq!(value["channels"][0]["type"], 4);
    let roundtrip: Guild = sonic_rs::from_slice(&bytes).unwrap();
    assert_eq!(roundtrip.id, guild.id);
    assert_eq!(roundtrip.channels.len(), guild.channels.len());
}

#[test]
fn message_parses_and_exposes_helpers() {
    let message: Message = sonic_rs::from_str(MESSAGE_CREATE).unwrap();
    assert_eq!(message.id, MessageId::new(9000000000000000));
    assert_eq!(message.channel_id, ChannelId::new(9000000000000001));
    assert_eq!(message.guild_id, Some(GuildId::new(9000000000000002)));
    assert_eq!(message.author.id, UserId::new(9000000000000003));
    assert_eq!(message.author.username, "demo");
    assert_eq!(message.author.display_name(), "Demo");
    assert_eq!(message.author.tag(), "demo");
    assert!(message.author.avatar_url().is_some());
    assert!(!message.is_dm());
    assert!(!message.is_from_bot());
    assert!(!message.is_edited());
    assert!(message.has_components());
    assert_eq!(message.kind, MessageKind::Default);
    assert_eq!(message.content, "привет   мир!! как дела?");
    assert_eq!(message.reactions.as_ref().unwrap()[0].count, 2);
    assert_eq!(
        message.reactions.as_ref().unwrap()[0].emoji.name.as_deref(),
        Some("🔥")
    );
    assert_eq!(message.components.len(), 1);
    assert_eq!(message.components[0].kind, ComponentKind::ActionRow);
    let children = message.components[0].components.as_ref().unwrap();
    assert_eq!(children[0].custom_id.as_deref(), Some("ok:1"));
    assert_eq!(children[0].style, Some(ButtonStyle::Primary));
    assert!(message.member.is_some());

    // DM detection.
    let dm: Message = sonic_rs::from_str(r#"{"id":"1","channel_id":"2","content":"hi"}"#).unwrap();
    assert!(dm.is_dm());
    assert!(!dm.author.bot);
    assert_eq!(dm.kind, MessageKind::Default);
}

#[test]
fn open_enums_keep_unknown_values() {
    let unknown: Message = sonic_rs::from_str(r#"{"id":"1","type":200,"flags":0}"#).unwrap();
    assert_eq!(unknown.kind, MessageKind::Unknown(200));
    assert_eq!(unknown.kind.to_raw(), 200);
    let value: serde_json::Value =
        serde_json::from_slice(&sonic_rs::to_vec(&unknown.kind).unwrap()).unwrap();
    assert_eq!(value, 200);

    let channel: Channel = sonic_rs::from_str(r#"{"id":"5","type":77,"name":"future"}"#).unwrap();
    assert_eq!(channel.kind, ChannelKind::Unknown(77));
    assert!(!channel.is_text());
    assert!(!channel.is_voice());

    assert_eq!(ChannelKind::from_raw(11), ChannelKind::PublicThread);
    assert_eq!(ChannelKind::PublicThread.to_raw(), 11);
    assert!(ChannelKind::PublicThread.is_thread());
    assert!(ChannelKind::AnnouncementThread.is_text());
    assert_eq!(ChannelKind::from_raw(13), ChannelKind::StageVoice);
    assert!(ChannelKind::StageVoice.is_voice());

    assert_eq!(InteractionType::from_raw(5), InteractionType::ModalSubmit);
    assert_eq!(ButtonStyle::from_raw(1), ButtonStyle::Primary);
    assert_eq!(ComponentKind::from_raw(17), ComponentKind::Container);

    // Structs with an open enum field fall back to a default kind.
    let no_type: Channel = sonic_rs::from_str(r#"{"id":"5","name":"x"}"#).unwrap();
    assert_eq!(no_type.kind, ChannelKind::Text);
}

#[test]
fn resolved_data_parses_snowflake_map_keys() {
    let json = r#"{
      "id": "900",
      "application_id": "9000000000000004",
      "type": 2,
      "token": "tok",
      "version": 1,
      "guild_id": "9000000000000002",
      "channel_id": "9000000000000001",
      "member": {
        "user": { "id": "9000000000000003", "username": "demo", "global_name": "Demo" },
        "roles": ["9000000000000006"],
        "nick": "босс"
      },
      "app_permissions": "7718575921164023",
      "data": {
        "id": "42",
        "name": "clippy",
        "type": 1,
        "options": [
          {
            "name": "text",
            "type": 3,
            "value": "привет   мир"
          },
          {
            "name": "group",
            "type": 1,
            "options": [
              { "name": "target", "type": 6, "value": "9000000000000003" }
            ]
          }
        ],
        "resolved": {
          "users": {
            "9000000000000003": { "id": "9000000000000003", "username": "demo" }
          },
          "members": {
            "9000000000000003": { "roles": ["9000000000000006"], "nick": "босс" }
          },
          "roles": {
            "9000000000000006": { "id": "9000000000000006", "name": "demo_bot", "permissions": "8" }
          },
          "channels": {
            "9000000000000001": { "id": "9000000000000001", "type": 0, "name": "общий" }
          }
        }
      }
    }"#;

    let interaction: Interaction = sonic_rs::from_str(json).unwrap();
    assert_eq!(interaction.id, InteractionId::new(900));
    assert_eq!(interaction.kind, InteractionType::ApplicationCommand);
    assert_eq!(interaction.command_name(), Some("clippy"));
    assert_eq!(interaction.user_id(), Some(UserId::new(9000000000000003)));
    assert_eq!(interaction.user().unwrap().display_name(), "Demo");
    assert_eq!(
        interaction.channel_id(),
        Some(ChannelId::new(9000000000000001))
    );
    assert_eq!(interaction.guild_id, Some(GuildId::new(9000000000000002)));
    assert_eq!(
        interaction.member.as_ref().unwrap().display_name(),
        Some("босс")
    );
    assert_eq!(
        interaction.app_permissions,
        Some(Permissions::from_bits_retain(7718575921164023))
    );

    assert_eq!(interaction.string_option("text"), Some("привет   мир"));
    assert_eq!(
        interaction.option("text").unwrap().kind,
        CommandOptionType::String
    );
    // Nested subcommand options are found by name as well.
    assert_eq!(
        interaction.string_option("target"),
        Some("9000000000000003")
    );
    assert_eq!(interaction.integer_option("text"), None);
    assert_eq!(interaction.bool_option("text"), None);
    assert_eq!(
        interaction.subcommand().map(|o| o.name.as_str()),
        Some("group")
    );

    let resolved = interaction.resolved().expect("resolved data");
    let user = resolved.user(UserId::new(9000000000000003)).unwrap();
    assert_eq!(user.username, "demo");
    assert_eq!(
        resolved
            .member(UserId::new(9000000000000003))
            .unwrap()
            .nick
            .as_deref(),
        Some("босс")
    );
    let role = resolved.roles.get(&RoleId::new(9000000000000006)).unwrap();
    assert!(role.permissions.is_administrator());
    let channel = resolved
        .channels
        .get(&ChannelId::new(9000000000000001))
        .unwrap();
    assert_eq!(channel.name(), "общий");
}

#[test]
fn interaction_component_and_modal_helpers() {
    let component: Interaction = sonic_rs::from_str(
        r#"{
          "id": "1", "application_id": "2", "type": 3, "token": "t",
          "data": { "custom_id": "settings:toggle:passive", "component_type": 2 }
        }"#,
    )
    .unwrap();
    assert_eq!(component.kind, InteractionType::MessageComponent);
    assert_eq!(component.custom_id(), Some("settings:toggle:passive"));
    assert!(component.user().is_none());

    let modal: Interaction = sonic_rs::from_str(
        r#"{
          "id": "1", "application_id": "2", "type": 5, "token": "t",
          "data": {
            "custom_id": "modal:1",
            "components": [
              { "type": 1, "components": [
                { "type": 4, "custom_id": "text", "value": "привет   мир" }
              ] }
            ]
          }
        }"#,
    )
    .unwrap();
    assert_eq!(modal.kind, InteractionType::ModalSubmit);
    assert_eq!(
        modal.data.as_ref().unwrap().modal_value("text"),
        Some("привет   мир")
    );
    assert_eq!(modal.data.as_ref().unwrap().modal_value("missing"), None);
}

#[test]
fn message_payload_builder_serializes_cleanly() {
    let payload = MessagePayload::new()
        .content("**clippy::double_space** — лишний пробел")
        .embed(
            Embed::new()
                .title("clippy: 1 предупреждение")
                .description("Нашёл пару мелочей")
                .color(color::CLIPPY_AMBER)
                .field("clippy::double_space", "`привет  мир`", false)
                .footer("Clippy • lolka.app"),
        )
        .components(vec![Component::action_row(vec![
            Component::primary("settings:toggle:passive", "Пассивная проверка")
                .emoji(Emoji::unicode("🔧")),
            Component::link("https://lolka.app", "lolka.app"),
        ])])
        .ephemeral(true)
        .reply_to(MessageId::new(555))
        .allowed_mentions(AllowedMentions::none());
    payload.validate().expect("payload must be valid");

    let bytes = sonic_rs::to_vec(&payload).unwrap();
    let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(value["content"], "**clippy::double_space** — лишний пробел");
    assert_eq!(value["embeds"][0]["color"], 0xF59E0B);
    assert_eq!(
        value["embeds"][0]["fields"][0]["name"],
        "clippy::double_space"
    );
    assert_eq!(value["embeds"][0]["footer"]["text"], "Clippy • lolka.app");
    assert_eq!(value["flags"], 1 << 6);
    assert_eq!(value["message_reference"]["message_id"], "555");
    assert_eq!(value["message_reference"]["fail_if_not_exists"], false);
    assert_eq!(value["allowed_mentions"]["replied_user"], false);
    let row = &value["components"][0];
    assert_eq!(row["type"], 1);
    assert_eq!(row["components"][0]["type"], 2);
    assert_eq!(row["components"][0]["style"], 1);
    assert_eq!(row["components"][0]["custom_id"], "settings:toggle:passive");
    assert_eq!(row["components"][0]["emoji"]["name"], "🔧");
    assert_eq!(row["components"][1]["style"], 5);
    assert_eq!(row["components"][1]["url"], "https://lolka.app");
    assert!(row["components"][1].get("custom_id").is_none());

    // Empty fields are omitted.
    let plain = MessagePayload::text("pong");
    let value: serde_json::Value =
        serde_json::from_slice(&sonic_rs::to_vec(&plain).unwrap()).unwrap();
    assert_eq!(value.as_object().unwrap().len(), 1);
    assert_eq!(value["content"], "pong");
}

#[test]
fn payload_and_embed_validation() {
    assert_eq!(MessagePayload::new().validate(), Err(PayloadError::Empty));
    let too_long = MessagePayload::text("я".repeat(2001));
    assert!(matches!(
        too_long.validate(),
        Err(PayloadError::ContentTooLong {
            length: 2001,
            limit: 2000
        })
    ));
    // 2000 multi-byte characters are fine: the limit counts chars, not bytes.
    assert!(MessagePayload::text("я".repeat(2000)).validate().is_ok());

    // An embed with only a color is allowed by the validator.
    let plain_embed = Embed::new().color(0xFFFFFF);
    assert_eq!(plain_embed.validate(), Ok(()));

    let long_title = Embed::new().title("x".repeat(257));
    let error = long_title.validate().unwrap_err();
    assert_eq!(error.field, "title");
    assert_eq!((error.length, error.limit), (257, 256));
    let payload_error = MessagePayload::new()
        .embed(long_title)
        .validate()
        .unwrap_err();
    assert!(matches!(
        payload_error,
        PayloadError::Embed(EmbedValidationError { field: "title", .. })
    ));

    let mut too_many = MessagePayload::new();
    for index in 0..11 {
        too_many = too_many.embed(Embed::new().title(format!("t{index}")));
    }
    assert!(matches!(
        too_many.validate(),
        Err(PayloadError::TooManyEmbeds {
            count: 11,
            limit: 10
        })
    ));

    let huge = Embed::new()
        .description("d".repeat(4096))
        .field("a", "b".repeat(1024), false)
        .field("c", "e".repeat(1024), false);
    let payload = MessagePayload::new().embed(huge);
    assert!(matches!(
        payload.validate(),
        Err(PayloadError::EmbedsTooLong { .. })
    ));

    let valid = Embed::new()
        .title("ok")
        .description("desc")
        .field("name", "value", true)
        .footer("foot")
        .author("me")
        .image("https://example.com/a.png")
        .thumbnail("https://example.com/b.png")
        .url("https://example.com")
        .timestamp("2026-12-23T12:00:00Z");
    assert_eq!(valid.validate(), Ok(()));
}

#[test]
fn commands_build_validate_and_compare_definitions() {
    let ping = Command::chat_input("ping", "Проверить задержку бота");
    let clippy = Command::chat_input("clippy", "Проверить текст сообщения")
        .option(CommandOption::string("text", "Текст для проверки").required(true));
    let settings = Command::chat_input("settings", "Настройки Clippy в этом сервере")
        .option(CommandOption::boolean(
            "passive",
            "Пассивная проверка сообщений",
        ))
        .option(
            CommandOption::integer("cooldown", "Минимальный интервал в секундах")
                .min_int(0)
                .max_int(3600),
        )
        .default_member_permissions(Permissions::MANAGE_GUILD | Permissions::ADMINISTRATOR);

    ping.validate().unwrap();
    clippy.validate().unwrap();
    settings.validate().unwrap();

    assert!(matches!(
        Command::chat_input("BadName", "desc").validate(),
        Err(CommandValidationError::UppercaseName { .. })
    ));
    assert!(matches!(
        Command::chat_input("bad name", "desc").validate(),
        Err(CommandValidationError::InvalidName { .. })
    ));
    assert!(matches!(
        Command::chat_input("ok", "").validate(),
        Err(CommandValidationError::InvalidLength { .. })
    ));
    assert!(matches!(
        Command::chat_input("ok", "desc")
            .option(CommandOption::string("a", "first").required(true))
            .option(CommandOption::string("b", "second"))
            .option(CommandOption::string("c", "third").required(true))
            .validate(),
        Err(CommandValidationError::RequiredAfterOptional(_))
    ));
    assert!(matches!(
        Command::chat_input("ok", "desc")
            .option(CommandOption::subcommand("sub", "sub desc", vec![]).required(true))
            .validate(),
        Err(CommandValidationError::SubcommandRequired(_))
    ));

    // Definition ignores API-assigned fields.
    let mut remote = clippy.clone();
    remote.id = Some(CommandId::new(123));
    remote.application_id = Some(ApplicationId::new(456));
    remote.version = Some(Value::from(7u64));
    remote.nsfw = Some(false);
    assert_eq!(remote.definition(), clippy.definition());

    let mut changed = clippy.clone();
    changed.options[0].description = "Другое описание".into();
    assert_ne!(remote.definition(), changed.definition());

    // Serialized definition uses the expected JSON shape.
    let value: serde_json::Value =
        serde_json::from_slice(&sonic_rs::to_vec(&settings).unwrap()).unwrap();
    assert_eq!(value["name"], "settings");
    assert_eq!(value["type"], 1);
    assert_eq!(value["options"][1]["min_value"], 0);
    assert_eq!(value["options"][1]["max_value"], 3600);
    assert!(value["options"][0].get("required").is_none());

    let registry = CommandRegistry::new()
        .with(ping)
        .with(clippy)
        .with(settings);
    assert_eq!(registry.commands().len(), 3);
    assert!(registry.get("clippy").is_some());
    assert!(registry.get("nope").is_none());
}

#[test]
fn events_parse_from_dispatch() {
    let message = Event::from_dispatch("MESSAGE_CREATE", MESSAGE_CREATE.as_bytes()).unwrap();
    assert_eq!(message.name(), "MESSAGE_CREATE");
    assert!(matches!(message, Event::MessageCreate(_)));
    assert_eq!(message.as_message().unwrap().author.username, "demo");
    assert!(message.as_interaction().is_none());

    let guild = Event::from_dispatch("GUILD_CREATE", GUILD_CREATE).unwrap();
    assert_eq!(guild.name(), "GUILD_CREATE");
    assert!(matches!(guild, Event::GuildCreate(_)));

    let resumed = Event::from_dispatch("RESUMED", b"{}").unwrap();
    assert!(matches!(resumed, Event::Resumed));

    let typing =
        Event::from_dispatch("TYPING_START", br#"{"channel_id":"1","user_id":"2"}"#).unwrap();
    match &typing {
        Event::Raw { name, data } => {
            assert_eq!(name, "TYPING_START");
            assert_eq!(data["channel_id"].as_str(), Some("1"));
        }
        other => panic!("expected raw event, got {other:?}"),
    }
    assert_eq!(typing.name(), "TYPING_START");

    let bulk = Event::from_dispatch(
        "MESSAGE_DELETE_BULK",
        br#"{"ids":["1","2"],"channel_id":"3","guild_id":"4"}"#,
    )
    .unwrap();
    match bulk {
        Event::MessageDeleteBulk(event) => {
            assert_eq!(event.ids, vec![MessageId::new(1), MessageId::new(2)]);
            assert_eq!(event.channel_id, ChannelId::new(3));
        }
        other => panic!("unexpected {other:?}"),
    }

    assert!(Event::from_dispatch("MESSAGE_CREATE", b"not json").is_err());
    // Missing required field is an error for typed events.
    assert!(Event::from_dispatch("MESSAGE_CREATE", b"{}").is_err());
}

#[test]
#[cfg(feature = "cache")]
fn cache_tracks_guild_lifecycle() {
    let cache = Cache::new();
    let reader = cache.clone();
    assert_eq!(cache.user(), None);
    assert_eq!(cache.latency(), None);

    let ready: Ready = sonic_rs::from_str(
        r#"{
          "v": 10,
          "user": { "id": "9000000000000000", "username": "demo_bot", "bot": true, "discriminator": "0000" },
          "application": { "id": "9000000000000004", "flags": 0 },
          "guilds": [ { "id": "9000000000000002", "unavailable": true } ],
          "session_id": "bot-conn-1",
          "resume_gateway_url": "wss://lolka.app/ws/bot",
          "shard": [0, 1]
        }"#,
    )
    .unwrap();
    assert_eq!(
        ready.application_id(),
        Some(ApplicationId::new(9000000000000004))
    );
    assert_eq!(ready.session_id, "bot-conn-1");
    assert_eq!(ready.shard, Some([0, 1]));
    cache.update(&Event::Ready(Box::new(ready)));

    // Clones share state.
    assert_eq!(reader.user_id(), Some(UserId::new(9000000000000000)));
    assert_eq!(
        cache.application_id(),
        Some(ApplicationId::new(9000000000000004))
    );
    assert!(cache.is_bot(UserId::new(9000000000000000)));
    assert!(!cache.is_bot(UserId::new(9000000000000003)));
    assert_eq!(cache.guild_count(), 1);
    let placeholder = cache.guild(GuildId::new(9000000000000002)).unwrap();
    assert_eq!(placeholder.unavailable, Some(true));
    assert!(placeholder.channels.is_empty());

    let guild: Guild = sonic_rs::from_slice(GUILD_CREATE).unwrap();
    let guild_id = guild.id;
    let guild_role_count = guild.roles.len();
    cache.update(&Event::GuildCreate(Box::new(guild)));
    let cached = cache.guild(guild_id).unwrap();
    assert_eq!(cached.unavailable, Some(false));
    assert_eq!(cache.guild_channels(guild_id).len(), 5);
    assert_eq!(cache.channels().len(), 5);
    assert_eq!(cache.guild_members(guild_id).len(), 2);
    assert_eq!(cache.guild_roles(guild_id).len(), guild_role_count);
    assert!(cache.guild_members(GuildId::new(9)).is_empty());
    assert!(cache.guild_roles(GuildId::new(9)).is_empty());
    assert_eq!(
        cache
            .member(guild_id, UserId::new(9000000000000003))
            .unwrap()
            .display_name(),
        Some("demo-user")
    );
    assert_eq!(
        cache
            .role(guild_id, RoleId::new(9000000000000006))
            .unwrap()
            .name,
        "demo_bot"
    );

    // Member permissions: owner gets everything, @everyone bits otherwise.
    assert_eq!(
        cache.member_permissions(guild_id, UserId::new(9000000000000003)),
        Some(Permissions::ALL)
    );
    let bot_permissions = cache
        .member_permissions(guild_id, UserId::new(9000000000000000))
        .unwrap();
    assert!(!bot_permissions.is_administrator());
    assert!(bot_permissions.contains(Permissions::SEND_MESSAGES));
    assert_eq!(cache.member_permissions(guild_id, UserId::new(1)), None);
    assert_eq!(
        cache.member_permissions(GuildId::new(9), UserId::new(1)),
        None
    );

    // Channel create/update/delete.
    let channel_json = r#"{"id":"777","guild_id":"9000000000000002","type":0,"name":"новый"}"#;
    let channel: Channel = sonic_rs::from_str(channel_json).unwrap();
    cache.update(&Event::ChannelCreate(Box::new(channel.clone())));
    assert_eq!(cache.channel(ChannelId::new(777)).unwrap().name(), "новый");
    assert_eq!(cache.guild_channels(guild_id).len(), 6);
    let mut renamed = channel.clone();
    renamed.name = Some("переименован".into());
    cache.update(&Event::ChannelUpdate(Box::new(renamed)));
    assert_eq!(
        cache.channel(ChannelId::new(777)).unwrap().name(),
        "переименован"
    );
    assert_eq!(cache.guild(guild_id).unwrap().channels.len(), 6);
    cache.update(&Event::ChannelDelete(Box::new(channel)));
    assert!(cache.channel(ChannelId::new(777)).is_none());
    assert_eq!(cache.guild_channels(guild_id).len(), 5);

    // Roles.
    let role_event: RoleEvent = sonic_rs::from_str(
        r#"{"guild_id":"9000000000000002","role":{"id":"888","name":"Модератор","permissions":"8192","color":255}}"#,
    )
    .unwrap();
    cache.update(&Event::GuildRoleCreate(role_event.clone()));
    assert_eq!(
        cache.role(guild_id, RoleId::new(888)).unwrap().name,
        "Модератор"
    );
    let mut updated = role_event.clone();
    updated.role.name = "Модераторы".into();
    cache.update(&Event::GuildRoleUpdate(updated));
    assert_eq!(
        cache.role(guild_id, RoleId::new(888)).unwrap().name,
        "Модераторы"
    );
    cache.update(&Event::GuildRoleDelete(RoleDeleteEvent {
        guild_id,
        role_id: RoleId::new(888),
    }));
    assert!(cache.role(guild_id, RoleId::new(888)).is_none());

    // Members.
    let new_member: Member = sonic_rs::from_str(
        r#"{"guild_id":"9000000000000002","user":{"id":"555","username":"гость"},"roles":[],"deaf":false,"mute":false}"#,
    )
    .unwrap();
    cache.update(&Event::GuildMemberAdd(Box::new(new_member.clone())));
    assert_eq!(cache.guild_members(guild_id).len(), 3);
    assert_eq!(
        cache
            .member(guild_id, UserId::new(555))
            .unwrap()
            .display_name(),
        Some("гость")
    );
    let mut renamed_member = new_member.clone();
    renamed_member.nick = Some("Гость".into());
    cache.update(&Event::GuildMemberUpdate(Box::new(renamed_member)));
    // Nickname updates keep the user object.
    assert_eq!(
        cache
            .member(guild_id, UserId::new(555))
            .unwrap()
            .display_name(),
        Some("Гость")
    );
    cache.update(&Event::GuildMemberRemove(MemberRemoveEvent {
        guild_id,
        user: User {
            id: UserId::new(555),
            username: "гость".into(),
            ..User::default()
        },
    }));
    assert!(cache.member(guild_id, UserId::new(555)).is_none());
    assert_eq!(cache.guild_members(guild_id).len(), 2);

    // Latency.
    cache.set_latency(42);
    assert_eq!(reader.latency(), Some(42));

    // Guild update keeps members and channels if partial.
    let partial_update: Guild =
        sonic_rs::from_str(r#"{"id":"9000000000000002","name":"Clippy 2","unavailable":false}"#)
            .unwrap();
    cache.update(&Event::GuildUpdate(Box::new(partial_update)));
    let updated = cache.guild(guild_id).unwrap();
    assert_eq!(updated.name, "Clippy 2");
    assert_eq!(updated.channels.len(), 5);
    assert_eq!(updated.members.len(), 2);

    // Temporary outage keeps the guild marked as unavailable.
    cache.update(&Event::GuildDelete(GuildDeleteEvent {
        id: guild_id,
        unavailable: Some(true),
    }));
    assert_eq!(cache.guild(guild_id).unwrap().unavailable, Some(true));
    assert_eq!(cache.guild_count(), 1);

    // A real delete removes the guild and its channels.
    cache.update(&Event::GuildDelete(GuildDeleteEvent {
        id: guild_id,
        unavailable: None,
    }));
    assert_eq!(cache.guild_count(), 0);
    assert_eq!(cache.channels().len(), 0);
    assert!(cache.guild_members(guild_id).is_empty());
    assert!(cache.guild_roles(guild_id).is_empty());

    // USER_UPDATE only applies to the bot itself.
    cache.update(&Event::UserUpdate(Box::new(User {
        id: UserId::new(1),
        username: "stranger".into(),
        ..User::default()
    })));
    assert_eq!(cache.user().unwrap().username, "demo_bot");
    cache.update(&Event::UserUpdate(Box::new(User {
        id: UserId::new(9000000000000000),
        username: "demo_bot_v2".into(),
        ..User::default()
    })));
    assert_eq!(cache.user().unwrap().username, "demo_bot_v2");
}

#[test]
fn ids_emojis_and_misc_helpers() {
    let id: UserId = "9000000000000003".parse().unwrap();
    assert_eq!(id, UserId::new(9000000000000003));
    assert_eq!(id.to_string(), "9000000000000003");
    assert_eq!(id.as_u64(), 9000000000000003);
    assert!("abc".parse::<UserId>().is_err());
    assert_eq!(
        serde_json::from_str::<UserId>("\"42\"").unwrap(),
        UserId::new(42)
    );
    assert_eq!(
        serde_json::from_str::<UserId>("42").unwrap(),
        UserId::new(42)
    );
    assert_eq!(serde_json::to_string(&UserId::new(42)).unwrap(), "\"42\"");

    let generic = GenericId::new(5);
    let channel = ChannelId::new(5);
    // Different marker types are distinct types, but compare through values.
    assert_eq!(generic.get(), channel.get());

    let emoji = Emoji::custom("pepe", EmojiId::new(7), false);
    assert_eq!(emoji.api_name(), "pepe:7");
    assert_eq!(emoji.mention(), "<:pepe:7>");
    let animated = Emoji::custom("party", EmojiId::new(8), true);
    assert_eq!(animated.api_name(), "a:party:8");
    assert_eq!(animated.mention(), "<a:party:8>");
    assert_eq!(Emoji::unicode("🔥").api_name(), "🔥");

    let app: Application = sonic_rs::from_str(
        r#"{"id":"9000000000000004","name":"Clippy","install_params":{"permissions":"0","scopes":["bot","applications.commands"]}}"#,
    )
    .unwrap();
    assert_eq!(app.invite_url(0), "https://lolka.app/oauth2/authorize?client_id=9000000000000004&permissions=0&scope=bot+applications.commands");
    assert_eq!(app.install_params.as_ref().unwrap().scopes.len(), 2);

    let partial: PartialGuild = sonic_rs::from_str(
        r#"{"id":"9000000000000002","name":"Clippy","icon":null,"owner":false,"permissions":"7718575921164023","features":["COMMUNITY"],"approximate_member_count":2,"approximate_presence_count":1}"#,
    )
    .unwrap();
    assert_eq!(partial.permissions.bits(), 7718575921164023);
    assert_eq!(partial.approximate_member_count, Some(2));

    let gateway: GatewayBot = sonic_rs::from_str(
        r#"{"url":"wss://lolka.app/ws/bot","shards":1,"session_start_limit":{"total":1000,"remaining":1000,"reset_after":86400000,"max_concurrency":1}}"#,
    )
    .unwrap();
    assert_eq!(gateway.url, "wss://lolka.app/ws/bot");
    assert_eq!(gateway.shards, 1);
    assert_eq!(gateway.session_start_limit.max_concurrency, 1);

    // Response wrapper helpers used by raw endpoints.
    let note = ErrorDetail {
        code: Some("X".into()),
        message: Some("msg".into()),
    };
    assert_eq!(
        serde_json::to_string(&note).unwrap(),
        r#"{"code":"X","message":"msg"}"#
    );
}
