//! # Lolka Bot API v10
//!
//! A fast, flexible and ergonomic asynchronous Rust client for the
//! [Lolka](https://lolka.app) Bot API v10 and its WebSocket Gateway.
//!
//! ## Features
//!
//! - **Fast**: SIMD-accelerated JSON via [`sonic_rs`], typed allocation-free
//!   snowflakes ([`Id<T>`]), zero-copy Gateway envelope parsing, HTTP/2
//!   connection pooling and a lean event dispatch path.
//! - **Flexible**: strongly typed models for the common objects, open enums
//!   with an `Unknown(raw)` variant, a raw `sonic_rs::Value` escape hatch and
//!   generic [`MessagePayload`]/[`Embed`]/[`Component`] builders.
//! - **Ergonomic**: a single [`EventHandler`] trait with default no-op methods,
//!   typed slash-command builders with an idempotent synchronizer, and an
//!   in-memory [`Cache`] updated automatically from Gateway events. Cursor
//!   pagination helpers collect message history, guild members, reactions and
//!   guilds across pages; message payload builders support deduplication nonces.
//!
//! ## Quick start
//!
//! ```no_run
//! # #[cfg(feature="gateway")]
//! # mod demo {
//! use lolka::{Client, Context, EventHandler, Intents, Message, MessagePayload};
//!
//! struct MyBot;
//!
//! #[lolka::async_trait]
//! impl EventHandler for MyBot {
//!     async fn message_create(&self, ctx: &Context, message: &Message) {
//!         if message.content == "!ping" {
//!             let _ = ctx
//!                 .rest()
//!                 .create_message(message.channel_id, &MessagePayload::text("pong!"))
//!                 .await;
//!         }
//!     }
//! }
//!
//! # async fn run() -> lolka::Result<()> {
//! let token = std::env::var("LOLKA_TOKEN").expect("LOLKA_TOKEN must be set");
//! let client = Client::builder(token)
//!     .intents(Intents::GUILDS | Intents::GUILD_MESSAGES | Intents::MESSAGE_CONTENT)
//!     .handler(MyBot)
//!     .build()?;
//! client.run().await?;
//! # Ok(())
//! # }
//! # }
//! ```
//!
//! ## Feature flags
//!
//! Defaults: gateway + framework. Use rest alone for HTTP clients.

#![cfg_attr(feature = "framework", doc = include_str!("../README.md"))]
#![warn(missing_docs)]
#![forbid(unsafe_code)]

#[cfg(feature = "cache")]
pub mod cache;
#[cfg(feature = "gateway")]
pub mod client;
pub mod error;
pub mod event;
#[cfg(feature = "gateway")]
pub mod gateway;
#[cfg(feature = "gateway")]
pub mod handler;
pub mod id;
pub mod intents;
pub mod model;
pub mod permissions;
#[cfg(feature = "rest")]
pub mod rest;

#[cfg(feature = "gateway")]
pub use async_trait::async_trait;

#[cfg(feature = "cache")]
pub use cache::{Cache, CacheLimits};
#[cfg(feature = "gateway")]
pub use client::{
    Client, ClientBuilder, Context, DispatchMode, DispatchOptions, GatewayMetrics, Overflow,
};
pub use error::{ApiError, Error, Result};
pub use event::Event;
#[cfg(feature = "gateway")]
pub use gateway::{GatewayConfig, SessionState};
#[cfg(feature = "gateway")]
pub use handler::EventHandler;
pub use id::*;
pub use intents::Intents;
pub use model::*;
pub use permissions::Permissions;
#[cfg(feature = "rest")]
pub use rest::{Rest, RestBuilder, RetryPolicy, API_VERSION, DEFAULT_API_BASE};

/// Everything a handler usually needs, in one import.
pub mod prelude {
    #[cfg(feature = "cache")]
    pub use crate::cache::Cache;
    #[cfg(feature = "gateway")]
    pub use crate::client::{Client, Context};
    pub use crate::error::{ApiError, Error, Result};
    pub use crate::event::Event;
    #[cfg(feature = "gateway")]
    pub use crate::handler::EventHandler;
    pub use crate::id::*;
    pub use crate::intents::Intents;
    pub use crate::model::*;
    pub use crate::permissions::Permissions;
    #[cfg(feature = "rest")]
    pub use crate::rest::Rest;
    #[cfg(feature = "framework")]
    pub use crate::{command, CommandContext, Framework, Route, Scope};
    #[cfg(feature = "gateway")]
    pub use async_trait::async_trait;
}

#[cfg(feature = "framework")]
pub mod framework;
#[cfg(feature = "framework")]
pub use framework::{CommandContext, Framework, Route, Scope};
#[cfg(feature = "framework")]
pub use lolka_macros::command;

#[cfg(feature = "test-utils")]
pub mod testing;
