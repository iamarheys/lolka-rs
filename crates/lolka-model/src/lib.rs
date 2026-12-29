//! Typed Lolka API models, events and identifiers
#![forbid(unsafe_code)]
pub mod error;
pub mod event;
pub mod id;
pub mod intents;
pub mod model;
pub mod permissions;
pub use error::{ApiError, Error, Result};
pub use event::Event;
pub use id::*;
pub use intents::Intents;
pub use model::*;
pub use permissions::Permissions;
