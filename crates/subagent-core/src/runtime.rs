//! Application service container shared by the desktop shell and background workers.

use crate::{
    lead_ai::{LeadAiError, LeadAiService},
    provider::{ModelInfo, ProviderConfig},
    provider_runtime::{CredentialError, CredentialStore, OsCredentialStore, ChatResponse},
    storage::{AppDatabase, ProjectRecord, SessionRecord, StorageError},
};
use std::{path::Path, sync::Arc};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error("database initialization failed: {0}")]
    Storage(#[from] StorageError),
    #[error("credential vault operation failed: {0}")]
    Credential(#[from] CredentialError),
    #[error("Lead AI initialization failed: {0}")]
    LeadAiInit(String),
    #[error("Lead AI operation failed: {0}")]
    LeadAi(#[from] LeadAiError),
}

pub struct AppRuntime {
    database: Arc<AppDatabase>,
    credentials: Arc<OsCredentialStore>,
    lead_ai: LeadAiService,
}

impl AppRuntime {
    pub fn open(database_path: impl AsRef<Path>) -> Result<Self, RuntimeError> {
        let database = Arc::new(AppDatabase::open(database_path)?);
        let credentials = Arc::new(OsCredentialStore);
        let lead_ai = LeadAiService::new(database.clone(), credentials.clone())
            .map_err(|error| RuntimeError::LeadAiInit(error.to_string()))?;
        Ok(Self { database, credentials, lead_ai })
    }

    pub fn database(&self) -> &Arc<AppDatabase> {
        &self.database
    }

    /// Store the secret in the OS vault first, then persist only its opaque
    /// reference. If persistence fails, the newly stored secret is rolled back.
    pub fn add_provider(
        &self,
        provider: &ProviderConfig,
        api_key: &str,
    ) -> Result<(), RuntimeError> {
        if api_key.trim().is_empty() {
            return Err(RuntimeError::Credential(CredentialError::InvalidReference));
        }
        self.credentials.set_secret(&provider.credential_ref, api_key)?;
        if let Err(error) = self.database.save_provider(provider) {
            let _ = self.credentials.delete_secret(&provider.credential_ref);
            return Err(RuntimeError::Storage(error));
        }
        Ok(())
    }

    pub fn add_model(&self, model: &ModelInfo) -> Result<(), RuntimeError> {
        self.database.save_model(model)?;
        Ok(())
    }

    pub fn providers(&self) -> Result<Vec<ProviderConfig>, RuntimeError> {
        Ok(self.database.providers()?)
    }

    pub fn models(&self, provider_id: &str) -> Result<Vec<ModelInfo>, RuntimeError> {
        Ok(self.database.models(provider_id)?)
    }

    pub fn create_project(&self, project: &ProjectRecord) -> Result<(), RuntimeError> {
        self.database.save_project(project)?;
        Ok(())
    }

    pub fn create_session(&self, session: &SessionRecord) -> Result<(), RuntimeError> {
        self.database.save_session(session)?;
        Ok(())
    }

    pub async fn send_message(
        &self,
        session_id: &str,
        provider_id: &str,
        model_id: &str,
        text: &str,
        system_prompt: Option<&str>,
    ) -> Result<ChatResponse, RuntimeError> {
        Ok(self.lead_ai.send_message(
            session_id, provider_id, model_id, text, system_prompt,
        ).await?)
    }
}
