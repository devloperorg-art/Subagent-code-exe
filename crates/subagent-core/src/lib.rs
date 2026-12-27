//! Provider-neutral orchestration primitives for SubAgent Code.

pub mod agent;
pub mod bus;
pub mod task;

pub use agent::{AgentFactory, AgentId, AgentRole, AgentSpec, AgentStatus};
pub use bus::{AgentEvent, AgentMessage, MessageBus};
pub use task::{Task, TaskId, TaskStatus};
