use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::Value;

use super::ensure_visible;
use crate::http::tenancy::Tenancy;
use crate::models::{Task, TaskAction, TaskLog, User};

#[derive(Serialize)]
pub struct LogResource {
    action: TaskAction,
    /// The change, with user ids already turned into names for reassignments.
    details: Option<Value>,
    author_name: Option<String>,
    created_at: Timestamp,
}

pub async fn index(tenancy: Tenancy, task: Task) -> laravel::Result<Json<Vec<LogResource>>> {
    ensure_visible(&tenancy, &task)?;

    let logs = TaskLog::query()
        .with(TaskLog::author)
        .filter(TaskLog::task_id.eq(task.id))
        .order_by(TaskLog::id.desc())
        .get()
        .await?;

    let mut history = Vec::with_capacity(logs.len());
    for log in logs {
        let details = match (log.action, log.metadata_json.clone()) {
            (TaskAction::Reassigned, Some(metadata)) => Some(serde_json::json!({
                "from": user_name(&metadata["from"]).await?,
                "to": user_name(&metadata["to"]).await?,
            })),
            (_, metadata) => metadata,
        };
        history.push(LogResource {
            author_name: log.author.as_ref().map(|author| author.name.clone()),
            action: log.action,
            details,
            created_at: log.created_at,
        });
    }

    Ok(Json(history))
}

async fn user_name(id: &Value) -> laravel::Result<Option<String>> {
    let Some(id) = id.as_u64() else {
        return Ok(None);
    };

    Ok(User::query()
        .filter(User::id.eq(id))
        .first()
        .await?
        .map(|user| user.name))
}
