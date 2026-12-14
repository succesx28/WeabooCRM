//! The team's to-do board: tasks, the comments on them and the log of every change.

use laravel::model::{BelongsTo, create, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::{Tenant, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Todo,
    InProgress,
    Done,
    Cancelled,
}

impl TaskStatus {
    pub const OPEN: [TaskStatus; 2] = [TaskStatus::Todo, TaskStatus::InProgress];

    pub fn is_open(self) -> bool {
        Self::OPEN.contains(&self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TaskPriority {
    Low,
    Medium,
    High,
    Urgent,
}

/// The CRM or sales record a task is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RelatedType {
    Customer,
    Lead,
    Opportunity,
    Order,
}

#[model]
pub struct Task {
    pub id: u64,
    pub tenant_id: u64,
    pub title: String,
    pub description: Option<String>,
    pub status: TaskStatus,
    pub priority: TaskPriority,
    pub assigned_to: u64,
    pub created_by: Option<u64>,
    pub due_at: Option<Timestamp>,
    pub completed_at: Option<Timestamp>,
    pub related_type: Option<RelatedType>,
    pub related_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[belongs_to(foreign_key = "assigned_to")]
    pub assignee: BelongsTo<User>,
    #[belongs_to(foreign_key = "created_by")]
    pub creator: BelongsTo<Option<User>>,
}

impl Task {
    pub fn is_overdue(&self, now: Timestamp) -> bool {
        self.status.is_open() && self.due_at.is_some_and(|due_at| due_at < now)
    }
}

#[model]
pub struct TaskComment {
    pub id: u64,
    pub tenant_id: u64,
    pub task_id: u64,
    pub user_id: Option<u64>,
    pub comment: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to(foreign_key = "user_id")]
    pub author: BelongsTo<Option<User>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TaskAction {
    Created,
    StatusChanged,
    Reassigned,
    PriorityChanged,
    DueDateChanged,
    Edited,
    Commented,
}

/// One line of a task's history: who did what, with the before and after where it matters.
#[model(table = "task_activity_logs")]
pub struct TaskLog {
    pub id: u64,
    pub tenant_id: u64,
    pub task_id: u64,
    pub user_id: Option<u64>,
    pub action: TaskAction,
    pub metadata_json: Option<Value>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to(foreign_key = "user_id")]
    pub author: BelongsTo<Option<User>>,
}

impl TaskLog {
    pub async fn record(task: &Task, user_id: u64, action: TaskAction, metadata: Option<Value>) -> laravel::Result<()> {
        create!(TaskLog {
            tenant_id: task.tenant_id,
            task_id: task.id,
            user_id: Some(user_id),
            action,
            metadata_json: metadata,
        })
        .await?;

        Ok(())
    }
}
