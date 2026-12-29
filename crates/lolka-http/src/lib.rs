//! Lolka REST transport, rate limits and pagination
#![forbid(unsafe_code)]
pub use lolka_model::*;
pub mod rest;
pub use rest::*;
#[async_trait::async_trait]
impl InteractionTransport for Rest {
    async fn create_interaction_response(
        &self,
        id: InteractionId,
        token: &str,
        response: &InteractionResponse,
    ) -> Result<()> {
        Rest::create_interaction_response(self, id, token, response).await
    }
    async fn create_followup_message(
        &self,
        id: ApplicationId,
        token: &str,
        payload: &MessagePayload,
    ) -> Result<Message> {
        Rest::create_followup_message(self, id, token, payload).await
    }
    async fn edit_original_interaction_response(
        &self,
        id: ApplicationId,
        token: &str,
        payload: &MessagePayload,
    ) -> Result<Message> {
        Rest::edit_original_interaction_response(self, id, token, payload).await
    }
    async fn delete_original_interaction_response(
        &self,
        id: ApplicationId,
        token: &str,
    ) -> Result<()> {
        Rest::delete_original_interaction_response(self, id, token).await
    }
}
