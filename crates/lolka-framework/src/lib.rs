//! Command routing and middleware for Lolka
#![forbid(unsafe_code)]
pub use lolka_gateway::*;
pub use lolka_macros::command;
pub mod framework;
pub use framework::*;
pub mod argument;
pub use argument::{Argument, Mentionable};
