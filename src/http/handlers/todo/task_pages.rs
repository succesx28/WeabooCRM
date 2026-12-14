use laravel::inertia::{self, Page, props};

use super::ensure_visible;
use crate::http::tenancy::Tenancy;
use crate::models::{Permission, Task};

pub async fn index(tenancy: Tenancy) -> laravel::Result<Page> {
    tenancy.authorize(Permission::ViewTasks)?;

    Ok(inertia::render(
        "panel/tasks/Index",
        props! { can_manage => tenancy.can(Permission::ManageTasks) },
    ))
}

pub async fn show(tenancy: Tenancy, task: Task) -> laravel::Result<Page> {
    ensure_visible(&tenancy, &task)?;

    Ok(inertia::render(
        "panel/tasks/Show",
        props! {
            task_id => task.id,
            task_title => task.title,
            can_manage => tenancy.can(Permission::ManageTasks),
        },
    ))
}
