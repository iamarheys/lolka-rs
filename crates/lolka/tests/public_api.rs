//! Compile-time compatibility checks for the 0.2.x facade.
use lolka::prelude::*;
fn shared<T: Send + Sync + Clone + 'static>() {}
#[test]
fn model_contract() {
    let id: lolka::id::UserId = UserId::new(1);
    let _: lolka::model::MessagePayload = MessagePayload::text(id.to_string());
    shared::<Event>();
}
#[cfg(feature = "gateway")]
#[test]
fn gateway_contract() {
    shared::<Client>();
    shared::<Rest>();
    shared::<Context>();
    shared::<Cache>();
    let _: fn(String) -> lolka::ClientBuilder = Client::builder;
    let _: fn(&Client) -> &Rest = Client::rest;
    let _: fn(&Context) -> &Cache = Context::cache;
    let _: fn(&Rest) -> (u64, u64) = Rest::metrics;
}
#[cfg(feature = "framework")]
#[test]
fn framework_contract() {
    shared::<CommandContext>();
    let _: fn(Framework, Route) -> Framework = Framework::route;
    let _: fn(&Framework) -> Result<Vec<Command>> = Framework::definitions;
}
