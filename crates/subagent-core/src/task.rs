use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::AgentId;

pub type TaskId = Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Blocked,
    Ready,
    Running,
    InReview,
    Verified,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: TaskId,
    pub title: String,
    pub description: String,
    pub assignee: Option<AgentId>,
    pub depends_on: Vec<TaskId>,
    pub status: TaskStatus,
    pub verification_evidence: Vec<String>,
    pub created_at: DateTime<Utc>,
}

impl Task {
    pub fn new(title: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            title: title.into(),
            description: description.into(),
            assignee: None,
            depends_on: Vec::new(),
            status: TaskStatus::Ready,
            verification_evidence: Vec::new(),
            created_at: Utc::now(),
        }
    }

    /// A task is only considered verified when evidence is attached.
    pub fn mark_verified(&mut self, evidence: String) -> bool {
        if evidence.trim().is_empty() {
            return false;
        }
        self.verification_evidence.push(evidence);
        self.status = TaskStatus::Verified;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cannot_verify_without_evidence() {
        let mut task = Task::new("Build", "Implement feature");
        assert!(!task.mark_verified("  ".into()));
        assert_eq!(task.status, TaskStatus::Ready);
    }
}
