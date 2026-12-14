use laravel::db;
use laravel::model::{create, update};
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use laravel::validation::{Sometimes, invalid};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{RelatedRecord, can_edit, ensure_visible, related_labels, related_record, restricted_to};
use crate::http::handlers::crm::leads::today;
use crate::http::handlers::crm::{UserSummary, clean, members_with};
use crate::http::tenancy::Tenancy;
use crate::models::{
    AuditAction, AuditEntity, Permission, RelatedType, Task, TaskAction, TaskLog, TaskPriority, TaskStatus,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TaskScope {
    AssignedToMe,
    CreatedByMe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum DueFilter {
    Overdue,
    Today,
    NextSevenDays,
    WithoutDate,
}

#[laravel::query]
pub struct TaskFilters {
    #[default]
    search: String,
    scope: Option<TaskScope>,
    status: Option<TaskStatus>,
    priority: Option<TaskPriority>,
    assigned_to: Option<u64>,
    due: Option<DueFilter>,
    related_type: Option<RelatedType>,
    related_id: Option<u64>,
    #[default = 1]
    #[validate(min_value(1))]
    page: u64,
    #[default = 20]
    #[validate(min_value(1), max_value(100))]
    per_page: u32,
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewTask {
    #[validate(required.message("Escribe la tarea."), max_length(200))]
    title: String,
    #[validate(max_length(5000))]
    description: Option<String>,
    priority: Option<TaskPriority>,
    /// Whoever gets the task; the creator when left out.
    assigned_to: Option<u64>,
    due_at: Option<Timestamp>,
    related_type: Option<RelatedType>,
    #[validate(required_with(related_type).message("Elige el registro relacionado."))]
    related_id: Option<u64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct TaskChanges {
    #[validate(required.message("Escribe la tarea."), max_length(200))]
    title: Sometimes<String>,
    #[validate(max_length(5000))]
    description: Sometimes<Option<String>>,
    status: Sometimes<TaskStatus>,
    priority: Sometimes<TaskPriority>,
    assigned_to: Sometimes<u64>,
    due_at: Sometimes<Option<Timestamp>>,
}

#[derive(Serialize)]
pub struct TaskResource {
    id: u64,
    title: String,
    description: Option<String>,
    status: TaskStatus,
    priority: TaskPriority,
    assignee: UserSummary,
    creator: Option<UserSummary>,
    due_at: Option<Timestamp>,
    completed_at: Option<Timestamp>,
    is_overdue: bool,
    related: Option<RelatedRecord>,
    can_edit: bool,
    created_at: Timestamp,
}

fn resource(tenancy: &Tenancy, task: Task, related: Option<RelatedRecord>) -> TaskResource {
    TaskResource {
        is_overdue: task.is_overdue(laravel::now().timestamp()),
        can_edit: can_edit(tenancy, &task),
        assignee: UserSummary::from(&*task.assignee),
        creator: task.creator.as_ref().map(UserSummary::from),
        related,
        id: task.id,
        title: task.title,
        description: task.description,
        status: task.status,
        priority: task.priority,
        due_at: task.due_at,
        completed_at: task.completed_at,
        created_at: task.created_at,
    }
}

pub async fn index(
    tenancy: Tenancy,
    Query(filters): Query<TaskFilters>,
) -> laravel::Result<Json<Paginator<TaskResource>>> {
    tenancy.authorize(Permission::ViewTasks)?;
    let me = tenancy.user.id;
    let now = laravel::now().timestamp();

    let mut tasks = Task::query()
        .with((Task::assignee, Task::creator))
        .filter(Task::tenant_id.eq(tenancy.tenant_id()))
        // Tasks with a due date first, soonest first; then the newest.
        .order_by(db::raw!("due_at is null"))
        .order_by(Task::due_at)
        .order_by(Task::id.desc());

    if restricted_to(&tenancy).is_some() {
        tasks = tasks.filter(Task::assigned_to.eq(me) | Task::created_by.eq(me));
    } else if let Some(assigned_to) = filters.assigned_to {
        tasks = tasks.filter(Task::assigned_to.eq(assigned_to));
    }
    match filters.scope {
        Some(TaskScope::AssignedToMe) => tasks = tasks.filter(Task::assigned_to.eq(me)),
        Some(TaskScope::CreatedByMe) => tasks = tasks.filter(Task::created_by.eq(me)),
        None => {}
    }

    let search = filters.search.trim();
    if !search.is_empty() {
        tasks = tasks.filter(Task::title.contains(search) | Task::description.contains(search));
    }
    if let Some(status) = filters.status {
        tasks = tasks.filter(Task::status.eq(status));
    }
    if let Some(priority) = filters.priority {
        tasks = tasks.filter(Task::priority.eq(priority));
    }
    if let (Some(kind), Some(id)) = (filters.related_type, filters.related_id) {
        tasks = tasks.filter(Task::related_type.eq(kind) & Task::related_id.eq(id));
    }
    if let Some(due) = filters.due {
        let start_of_today = today()?.in_tz("America/Lima")?.timestamp();
        tasks = match due {
            DueFilter::Overdue => tasks
                .filter(Task::status.is_in(TaskStatus::OPEN))
                .filter(Task::due_at.lt(now)),
            DueFilter::Today => tasks
                .filter(Task::due_at.ge(start_of_today))
                .filter(Task::due_at.lt(start_of_today + 24.hours())),
            DueFilter::NextSevenDays => tasks
                .filter(Task::due_at.ge(start_of_today))
                .filter(Task::due_at.lt(start_of_today + (8 * 24).hours())),
            DueFilter::WithoutDate => tasks.filter(Task::due_at.is_null()),
        };
    }

    let page = tasks.paginate(filters.per_page.into()).page(Some(filters.page)).await?;
    let labels = related_labels(page.items()).await?;

    Ok(Json(page.map(|task| {
        let related = task
            .related_type
            .zip(task.related_id)
            .and_then(|key| labels.get(&key).cloned());
        resource(&tenancy, task, related)
    })))
}

pub async fn store(
    tenancy: Tenancy,
    Valid(input): Valid<NewTask>,
) -> laravel::Result<(StatusCode, Json<TaskResource>)> {
    tenancy.authorize(Permission::ViewTasks)?;

    let assigned_to = input.assigned_to.unwrap_or(tenancy.user.id);
    ensure_assignable(&tenancy, assigned_to).await?;

    let related = match (input.related_type, input.related_id) {
        (Some(kind), Some(id)) => Some(related_record(&tenancy, kind, id).await?),
        _ => None,
    };

    let task = create!(Task {
        tenant_id: tenancy.tenant_id(),
        title: input.title.trim(),
        description: clean(input.description.as_deref()),
        status: TaskStatus::Todo,
        priority: input.priority.unwrap_or(TaskPriority::Medium),
        assigned_to,
        created_by: Some(tenancy.user.id),
        due_at: input.due_at,
        related_type: related.as_ref().and(input.related_type),
        related_id: related.as_ref().and(input.related_id),
    })
    .await?;
    TaskLog::record(&task, tenancy.user.id, TaskAction::Created, None).await?;

    Ok((StatusCode::CREATED, Json(detail(&tenancy, task.id).await?)))
}

pub async fn show(tenancy: Tenancy, task: Task) -> laravel::Result<Json<TaskResource>> {
    ensure_visible(&tenancy, &task)?;

    Ok(Json(detail(&tenancy, task.id).await?))
}

pub async fn update(
    tenancy: Tenancy,
    task: Task,
    Valid(input): Valid<TaskChanges>,
) -> laravel::Result<Json<TaskResource>> {
    ensure_visible(&tenancy, &task)?;

    let edits_request = input.title.present().is_some()
        || input.description.present().is_some()
        || input.priority.present().is_some()
        || input.due_at.present().is_some();
    if edits_request && !can_edit(&tenancy, &task) {
        return Err(laravel::abort_with(
            403,
            "Solo quien creó la tarea o un administrador puede cambiarla; tú puedes avanzar su estado y comentar.",
        ));
    }

    let me = tenancy.user.id;
    db::transaction(async |_| {
        let mut task = Task::query().lock_for_update().find_or_fail(task.id).await?;

        if let Some(&assigned_to) = input.assigned_to.present()
            && assigned_to != task.assigned_to
        {
            if !tenancy.can(Permission::ManageTasks) {
                invalid!(assigned_to => "Solo un administrador puede reasignar tareas.");
            }
            ensure_assignable(&tenancy, assigned_to).await?;
            let from = task.assigned_to;
            update!(task { assigned_to }).await?;
            TaskLog::record(
                &task,
                me,
                TaskAction::Reassigned,
                Some(json!({ "from": from, "to": assigned_to })),
            )
            .await?;
            tenancy
                .audit(
                    AuditAction::Reassigned,
                    (AuditEntity::Task, task.id),
                    json!({ "from": from, "to": assigned_to }),
                )
                .await?;
        }

        if let Some(&status) = input.status.present()
            && status != task.status
        {
            let from = task.status;
            let completed_at = (status == TaskStatus::Done).then(|| laravel::now().timestamp());
            update!(task { status, completed_at }).await?;
            TaskLog::record(
                &task,
                me,
                TaskAction::StatusChanged,
                Some(json!({ "from": from, "to": status })),
            )
            .await?;
        }

        if let Some(&priority) = input.priority.present()
            && priority != task.priority
        {
            let from = task.priority;
            update!(task { priority }).await?;
            TaskLog::record(
                &task,
                me,
                TaskAction::PriorityChanged,
                Some(json!({ "from": from, "to": priority })),
            )
            .await?;
        }

        if let Some(&due_at) = input.due_at.present()
            && due_at != task.due_at
        {
            let from = task.due_at;
            update!(task { due_at }).await?;
            TaskLog::record(
                &task,
                me,
                TaskAction::DueDateChanged,
                Some(json!({ "from": from, "to": due_at })),
            )
            .await?;
        }

        let title = input.title.present().map(|title| title.trim().to_string());
        let description = input
            .description
            .present()
            .map(|description| clean(description.as_deref()).map(str::to_string));
        let mut edited = Vec::new();
        if let Some(title) = title.filter(|title| *title != task.title) {
            update!(task { title }).await?;
            edited.push("title");
        }
        if let Some(description) = description.filter(|description| *description != task.description) {
            update!(task { description }).await?;
            edited.push("description");
        }
        if !edited.is_empty() {
            TaskLog::record(&task, me, TaskAction::Edited, Some(json!({ "fields": edited }))).await?;
        }

        Ok(())
    })
    .await?;

    Ok(Json(detail(&tenancy, task.id).await?))
}

pub async fn destroy(tenancy: Tenancy, task: Task) -> laravel::Result<StatusCode> {
    ensure_visible(&tenancy, &task)?;
    if !can_edit(&tenancy, &task) {
        return Err(laravel::abort_with(
            403,
            "Solo quien creó la tarea o un administrador puede eliminarla.",
        ));
    }

    task.delete().await?;

    Ok(StatusCode::NO_CONTENT)
}

/// Someone who may give tasks to others gives them to any active member who uses tasks;
/// everyone else only to themselves.
async fn ensure_assignable(tenancy: &Tenancy, user_id: u64) -> laravel::Result<()> {
    if restricted_to(tenancy).is_some_and(|me| me != user_id) {
        invalid!(assigned_to => "Solo puedes crear tareas para ti.");
    }
    if !members_with(tenancy.tenant_id(), Permission::ViewTasks)
        .await?
        .iter()
        .any(|member| member.id == user_id)
    {
        invalid!(assigned_to => "Elige a un miembro activo de la empresa.");
    }

    Ok(())
}

async fn detail(tenancy: &Tenancy, id: u64) -> laravel::Result<TaskResource> {
    let task = Task::query()
        .with((Task::assignee, Task::creator))
        .find_or_fail(id)
        .await?;
    let related = related_labels(std::slice::from_ref(&task)).await?.into_values().next();

    Ok(resource(tenancy, task, related))
}
