//! Lead AI chat service joining persisted sessions to real provider calls.

use crate::{
    provider_runtime::{ChatMessage, ChatRequest, ChatRole, ChatResponse, CredentialStore, ProviderCallError, ProviderClient},
    storage::{AppDatabase, StorageError, StoredChatMessage},
};
use std::sync::Arc;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum LeadAiError {
    #[error("storage operation failed: {0}")]
    Storage(#[from] StorageError),
    #[error("provider request failed: {0}")]
    Provider(#[from] ProviderCallError),
    #[error("provider id is not configured")]
    UnknownProvider,
    #[error("session id does not exist")]
    UnknownSession,
    #[error("message cannot be empty")]
    EmptyMessage,
    #[error("stored conversation contains an unsupported role")]
    InvalidHistory,
}

pub struct LeadAiService {
    database: Arc<AppDatabase>,
    provider_client: ProviderClient,
}

impl LeadAiService {
    pub fn new(
        database: Arc<AppDatabase>,
        credentials: Arc<dyn CredentialStore>,
    ) -> Result<Self, ProviderCallError> {
        Ok(Self {
            database,
            provider_client: ProviderClient::new(credentials)?,
        })
    }

    /// Persists the user turn, calls the selected provider, then persists the
    /// assistant response. Provider failures are returned to the caller and
    /// are never presented as successful AI output.
    pub async fn send_message(
        &self,
        session_id: &str,
        provider_id: &str,
        model_id: &str,
        user_text: &str,
        system_prompt: Option<&str>,
    ) -> Result<ChatResponse, LeadAiError> {
        let user_text = user_text.trim();
        if user_text.is_empty() {
            return Err(LeadAiError::EmptyMessage);
        }

        let session_exists = self.database.sessions_for_message_check(session_id)?;
        if !session_exists {
            return Err(LeadAiError::UnknownSession);
        }

        let provider = self.database.providers()?.into_iter()
            .find(|provider| provider.id == provider_id && provider.enabled)
            .ok_or(LeadAiError::UnknownProvider)?;

        let mut messages = Vec::new();
        if let Some(prompt) = system_prompt.filter(|prompt| !prompt.trim().is_empty()) {
            messages.push(ChatMessage { role: ChatRole::System, content: prompt.to_owned() });
        }
        for stored in self.database.messages(session_id)? {
            let role = match stored.role.as_str() {
                "user" => ChatRole::User,
                "assistant" => ChatRole::Assistant,
                "system" => ChatRole::System,
                _ => return Err(LeadAiError::InvalidHistory),
            };
            messages.push(ChatMessage { role, content: stored.content });
        }
        messages.push(ChatMessage { role: ChatRole::User, content: user_text.to_owned() });

        self.database.append_message(&StoredChatMessage::new(session_id, "user", user_text))?;

        let response = self.provider_client.chat(&provider, &ChatRequest {
            model: model_id.to_owned(),
            messages,
            max_output_tokens: Some(4096),
            temperature: None,
        }).await?;

        self.database.append_message(&StoredChatMessage::new(
            session_id, "assistant", response.text.clone(),
        ))?;
        Ok(response)
    }
}
