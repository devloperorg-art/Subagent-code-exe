use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

/// Provider families supported by the adapter layer. Custom endpoints use the
/// OpenAI-compatible protocol unless a dedicated adapter is added.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    OpenAi,
    Gemini,
    Anthropic,
    OpenRouter,
    OpenAiCompatible,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    pub id: String,
    pub name: String,
    pub kind: ProviderKind,
    pub base_url: String,
    /// Opaque OS credential-store reference. Never store a raw API key here.
    pub credential_ref: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelInfo {
    pub id: String,
    pub provider_id: String,
    pub display_name: String,
    pub context_window: Option<u32>,
    pub supports_tools: bool,
    pub supports_streaming: bool,
    pub input_modalities: Vec<String>,
    pub cost_input_per_million: Option<f64>,
    pub cost_output_per_million: Option<f64>,
    pub enabled: bool,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProviderRegistryError {
    #[error("provider id cannot be empty")]
    EmptyProviderId,
    #[error("provider endpoint must be an absolute HTTP(S) URL")]
    InvalidEndpoint,
    #[error("credential reference cannot be empty")]
    MissingCredentialReference,
    #[error("provider already exists")]
    DuplicateProvider,
    #[error("model provider does not exist")]
    UnknownProvider,
    #[error("model id already exists for this provider")]
    DuplicateModel,
}

#[derive(Default)]
pub struct ProviderRegistry {
    providers: HashMap<String, ProviderConfig>,
    models: HashMap<(String, String), ModelInfo>,
}

impl ProviderRegistry {
    pub fn add_provider(&mut self, provider: ProviderConfig) -> Result<(), ProviderRegistryError> {
        if provider.id.trim().is_empty() {
            return Err(ProviderRegistryError::EmptyProviderId);
        }
        if !(provider.base_url.starts_with("https://") || provider.base_url.starts_with("http://")) {
            return Err(ProviderRegistryError::InvalidEndpoint);
        }
        if provider.credential_ref.trim().is_empty() {
            return Err(ProviderRegistryError::MissingCredentialReference);
        }
        if self.providers.contains_key(&provider.id) {
            return Err(ProviderRegistryError::DuplicateProvider);
        }
        self.providers.insert(provider.id.clone(), provider);
        Ok(())
    }

    pub fn add_model(&mut self, model: ModelInfo) -> Result<(), ProviderRegistryError> {
        if !self.providers.contains_key(&model.provider_id) {
            return Err(ProviderRegistryError::UnknownProvider);
        }
        let key = (model.provider_id.clone(), model.id.clone());
        if self.models.contains_key(&key) {
            return Err(ProviderRegistryError::DuplicateModel);
        }
        self.models.insert(key, model);
        Ok(())
    }

    pub fn provider(&self, id: &str) -> Option<&ProviderConfig> {
        self.providers.get(id)
    }

    pub fn model(&self, provider_id: &str, model_id: &str) -> Option<&ModelInfo> {
        self.models.get(&(provider_id.to_owned(), model_id.to_owned()))
    }

    pub fn models(&self) -> impl Iterator<Item = &ModelInfo> {
        self.models.values()
    }

    pub fn set_provider_enabled(&mut self, id: &str, enabled: bool) -> bool {
        match self.providers.get_mut(id) {
            Some(provider) => {
                provider.enabled = enabled;
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn provider() -> ProviderConfig {
        ProviderConfig {
            id: "openai-primary".into(),
            name: "OpenAI".into(),
            kind: ProviderKind::OpenAi,
            base_url: "https://api.openai.com/v1".into(),
            credential_ref: "credential://openai-primary".into(),
            enabled: true,
        }
    }

    #[test]
    fn rejects_non_http_endpoint() {
        let mut registry = ProviderRegistry::default();
        let mut invalid = provider();
        invalid.base_url = "file:///tmp/key".into();
        assert_eq!(registry.add_provider(invalid), Err(ProviderRegistryError::InvalidEndpoint));
    }

    #[test]
    fn registers_provider_and_model() {
        let mut registry = ProviderRegistry::default();
        registry.add_provider(provider()).unwrap();
        registry.add_model(ModelInfo {
            id: "example-code-model".into(),
            provider_id: "openai-primary".into(),
            display_name: "Example Code Model".into(),
            context_window: Some(128_000),
            supports_tools: true,
            supports_streaming: true,
            input_modalities: vec!["text".into()],
            cost_input_per_million: None,
            cost_output_per_million: None,
            enabled: true,
        }).unwrap();
        assert!(registry.model("openai-primary", "example-code-model").is_some());
    }
}
