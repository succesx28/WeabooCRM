//! The to-do board. Everyone sees the tasks they created or were given; whoever manages tasks
//! sees the whole tenant and hands tasks to anyone.

pub mod task_assignees;
pub mod task_comments;
pub mod task_history;
pub mod task_pages;
pub mod task_stats;
pub mod tasks;

use std::collections::HashMap;

use laravel::validation::invalid;
use serde::Serialize;

use crate::http::tenancy::Tenancy;
use crate::models::{Customer, Lead, Opportunity, Order, Permission, RelatedType, Task};

/// The user someone without `ManageTasks` is limited to.
pub fn restricted_to(tenancy: &Tenancy) -> Option<u64> {
    (!tenancy.can(Permission::ManageTasks)).then_some(tenancy.user.id)
}

pub fn is_involved(tenancy: &Tenancy, task: &Task) -> bool {
    match restricted_to(tenancy) {
        Some(user_id) => task.assigned_to == user_id || task.created_by == Some(user_id),
        None => true,
    }
}

/// Answers 404 for a task of another tenant, or one the user neither created nor was given.
pub fn ensure_visible(tenancy: &Tenancy, task: &Task) -> laravel::Result<()> {
    tenancy.ensure_owns(task.tenant_id)?;
    tenancy.authorize(Permission::ViewTasks)?;

    if is_involved(tenancy, task) {
        Ok(())
    } else {
        Err(laravel::abort(404))
    }
}

/// Whether the user may change what the task asks for, not just its progress.
pub fn can_edit(tenancy: &Tenancy, task: &Task) -> bool {
    tenancy.can(Permission::ManageTasks) || task.created_by == Some(tenancy.user.id)
}

#[derive(Clone, Serialize)]
pub struct RelatedRecord {
    #[serde(rename = "type")]
    kind: RelatedType,
    id: u64,
    label: String,
}

/// Checks that the user may link a task to this record, and names it.
pub async fn related_record(tenancy: &Tenancy, kind: RelatedType, id: u64) -> laravel::Result<RelatedRecord> {
    let tenant_id = tenancy.tenant_id();
    let sees_all_crm = tenancy.can(Permission::ManageCrm);
    let crm_visible = |assigned_user_id: Option<u64>| {
        tenancy.can(Permission::ViewCrm) && (sees_all_crm || assigned_user_id == Some(tenancy.user.id))
    };

    let label = match kind {
        RelatedType::Customer => Customer::query()
            .filter(Customer::tenant_id.eq(tenant_id) & Customer::id.eq(id))
            .first()
            .await?
            .filter(|customer| crm_visible(customer.assigned_user_id))
            .map(|customer| customer.display_name()),
        RelatedType::Lead => Lead::query()
            .filter(Lead::tenant_id.eq(tenant_id) & Lead::id.eq(id))
            .first()
            .await?
            .filter(|lead| crm_visible(lead.assigned_user_id))
            .map(|lead| lead.title),
        RelatedType::Opportunity => Opportunity::query()
            .filter(Opportunity::tenant_id.eq(tenant_id) & Opportunity::id.eq(id))
            .first()
            .await?
            .filter(|opportunity| crm_visible(opportunity.assigned_user_id))
            .map(|opportunity| opportunity.title),
        RelatedType::Order => Order::query()
            .filter(Order::tenant_id.eq(tenant_id) & Order::id.eq(id))
            .first()
            .await?
            .filter(|_| tenancy.can(Permission::ViewOrders))
            .map(|order| format!("Pedido {}", order.order_number)),
    };

    match label {
        Some(label) => Ok(RelatedRecord { kind, id, label }),
        None => invalid!(related_id => "Elige un registro que puedas ver."),
    }
}

/// Names the records a page of tasks points to, with one query per kind of record.
pub async fn related_labels(tasks: &[Task]) -> laravel::Result<HashMap<(RelatedType, u64), RelatedRecord>> {
    let ids = |kind: RelatedType| -> Vec<u64> {
        tasks
            .iter()
            .filter(|task| task.related_type == Some(kind))
            .filter_map(|task| task.related_id)
            .collect()
    };
    let mut records = HashMap::new();
    let mut add = |kind: RelatedType, id: u64, label: String| {
        records.insert((kind, id), RelatedRecord { kind, id, label });
    };

    let customer_ids = ids(RelatedType::Customer);
    if !customer_ids.is_empty() {
        for customer in Customer::query().filter(Customer::id.is_in(customer_ids)).get().await? {
            add(RelatedType::Customer, customer.id, customer.display_name());
        }
    }
    let lead_ids = ids(RelatedType::Lead);
    if !lead_ids.is_empty() {
        for lead in Lead::query().filter(Lead::id.is_in(lead_ids)).get().await? {
            add(RelatedType::Lead, lead.id, lead.title);
        }
    }
    let opportunity_ids = ids(RelatedType::Opportunity);
    if !opportunity_ids.is_empty() {
        for opportunity in Opportunity::query()
            .filter(Opportunity::id.is_in(opportunity_ids))
            .get()
            .await?
        {
            add(RelatedType::Opportunity, opportunity.id, opportunity.title);
        }
    }
    let order_ids = ids(RelatedType::Order);
    if !order_ids.is_empty() {
        for order in Order::query().filter(Order::id.is_in(order_ids)).get().await? {
            add(RelatedType::Order, order.id, format!("Pedido {}", order.order_number));
        }
    }

    Ok(records)
}
