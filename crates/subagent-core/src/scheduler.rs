//! Dependency-aware bounded task scheduler used by the Lead AI orchestrator.

use crate::{AgentId, Task, TaskId, TaskStatus};
use std::collections::{HashMap, HashSet};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SchedulerError {
    #[error("task does not exist")]
    UnknownTask,
    #[error("dependency does not exist")]
    UnknownDependency,
    #[error("task cannot depend on itself")]
    SelfDependency,
    #[error("dependency would create a cycle")]
    DependencyCycle,
    #[error("task is not currently running")]
    TaskNotRunning,
    #[error("task must be submitted for review before verification")]
    NotInReview,
    #[error("task is already registered")]
    DuplicateTask,
}

pub struct TaskScheduler {
    tasks: HashMap<TaskId, Task>,
    max_concurrent: usize,
}

impl TaskScheduler {
    pub fn new(max_concurrent: usize) -> Self {
        Self { tasks: HashMap::new(), max_concurrent: max_concurrent.max(1) }
    }

    pub fn add_task(&mut self, task: Task) -> Result<TaskId, SchedulerError> {
        if self.tasks.contains_key(&task.id) {
            return Err(SchedulerError::DuplicateTask);
        }
        if task.depends_on.iter().any(|id| !self.tasks.contains_key(id)) {
            return Err(SchedulerError::UnknownDependency);
        }
        let id = task.id;
        self.tasks.insert(id, task);
        Ok(id)
    }

    pub fn add_dependency(&mut self, task_id: TaskId, dependency_id: TaskId) -> Result<(), SchedulerError> {
        if task_id == dependency_id {
            return Err(SchedulerError::SelfDependency);
        }
        if !self.tasks.contains_key(&task_id) {
            return Err(SchedulerError::UnknownTask);
        }
        if !self.tasks.contains_key(&dependency_id) {
            return Err(SchedulerError::UnknownDependency);
        }
        if self.depends_transitively_on(dependency_id, task_id, &mut HashSet::new()) {
            return Err(SchedulerError::DependencyCycle);
        }
        let task = self.tasks.get_mut(&task_id).ok_or(SchedulerError::UnknownTask)?;
        if !task.depends_on.contains(&dependency_id) {
            task.depends_on.push(dependency_id);
            task.status = TaskStatus::Blocked;
        }
        Ok(())
    }

    fn depends_transitively_on(&self, current: TaskId, target: TaskId, visited: &mut HashSet<TaskId>) -> bool {
        if current == target { return true; }
        if !visited.insert(current) { return false; }
        self.tasks.get(&current).is_some_and(|task| {
            task.depends_on.iter().any(|dependency| self.depends_transitively_on(*dependency, target, visited))
        })
    }

    pub fn claim_ready(&mut self, agent_id: AgentId) -> Option<TaskId> {
        let running = self.tasks.values().filter(|task| task.status == TaskStatus::Running
            || task.status == TaskStatus::InReview).count();
        if running >= self.max_concurrent { return None; }

        let candidate = self.tasks.values()
            .filter(|task| matches!(task.status, TaskStatus::Ready | TaskStatus::Blocked))
            .find(|task| task.depends_on.iter().all(|id| {
                self.tasks.get(id).is_some_and(|dependency| dependency.status == TaskStatus::Verified)
            }))
            .map(|task| task.id)?;

        if let Some(task) = self.tasks.get_mut(&candidate) {
            task.status = TaskStatus::Running;
            task.assignee = Some(agent_id);
        }
        Some(candidate)
    }

    pub fn submit_for_review(&mut self, task_id: TaskId) -> Result<(), SchedulerError> {
        let task = self.tasks.get_mut(&task_id).ok_or(SchedulerError::UnknownTask)?;
        if task.status != TaskStatus::Running { return Err(SchedulerError::TaskNotRunning); }
        task.status = TaskStatus::InReview;
        Ok(())
    }

    pub fn verify(&mut self, task_id: TaskId, evidence: String) -> Result<(), SchedulerError> {
        let task = self.tasks.get_mut(&task_id).ok_or(SchedulerError::UnknownTask)?;
        if task.status != TaskStatus::InReview { return Err(SchedulerError::NotInReview); }
        if !task.mark_verified(evidence) { return Err(SchedulerError::NotInReview); }
        Ok(())
    }

    pub fn fail(&mut self, task_id: TaskId) -> Result<(), SchedulerError> {
        let task = self.tasks.get_mut(&task_id).ok_or(SchedulerError::UnknownTask)?;
        if !matches!(task.status, TaskStatus::Running | TaskStatus::InReview) {
            return Err(SchedulerError::TaskNotRunning);
        }
        task.status = TaskStatus::Failed;
        Ok(())
    }

    pub fn cancel(&mut self, task_id: TaskId) -> Result<(), SchedulerError> {
        let task = self.tasks.get_mut(&task_id).ok_or(SchedulerError::UnknownTask)?;
        if matches!(task.status, TaskStatus::Verified | TaskStatus::Failed | TaskStatus::Cancelled) {
            return Err(SchedulerError::TaskNotRunning);
        }
        task.status = TaskStatus::Cancelled;
        Ok(())
    }

    pub fn get(&self, task_id: TaskId) -> Option<&Task> {
        self.tasks.get(&task_id)
    }

    pub fn list(&self) -> Vec<&Task> {
        let mut tasks: Vec<_> = self.tasks.values().collect();
        tasks.sort_by_key(|task| task.created_at);
        tasks
    }

    pub fn active_count(&self) -> usize {
        self.tasks.values().filter(|task| matches!(task.status, TaskStatus::Running | TaskStatus::InReview)).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn dependent_task_waits_for_verified_evidence() {
        let mut scheduler = TaskScheduler::new(2);
        let first = Task::new("API contract", "Define API");
        let first_id = scheduler.add_task(first).unwrap();
        let second = Task::new("UI integration", "Use API");
        let second_id = scheduler.add_task(second).unwrap();
        scheduler.add_dependency(second_id, first_id).unwrap();

        let agent = Uuid::new_v4();
        assert_eq!(scheduler.claim_ready(agent), Some(first_id));
        assert_eq!(scheduler.claim_ready(agent), None);
        scheduler.submit_for_review(first_id).unwrap();
        scheduler.verify(first_id, "API contract tests passed".into()).unwrap();
        assert_eq!(scheduler.claim_ready(agent), Some(second_id));
    }

    #[test]
    fn enforces_concurrency_and_rejects_cycles() {
        let mut scheduler = TaskScheduler::new(1);
        let first_id = scheduler.add_task(Task::new("A", "A")).unwrap();
        let second_id = scheduler.add_task(Task::new("B", "B")).unwrap();
        scheduler.add_dependency(second_id, first_id).unwrap();
        assert_eq!(scheduler.add_dependency(first_id, second_id), Err(SchedulerError::DependencyCycle));
        assert_eq!(scheduler.claim_ready(Uuid::new_v4()), Some(first_id));
        assert_eq!(scheduler.claim_ready(Uuid::new_v4()), None);
    }
}
