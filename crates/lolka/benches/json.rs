//! JSON micro-benchmarks: sonic-rs (SIMD) vs serde_json.
//!
//! Run with: `cargo bench -p lolka --bench json`

use criterion::{black_box, criterion_group, criterion_main, Criterion, Throughput};
use lolka::{Component, Embed, Guild, MessagePayload};
use serde::Deserialize;
use sonic_rs::LazyValue;

const GUILD_JSON: &[u8] = include_bytes!("fixtures/guild_create.json");

const MESSAGE_JSON: &str = r#"{
  "id": "9000000000000000",
  "channel_id": "9000000000000001",
  "guild_id": "9000000000000002",
  "author": {
    "id": "9000000000000003",
    "username": "demo",
    "discriminator": "0000",
    "global_name": "Demo",
    "avatar": null,
    "bot": false,
    "system": false,
    "flags": 0,
    "public_flags": 0
  },
  "content": "привет   мир!! как дела?",
  "timestamp": "2026-12-23T12:00:00.000Z",
  "edited_timestamp": null,
  "tts": false,
  "mention_everyone": false,
  "mentions": [],
  "mention_roles": [],
  "attachments": [],
  "embeds": [],
  "pinned": false,
  "type": 0,
  "flags": 0,
  "components": []
}"#;

#[derive(Deserialize)]
struct Envelope<'a> {
    op: u8,
    #[serde(default)]
    s: Option<u64>,
    #[serde(default)]
    t: Option<&'a str>,
    #[serde(default)]
    d: Option<LazyValue<'a>>,
}

fn payload() -> MessagePayload {
    MessagePayload::new()
        .content("**clippy::double_space** — лишний пробел в строке 1")
        .embed(
            Embed::new()
                .title("clippy: 1 предупреждение")
                .description("Нашёл пару мелочей в вашем сообщении — поправьте, и будет чисто.")
                .color(0xF59E0B)
                .field(
                    "clippy::double_space",
                    "Двойной пробел: `привет  мир`",
                    false,
                )
                .field(
                    "clippy::repeated_punct",
                    "Повтор пунктуации: `мир!!`",
                    false,
                )
                .footer("Clippy • lolka.app"),
        )
        .components(vec![Component::action_row(vec![Component::primary(
            "clippy:fix",
            "Исправить",
        )])])
}

fn bench_parse_guild(c: &mut Criterion) {
    let mut group = c.benchmark_group("guild_create");
    group.throughput(Throughput::Bytes(GUILD_JSON.len() as u64));
    group.bench_function("sonic_rs/typed", |b| {
        b.iter(|| {
            let guild: Guild = sonic_rs::from_slice(black_box(GUILD_JSON)).unwrap();
            black_box(guild.id)
        })
    });
    group.bench_function("sonic_rs/typed_unchecked", |b| {
        b.iter(|| {
            let guild: Guild =
                unsafe { sonic_rs::from_slice_unchecked(black_box(GUILD_JSON)) }.unwrap();
            black_box(guild.id)
        })
    });
    group.bench_function("serde_json/typed", |b| {
        b.iter(|| {
            let guild: Guild = serde_json::from_slice(black_box(GUILD_JSON)).unwrap();
            black_box(guild.id)
        })
    });
    group.finish();
}

fn bench_parse_message(c: &mut Criterion) {
    let json = MESSAGE_JSON.as_bytes();
    let mut group = c.benchmark_group("message_create");
    group.throughput(Throughput::Bytes(json.len() as u64));
    group.bench_function("sonic_rs/typed", |b| {
        b.iter(|| {
            let message: lolka::Message = sonic_rs::from_slice(black_box(json)).unwrap();
            black_box(message.id)
        })
    });
    group.bench_function("serde_json/typed", |b| {
        b.iter(|| {
            let message: lolka::Message = serde_json::from_slice(black_box(json)).unwrap();
            black_box(message.id)
        })
    });
    group.finish();
}

fn bench_serialize(c: &mut Criterion) {
    let payload = payload();
    let mut group = c.benchmark_group("message_payload_serialize");
    let sonic_len = sonic_rs::to_vec(&payload).unwrap().len();
    group.throughput(Throughput::Bytes(sonic_len as u64));
    group.bench_function("sonic_rs", |b| {
        b.iter(|| {
            let bytes = sonic_rs::to_vec(black_box(&payload)).unwrap();
            black_box(bytes.len())
        })
    });
    group.bench_function("serde_json", |b| {
        b.iter(|| {
            let bytes = serde_json::to_vec(black_box(&payload)).unwrap();
            black_box(bytes.len())
        })
    });
    group.finish();
}

fn bench_gateway_envelope(c: &mut Criterion) {
    let frame = format!(r#"{{"op":0,"s":42,"t":"MESSAGE_CREATE","d":{MESSAGE_JSON}}}"#);
    let frame = frame.as_bytes();
    let mut group = c.benchmark_group("gateway_envelope");
    group.throughput(Throughput::Bytes(frame.len() as u64));
    group.bench_function("sonic_rs/lazy_envelope", |b| {
        b.iter(|| {
            let envelope: Envelope = sonic_rs::from_slice(black_box(frame)).unwrap();
            let raw = envelope.d.unwrap().as_raw_str().as_bytes().to_vec();
            let message: lolka::Message = sonic_rs::from_slice(&raw).unwrap();
            black_box((envelope.op, envelope.s, envelope.t, message.id))
        })
    });
    group.bench_function("serde_json/value_then_typed", |b| {
        b.iter(|| {
            let value: serde_json::Value = serde_json::from_slice(black_box(frame)).unwrap();
            let op = value["op"].as_u64().unwrap() as u8;
            let s = value["s"].as_u64();
            let t = value["t"].as_str().map(str::to_owned);
            let message: lolka::Message = serde_json::from_value(value["d"].clone()).unwrap();
            black_box((op, s, t, message.id))
        })
    });
    group.finish();
}

criterion_group!(
    benches,
    bench_parse_guild,
    bench_parse_message,
    bench_serialize,
    bench_gateway_envelope
);
criterion_main!(benches);
