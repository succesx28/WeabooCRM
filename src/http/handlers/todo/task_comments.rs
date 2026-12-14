use laravel::model::create;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use super::ensure_visible;
use crate::http::tenancy::Tenancy;
use crate::models::{Task, TaskAction, TaskComment, TaskLog};

#[laravel::input]
#[validate(authenticated)]
pub struct NewComment {
    #[validate(required.message("Escribe el comentario."), max_length(2000))]
    comment: String,
}

#[derive(Serialize)]
pub struct CommentResource {
    id: u64,
    comment: String,
    author_name: Option<String>,
    created_at: Timestamp,
}

pub async fn index(tenancy: Tenancy, task: Task) -> laravel::Result<Json<Vec<CommentResource>>> {
    ensure_visible(&tenancy, &task)?;

    let comments = TaskComment::query()
        .with(TaskComment::author)
        .filter(TaskComment::task_id.eq(task.id))
        .order_by(TaskComment::id)
        .get()
        .await?;

    Ok(Json(
        comments
            .into_iter()
            .map(|comment| CommentResource {
                author_name: comment.author.as_ref().map(|author| author.name.clone()),
                id: comment.id,
                comment: comment.comment,
                created_at: comment.created_at,
            })
            .collect(),
    ))
}

pub async fn store(
    tenancy: Tenancy,
    task: Task,
    Valid(input): Valid<NewComment>,
) -> laravel::Result<(StatusCode, Json<CommentResource>)> {
    ensure_visible(&tenancy, &task)?;

    let comment = create!(TaskComment {
        tenant_id: task.tenant_id,
        task_id: task.id,
        user_id: Some(tenancy.user.id),
        comment: input.comment.trim(),
    })
    .await?;
    TaskLog::record(&task, tenancy.user.id, TaskAction::Commented, None).await?;

    Ok((
        StatusCode::CREATED,
        Json(CommentResource {
            id: comment.id,
            comment: comment.comment,
            author_name: Some(tenancy.user.name.clone()),
            created_at: comment.created_at,
        }),
    ))
}
