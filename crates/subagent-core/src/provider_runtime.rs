//! Real provider HTTP adapters and OS-backed credential storage.
//!
//! Credentials are addressed by opaque references and are never serialized into
//! provider configuration or included in provider error messages.

use crate::provider::{ProviderConfig, ProviderKind};
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{sync::Arc, time::Duration};
use thiserror::Error;

const KEYRING_SERVICE: &str = "SubAgentCode";

pub trait CredentialStore: Send + Sync {
    fn set_secret(&self, reference: &str, secret: &str) -> Result<(), CredentialError>;
    fn get_secret(&self, reference: &str) -> Result<String, CredentialError>;
    fn delete_secret(&self, reference: &str) -> Result<(), CredentialError>;
}

#[derive(Debug, Error)]
pub enum CredentialError {
    #[error("credential reference is invalid")]
    InvalidReference,
    #[error("API key cannot be empty")]
    EmptySecret,
    #[error("operating-system credential store operation failed")]
    StoreFailure,
    #[error("credential was not found in the operating-system credential store")]
    NotFound,
}

/// Uses the platform credential vault (Windows Credential Manager on Windows).
#[derive(Default)]
pub struct OsCredentialStore;

impl CredentialStore for OsCredentialStore {
    fn set_secret(&self, reference: &str, secret: &str) -> Result<(), CredentialError> {
        let entry = credential_entry(reference)?;
        entry.set_password(secret).map_err(|_| CredentialError::StoreFailure)
    }

    fn get_secret(&self, reference: &str) -> Result<String, CredentialError> {
        let entry = credential_entry(reference)?;
        entry.get_password().map_err(|error| match error {
            keyring::Error::NoEntry => CredentialError::NotFound,
            _ => CredentialError::StoreFailure,
        })
    }

    fn delete_secret(&self, reference: &str) -> Result<(), CredentialError> {
        let entry = credential_entry(reference)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(CredentialError::StoreFailure),
        }
    }
}

fn credential_entry(reference: &str) -> Result<keyring::Entry, CredentialError> {
    if reference.trim().is_empty() || reference.len() > 200 {
        return Err(CredentialError::InvalidReference);
    }
    keyring::Entry::new(KEYRING_SERVICE, reference).map_err(|_| CredentialError::StoreFailure)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ChatRole {
    System,
    User,
    Assistant,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: ChatRole,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    pub max_output_tokens: Option<u32>,
    pub temperature: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatResponse {
    pub provider_id: String,
    pub model: String,
    pub text: String,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
}

#[derive(Debug, Error)]
pub enum ProviderCallError {
    #[error("provider configuration is invalid: {0}")]
    InvalidConfiguration(&'static str),
    #[error("provider credential could not be loaded: {0}")]
    Credential(#[from] CredentialError),
    #[error("provider request failed: {0}")]
    Request(#[from] reqwest::Error),
    #[error("provider returned HTTP {status}: {message}")]
    Http { status: StatusCode, message: String },
    #[error("provider response was not valid JSON")]
    InvalidResponse,
    #[error("provider response did not contain assistant text")]
    EmptyResponse,
}

#[derive(Clone)]
pub struct ProviderClient {
    http: Client,
    credentials: Arc<dyn CredentialStore>,
}

impl ProviderClient {
    pub fn new(credentials: Arc<dyn CredentialStore>) -> Result<Self, ProviderCallError> {
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(120))
            .user_agent(concat!("SubAgentCode/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Self { http, credentials })
    }

    pub async fn chat(
        &self,
        provider: &ProviderConfig,
        request: &ChatRequest,
    ) -> Result<ChatResponse, ProviderCallError> {
        validate_request(provider, request)?;
        let secret = self.credentials.get_secret(&provider.credential_ref)?;
        let response = match provider.kind {
            ProviderKind::OpenAi | ProviderKind::OpenRouter | ProviderKind::OpenAiCompatible => {
                self.openai_compatible(provider, request, &secret).await?
            }
            ProviderKind::Anthropic => self.anthropic(provider, request, &secret).await?,
            ProviderKind::Gemini => self.gemini(provider, request, &secret).await?,
        };
        Ok(response)
    }

    async fn openai_compatible(
        &self,
        provider: &ProviderConfig,
        request: &ChatRequest,
        secret: &str,
    ) -> Result<ChatResponse, ProviderCallError> {
        let url = endpoint(&provider.base_url, "chat/completions")?;
        let messages: Vec<Value> = request.messages.iter().map(|message| {
            json!({
                "role": match message.role {
                    ChatRole::System => "system",
                    ChatRole::User => "user",
                    ChatRole::Assistant => "assistant",
                },
                "content": message.content,
            })
        }).collect();
        let mut body = json!({ "model": request.model, "messages": messages, "stream": false });
        if let Some(max) = request.max_output_tokens { body["max_tokens"] = json!(max); }
        if let Some(temperature) = request.temperature { body["temperature"] = json!(temperature); }

        let response = self.http.post(url)
            .bearer_auth(secret)
            .json(&body)
            .send().await?;
        let value = checked_json(response, secret).await?;
        let text = value.pointer("/choices/0/message/content")
            .and_then(Value::as_str).map(str::to_owned)
            .ok_or(ProviderCallError::EmptyResponse)?;
        let usage = value.get("usage");
        Ok(ChatResponse {
            provider_id: provider.id.clone(),
            model: value.get("model").and_then(Value::as_str).unwrap_or(&request.model).to_owned(),
            text,
            input_tokens: usage.and_then(|v| v.get("prompt_tokens")).and_then(Value::as_u64),
            output_tokens: usage.and_then(|v| v.get("completion_tokens")).and_then(Value::as_u64),
        })
    }

    async fn anthropic(
        &self,
        provider: &ProviderConfig,
        request: &ChatRequest,
        secret: &str,
    ) -> Result<ChatResponse, ProviderCallError> {
        let url = endpoint(&provider.base_url, "messages")?;
        let system = request.messages.iter()
            .filter(|m| m.role == ChatRole::System)
            .map(|m| m.content.as_str()).collect::<Vec<_>>().join("\n\n");
        let messages: Vec<Value> = request.messages.iter()
            .filter(|m| m.role != ChatRole::System)
            .map(|m| json!({
                "role": if m.role == ChatRole::Assistant { "assistant" } else { "user" },
                "content": m.content,
            })).collect();
        let mut body = json!({
            "model": request.model,
            "max_tokens": request.max_output_tokens.unwrap_or(4096),
            "messages": messages,
        });
        if !system.is_empty() { body["system"] = json!(system); }
        if let Some(temperature) = request.temperature { body["temperature"] = json!(temperature); }

        let response = self.http.post(url)
            .header("x-api-key", secret)
            .header("anthropic-version", "2023-06-01")
            .json(&body)
            .send().await?;
        let value = checked_json(response, secret).await?;
        let text = value.get("content").and_then(Value::as_array)
            .map(|items| items.iter().filter_map(|item| item.get("text").and_then(Value::as_str))
                .collect::<Vec<_>>().join(""))
            .filter(|text| !text.is_empty()).ok_or(ProviderCallError::EmptyResponse)?;
        let usage = value.get("usage");
        Ok(ChatResponse {
            provider_id: provider.id.clone(),
            model: value.get("model").and_then(Value::as_str).unwrap_or(&request.model).to_owned(),
            text,
            input_tokens: usage.and_then(|v| v.get("input_tokens")).and_then(Value::as_u64),
            output_tokens: usage.and_then(|v| v.get("output_tokens")).and_then(Value::as_u64),
        })
    }

    async fn gemini(
        &self,
        provider: &ProviderConfig,
        request: &ChatRequest,
        secret: &str,
    ) -> Result<ChatResponse, ProviderCallError> {
        let base = provider.base_url.trim_end_matches('/');
        let url = format!("{base}/models/{}:generateContent", request.model);
        let system = request.messages.iter().filter(|m| m.role == ChatRole::System)
            .map(|m| m.content.as_str()).collect::<Vec<_>>().join("\n\n");
        let contents: Vec<Value> = request.messages.iter()
            .filter(|m| m.role != ChatRole::System)
            .map(|m| json!({
                "role": if m.role == ChatRole::Assistant { "model" } else { "user" },
                "parts": [{ "text": m.content }],
            })).collect();
        let mut body = json!({ "contents": contents });
        if !system.is_empty() { body["systemInstruction"] = json!({ "parts": [{ "text": system }] }); }
        if let Some(max) = request.max_output_tokens {
            body["generationConfig"] = json!({ "maxOutputTokens": max });
        }
        if let Some(temperature) = request.temperature {
            body["generationConfig"]["temperature"] = json!(temperature);
        }

        let response = self.http.post(url)
            .header("x-goog-api-key", secret)
            .json(&body)
            .send().await?;
        let value = checked_json(response, secret).await?;
        let text = value.pointer("/candidates/0/content/parts")
            .and_then(Value::as_array)
            .map(|parts| parts.iter().filter_map(|p| p.get("text").and_then(Value::as_str))
                .collect::<Vec<_>>().join(""))
            .filter(|text| !text.is_empty()).ok_or(ProviderCallError::EmptyResponse)?;
        let usage = value.get("usageMetadata");
        Ok(ChatResponse {
            provider_id: provider.id.clone(),
            model: request.model.clone(),
            text,
            input_tokens: usage.and_then(|v| v.get("promptTokenCount")).and_then(Value::as_u64),
            output_tokens: usage.and_then(|v| v.get("candidatesTokenCount")).and_then(Value::as_u64),
        })
    }
}

fn validate_request(provider: &ProviderConfig, request: &ChatRequest) -> Result<(), ProviderCallError> {
    if !provider.enabled { return Err(ProviderCallError::InvalidConfiguration("provider is disabled")); }
    if request.model.trim().is_empty() { return Err(ProviderCallError::InvalidConfiguration("model id is empty")); }
    if request.messages.is_empty() { return Err(ProviderCallError::InvalidConfiguration("messages are empty")); }
    validate_endpoint(&provider.base_url)?;
    Ok(())
}

fn validate_endpoint(base: &str) -> Result<(), ProviderCallError> {
    let parsed = reqwest::Url::parse(base)
        .map_err(|_| ProviderCallError::InvalidConfiguration("endpoint is not a valid URL"))?;
    let host = parsed.host_str().ok_or(ProviderCallError::InvalidConfiguration("endpoint host is missing"))?;
    let secure = parsed.scheme() == "https";
    let loopback_http = parsed.scheme() == "http"
        && matches!(host, "localhost" | "127.0.0.1" | "::1");
    if !secure && !loopback_http {
        return Err(ProviderCallError::InvalidConfiguration("provider endpoints must use HTTPS; HTTP is allowed only for localhost"));
    }
    Ok(())
}

fn endpoint(base: &str, path: &str) -> Result<String, ProviderCallError> {
    validate_endpoint(base)?;
    Ok(format!("{}/{}", base.trim_end_matches('/'), path))
}

async fn checked_json(response: reqwest::Response, secret: &str) -> Result<Value, ProviderCallError> {
    let status = response.status();
    let body = response.text().await?;
    if !status.is_success() {
        let redacted = body.replace(secret, "[REDACTED]");
        let message: String = redacted.chars().take(1800).collect();
        return Err(ProviderCallError::Http { status, message });
    }
    serde_json::from_str(&body).map_err(|_| ProviderCallError::InvalidResponse)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_model_and_messages() {
        let provider = ProviderConfig {
            id: "test".into(), name: "Test".into(), kind: ProviderKind::OpenAi,
            base_url: "https://api.example.com/v1".into(),
            credential_ref: "test-key".into(), enabled: true,
        };
        let request = ChatRequest { model: String::new(), messages: vec![], max_output_tokens: None, temperature: None };
        assert!(matches!(validate_request(&provider, &request), Err(ProviderCallError::InvalidConfiguration(_))));
    }

    #[test]
    fn endpoint_appends_path_without_double_slash() {
        assert_eq!(endpoint("https://api.example.com/v1/", "chat/completions").unwrap(),
            "https://api.example.com/v1/chat/completions");
    }
}
