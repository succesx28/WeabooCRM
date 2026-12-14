use std::collections::BTreeMap;

use laravel::prelude::*;
use laravel::time::ToSpan;
use serde::Serialize;

use super::restricted_to;
use crate::http::handlers::crm::leads::today;
use crate::http::handlers::crm::{UserSummary, members_with};
use crate::http::tenancy::Tenancy;
use crate::models::{Permission, Task, TaskStatus};

#[derive(Default, Serialize)]
pub struct Counts {
    open: u64,
    overdue: u64,
    done_this_week: u64,
}

#[derive(Serialize)]
pub struct MemberLoad {
    user: UserSummary,
    #[serde(flatten)]
    counts: Counts,
}

#[derive(Serialize)]
pub struct TaskStats {
    #[serde(flatten)]
    totals: Counts,
    /// Per member, for those who see the whole team.
    workload: Option<Vec<MemberLoad>>,
}

/// Open, overdue and done-this-week counts of the tasks the user sees, and the team's
/// workload for those who manage tasks.
pub async fn index(tenancy: Tenancy) -> laravel::Result<Json<TaskStats>> {
    tenancy.authorize(Permission::ViewTasks)?;

    let now = laravel::now().timestamp();
    let today = today()?;
    let monday = today - i64::from(today.weekday().to_monday_zero_offset()).days();
    let week_start = monday.in_tz("America/Lima")?.timestamp();

    let mut tasks = Task::query().filter(
        Task::tenant_id.eq(tenancy.tenant_id())
            & (Task::status.is_in(TaskStatus::OPEN)
                | (Task::status.eq(TaskStatus::Done) & Task::completed_at.ge(week_start))),
    );
    if let Some(me) = restricted_to(&tenancy) {
        tasks = tasks.filter(Task::assigned_to.eq(me) | Task::created_by.eq(me));
    }
    let tasks = tasks.get().await?;

    let mut totals = Counts::default();
    let mut by_member: BTreeMap<u64, Counts> = BTreeMap::new();
    for task in &tasks {
        let member = by_member.entry(task.assigned_to).or_default();
        for counts in [&mut totals, member] {
            if task.status.is_open() {
                counts.open += 1;
                if task.is_overdue(now) {
                    counts.overdue += 1;
                }
            } else {
                counts.done_this_week += 1;
            }
        }
    }

    let workload = match restricted_to(&tenancy) {
        Some(_) => None,
        None => Some(
            members_with(tenancy.tenant_id(), Permission::ViewTasks)
                .await?
                .into_iter()
                .map(|user| MemberLoad {
                    counts: by_member.remove(&user.id).unwrap_or_default(),
                    user,
                })
                .collect(),
        ),
    };

    Ok(Json(TaskStats { totals, workload }))
}
