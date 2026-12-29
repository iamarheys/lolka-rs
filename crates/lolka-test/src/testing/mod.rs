//! Local, scripted transports for tests. Never uses the production API.
mod servers;
use crate::{Cache, Context, EventHandler, Message, Rest};
pub use servers::*;
/// Exercise a real handler against a loopback HTTP server.
pub struct MockClient<H> {
    handler: H,
    ctx: Context,
    /// Recorded HTTP traffic.
    pub server: MockHttpServer,
}
impl<H: EventHandler> MockClient<H> {
    /// Supply one scripted response per expected request.
    pub async fn new(handler: H, responses: Vec<MockResponse>) -> Self {
        let server = MockHttpServer::start(responses).await;
        let rest = Rest::builder("mock")
            .base_url(server.base_url())
            .max_retries(0)
            .max_rate_limit_retries(0)
            .build()
            .expect("local REST client");
        Self {
            handler,
            ctx: Context::new(rest, Cache::new()),
            server,
        }
    }
    /// Context for seeding the cache and inspecting REST counters.
    pub fn context(&self) -> &Context {
        &self.ctx
    }
    /// Invoke message_create directly.
    pub async fn dispatch_message(&self, m: &Message) {
        self.handler.message_create(&self.ctx, m).await
    }
    /// Invoke interaction_create directly.
    pub async fn dispatch_interaction(&self, i: &crate::Interaction) {
        self.handler.interaction_create(&self.ctx, i).await
    }
    /// Assert the last message or interaction response text.
    pub fn assert_reply(&self, text: &str) {
        let json = self.server.requests().last().expect("no requests").json();
        assert_eq!(
            json.pointer("/data/content")
                .or_else(|| json.get("content"))
                .and_then(|v| v.as_str()),
            Some(text)
        );
    }
}
