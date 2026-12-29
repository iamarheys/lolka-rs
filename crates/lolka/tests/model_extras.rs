//! Tests for small ergonomic additions to message models.

use lolka::prelude::*;

#[test]
fn payload_nonce_and_message_flags_are_ergonomic() {
    let payload = MessagePayload::text("dedup")
        .nonce("request-42")
        .ephemeral(true);
    let encoded: serde_json::Value =
        serde_json::from_slice(&sonic_rs::to_vec(&payload).unwrap()).unwrap();
    assert_eq!(encoded["nonce"], "request-42");
    assert_eq!(encoded["flags"], 64);

    let numeric = MessagePayload::text("dedup").nonce(42u64);
    let encoded: serde_json::Value =
        serde_json::from_slice(&sonic_rs::to_vec(&numeric).unwrap()).unwrap();
    assert_eq!(encoded["nonce"], 42);

    let mut message: Message =
        sonic_rs::from_str(r#"{"id":"1","channel_id":"2","flags":68,"content":"hi"}"#).unwrap();
    assert!(message.has_flag(lolka::model::flags::EPHEMERAL));
    assert!(message.has_flag(lolka::model::flags::SUPPRESS_EMBEDS));
    assert!(message.is_ephemeral());
    assert!(!message.has_flag(lolka::model::flags::IS_VOICE_MESSAGE));
    message.flags = None;
    assert!(!message.is_ephemeral());
    assert!(!message.has_flag(lolka::model::flags::SUPPRESS_EMBEDS));
}
