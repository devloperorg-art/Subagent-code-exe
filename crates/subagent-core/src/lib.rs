//! Provider-neutral orchestration primitives for SubAgent Code.

pub mod agent;
pub mod bus;
pub mod permissions;
pub mod provider;
pub mod provider_runtime;
pub mod router;
pub mod task;
pub mod storage;
pub mod lead_ai;
pub mod runtime;
pub mod scheduler;

pub use agent::{AgentFactory, AgentId, AgentRole, AgentSpec, AgentStatus};
pub use bus::{AgentEvent, AgentMessage, MessageBus};
pub use permissions::{PermissionDecision, PermissionPolicy, ToolPermission, ToolRisk};
pub use provider::{ModelInfo, ProviderConfig, ProviderKind, ProviderRegistry};
pub use router::{recommend_model, RoutingPreferences, Workload};
pub use task::{Task, TaskId, TaskStatus};

pub use provider_runtime::{ChatMessage, ChatRequest, ChatResponse, ChatRole, CredentialError, CredentialStore, OsCredentialStore, ProviderCallError, ProviderClient};
pub use storage::{AppDatabase, ProjectRecord, SessionRecord, StorageError, StoredChatMessage};
pub use lead_ai::{LeadAiError, LeadAiService};
pub use runtime::{AppRuntime, RuntimeError};

pub use scheduler::{SchedulerError, TaskScheduler};
