use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;
use uuid::Uuid;

use crate::{AgentId, TaskId};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentMessage {
    pub id: Uuid,
    pub from: AgentId,
    pub to: Option<AgentId>,
    pub task_id: Option<TaskId>,
    pub topic: String,
    pub body: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

impl AgentMessage {
    pub fn new(from: AgentId, to: Option<AgentId>, topic: impl Into<String>, body: serde_json::Value) -> Self {
        Self {
            id: Uuid::new_v4(),
            from,
            to,
            task_id: None,
            topic: topic.into(),
            body,
            created_at: Utc::now(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", content = "data", rename_all = "snake_case")]
pub enum AgentEvent {
    Message(AgentMessage),
    AgentStatusChanged { agent_id: AgentId, status: String },
    TaskChanged { task_id: TaskId, status: String },
}

#[derive(Clone)]
pub struct MessageBus {
    sender: broadcast::Sender<AgentEvent>,
}

impl MessageBus {
    pub fn new(capacity: usize) -> Self {
        let (sender, _) = broadcast::channel(capacity.max(16));
        Self { sender }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<AgentEvent> {
        self.sender.subscribe()
    }

    /// Returns the number of active subscribers. A lack of subscribers is not fatal.
    pub fn publish(&self, event: AgentEvent) -> usize {
        self.sender.send(event).unwrap_or(0)
    }
}
