//! Lolka WebSocket client and dispatcher
#![forbid(unsafe_code)]
pub use lolka_cache::{cache, Cache};
pub use lolka_http::{rest, Rest};
pub use lolka_model::*;
pub mod client;
pub mod gateway;
pub mod handler;
pub use async_trait::async_trait;
pub use client::{
    Client, ClientBuilder, Context, DispatchMode, DispatchOptions, GatewayMetrics, Overflow,
};
pub use gateway::{GatewayConfig, SessionState};
pub use handler::EventHandler;
