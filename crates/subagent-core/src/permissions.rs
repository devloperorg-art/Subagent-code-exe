use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use crate::AgentId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolRisk {
    ReadOnly,
    WorkspaceWrite,
    ExecuteCommand,
    NetworkAccess,
    Destructive,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolPermission {
    pub tool_id: String,
    pub risk: ToolRisk,
    pub requires_approval: bool,
}

#[derive(Default)]
pub struct PermissionPolicy {
    grants: HashSet<(AgentId, String)>,
    denied: HashSet<(AgentId, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionDecision {
    Allowed,
    ApprovalRequired,
    Denied,
}

impl PermissionPolicy {
    pub fn grant(&mut self, agent_id: AgentId, tool_id: impl Into<String>) {
        let key = (agent_id, tool_id.into());
        self.denied.remove(&key);
        self.grants.insert(key);
    }

    pub fn deny(&mut self, agent_id: AgentId, tool_id: impl Into<String>) {
        let key = (agent_id, tool_id.into());
        self.grants.remove(&key);
        self.denied.insert(key);
    }

    pub fn decide(&self, agent_id: AgentId, permission: &ToolPermission) -> PermissionDecision {
        let key = (agent_id, permission.tool_id.clone());
        if self.denied.contains(&key) {
            PermissionDecision::Denied
        } else if permission.requires_approval || !self.grants.contains(&key) {
            PermissionDecision::ApprovalRequired
        } else {
            PermissionDecision::Allowed
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn command_tool_requires_explicit_grant_and_approval() {
        let agent = Uuid::new_v4();
        let permission = ToolPermission {
            tool_id: "run_command".into(), risk: ToolRisk::ExecuteCommand, requires_approval: true,
        };
        let mut policy = PermissionPolicy::default();
        assert_eq!(policy.decide(agent, &permission), PermissionDecision::ApprovalRequired);
        policy.grant(agent, "run_command");
        assert_eq!(policy.decide(agent, &permission), PermissionDecision::ApprovalRequired);
        policy.deny(agent, "run_command");
        assert_eq!(policy.decide(agent, &permission), PermissionDecision::Denied);
    }
}
