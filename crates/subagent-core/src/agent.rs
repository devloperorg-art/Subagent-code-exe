use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use thiserror::Error;
use uuid::Uuid;

pub type AgentId = Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentRole {
    Lead,
    Architect,
    RustEngineer,
    FrontendEngineer,
    BackendEngineer,
    DatabaseEngineer,
    SecurityReviewer,
    QaEngineer,
    Documentation,
    Research,
    Custom(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentStatus {
    Idle,
    Queued,
    Running,
    WaitingForInput,
    Reviewing,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentSpec {
    pub id: AgentId,
    pub name: String,
    pub role: AgentRole,
    pub provider_id: String,
    pub model_id: String,
    /// Reference into the OS credential store; never the credential itself.
    pub credential_ref: String,
    pub instructions: String,
    pub workspace_root: String,
    pub allowed_tools: HashSet<String>,
    pub status: AgentStatus,
}

impl AgentSpec {
    pub fn new(
        name: impl Into<String>,
        role: AgentRole,
        provider_id: impl Into<String>,
        model_id: impl Into<String>,
        credential_ref: impl Into<String>,
        workspace_root: impl Into<String>,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            role,
            provider_id: provider_id.into(),
            model_id: model_id.into(),
            credential_ref: credential_ref.into(),
            instructions: String::new(),
            workspace_root: workspace_root.into(),
            allowed_tools: HashSet::new(),
            status: AgentStatus::Idle,
        }
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum AgentFactoryError {
    #[error("agent name cannot be empty")]
    EmptyName,
    #[error("provider, model, credential reference, and workspace are required")]
    MissingConfiguration,
    #[error("maximum concurrent agent capacity reached")]
    CapacityReached,
}

pub struct AgentFactory {
    max_agents: usize,
    agents: Vec<AgentSpec>,
}

impl AgentFactory {
    pub fn new(max_agents: usize) -> Self {
        Self { max_agents: max_agents.max(1), agents: Vec::new() }
    }

    pub fn create(&mut self, spec: AgentSpec) -> Result<AgentId, AgentFactoryError> {
        if spec.name.trim().is_empty() {
            return Err(AgentFactoryError::EmptyName);
        }
        if spec.provider_id.trim().is_empty()
            || spec.model_id.trim().is_empty()
            || spec.credential_ref.trim().is_empty()
            || spec.workspace_root.trim().is_empty()
        {
            return Err(AgentFactoryError::MissingConfiguration);
        }
        if self.agents.len() >= self.max_agents {
            return Err(AgentFactoryError::CapacityReached);
        }
        let id = spec.id;
        self.agents.push(spec);
        Ok(id)
    }

    pub fn get(&self, id: AgentId) -> Option<&AgentSpec> {
        self.agents.iter().find(|agent| agent.id == id)
    }

    pub fn list(&self) -> &[AgentSpec] {
        &self.agents
    }

    pub fn remove(&mut self, id: AgentId) -> Option<AgentSpec> {
        self.agents.iter().position(|agent| agent.id == id).map(|index| self.agents.remove(index))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> AgentSpec {
        AgentSpec::new("Rust Engineer", AgentRole::RustEngineer, "openai", "model-x", "cred:1", ".")
    }

    #[test]
    fn creates_and_retrieves_dynamic_agent() {
        let mut factory = AgentFactory::new(2);
        let id = factory.create(spec()).expect("valid agent");
        assert_eq!(factory.get(id).expect("agent").name, "Rust Engineer");
    }

    #[test]
    fn enforces_capacity() {
        let mut factory = AgentFactory::new(1);
        factory.create(spec()).expect("first agent");
        assert_eq!(factory.create(spec()), Err(AgentFactoryError::CapacityReached));
    }
}
