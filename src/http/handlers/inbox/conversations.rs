use laravel::model::update;
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::validation::{Sometimes, invalid};
use serde::{Deserialize, Serialize};

use super::{ConversationResource, ensure_visible, load};
use crate::http::handlers::crm::{self, audit_reassignment, ensure_can_reassign, restricted_to};
use crate::http::tenancy::Tenancy;
use crate::models::{AuditEntity, Conversation, ConversationStatus, Customer, Opportunity, Order, Permission};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Mine,
    Unassigned,
}

#[laravel::query]
pub struct ConversationFilters {
    #[default]
    search: String,
    status: Option<ConversationStatus>,
    scope: Option<Scope>,
    assigned_user_id: Option<u64>,
    customer_id: Option<u64>,
    #[default]
    unread: bool,
    #[default = 1]
    #[validate(min_value(1))]
    page: u64,
    #[default = 30]
    #[validate(min_value(1), max_value(100))]
    per_page: u32,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ConversationChanges {
    status: Sometimes<ConversationStatus>,
    assigned_user_id: Sometimes<Option<u64>>,
    customer_id: Sometimes<Option<u64>>,
    order_id: Sometimes<Option<u64>>,
    opportunity_id: Sometimes<Option<u64>>,
}

pub async fn index(
    tenancy: Tenancy,
    Query(filters): Query<ConversationFilters>,
) -> laravel::Result<Json<Paginator<ConversationResource>>> {
    tenancy.authorize(Permission::ViewCrm)?;

    let mut conversations = Conversation::query()
        .with(Conversation::assignee)
        .with(Conversation::customer)
        .with(Conversation::order)
        .with(Conversation::opportunity)
        .filter(Conversation::tenant_id.eq(tenancy.tenant_id()))
        .order_by(Conversation::last_message_at.desc())
        .order_by(Conversation::id.desc());

    if let Some(user_id) = restricted_to(&tenancy) {
        conversations =
            conversations.filter(Conversation::assigned_user_id.eq(user_id) | Conversation::assigned_user_id.is_null());
    } else if let Some(user_id) = filters.assigned_user_id {
        conversations = conversations.filter(Conversation::assigned_user_id.eq(user_id));
    }
    match filters.scope {
        Some(Scope::Mine) => conversations = conversations.filter(Conversation::assigned_user_id.eq(tenancy.user.id)),
        Some(Scope::Unassigned) => conversations = conversations.filter(Conversation::assigned_user_id.is_null()),
        None => {}
    }

    let search = filters.search.trim();
    if !search.is_empty() {
        conversations = conversations
            .filter(Conversation::contact_name.contains(search) | Conversation::contact_wa_id.contains(search));
    }
    if let Some(status) = filters.status {
        conversations = conversations.filter(Conversation::status.eq(status));
    }
    if let Some(customer_id) = filters.customer_id {
        conversations = conversations.filter(Conversation::customer_id.eq(customer_id));
    }
    if filters.unread {
        conversations = conversations.filter(Conversation::unread_count.gt(0));
    }

    let page = conversations
        .paginate(filters.per_page.into())
        .page(Some(filters.page))
        .await?
        .map(ConversationResource::from);

    Ok(Json(page))
}

pub async fn show(tenancy: Tenancy, conversation: Conversation) -> laravel::Result<Json<ConversationResource>> {
    ensure_visible(&tenancy, &conversation)?;

    Ok(Json(load(conversation.id).await?.into()))
}

pub async fn update(
    tenancy: Tenancy,
    conversation: Conversation,
    Valid(input): Valid<ConversationChanges>,
) -> laravel::Result<Json<ConversationResource>> {
    ensure_visible(&tenancy, &conversation)?;
    let mut next = conversation.clone();

    if let Some(assigned_user_id) = input.assigned_user_id.present() {
        let takes_it = conversation.assigned_user_id.is_none() && *assigned_user_id == Some(tenancy.user.id);
        if !takes_it {
            ensure_can_reassign(&tenancy, *assigned_user_id).await?;
        }
        next.assigned_user_id = *assigned_user_id;
    }
    if let Some(status) = input.status.present() {
        next.status = *status;
    }
    if let Some(customer_id) = input.customer_id.present() {
        if let Some(customer_id) = customer_id {
            let customer = Customer::find(*customer_id).await?;
            if !customer.is_some_and(|customer| visible(&tenancy, customer.tenant_id, customer.assigned_user_id)) {
                invalid!(customer_id => "Elige un cliente de tu cartera.");
            }
        }
        next.customer_id = *customer_id;
    }
    if let Some(order_id) = input.order_id.present() {
        if let Some(order_id) = order_id {
            let order = Order::find(*order_id).await?;
            if !tenancy.can(Permission::ViewOrders)
                || !order.is_some_and(|order| order.tenant_id == tenancy.tenant_id())
            {
                invalid!(order_id => "Elige un pedido de la tienda.");
            }
        }
        next.order_id = *order_id;
    }
    if let Some(opportunity_id) = input.opportunity_id.present() {
        if let Some(opportunity_id) = opportunity_id {
            let opportunity = Opportunity::find(*opportunity_id).await?;
            if !opportunity
                .is_some_and(|opportunity| visible(&tenancy, opportunity.tenant_id, opportunity.assigned_user_id))
            {
                invalid!(opportunity_id => "Elige una oportunidad de tu cartera.");
            }
        }
        next.opportunity_id = *opportunity_id;
    }

    let mut saved = conversation.clone();
    update!(saved {
        status: next.status,
        assigned_user_id: next.assigned_user_id,
        customer_id: next.customer_id,
        order_id: next.order_id,
        opportunity_id: next.opportunity_id,
    })
    .await?;
    audit_reassignment(
        &tenancy,
        (AuditEntity::Conversation, conversation.id),
        conversation.assigned_user_id,
        next.assigned_user_id,
    )
    .await?;

    Ok(Json(load(conversation.id).await?.into()))
}

/// Whether a CRM record of `tenant_id` assigned to `assigned_user_id` is one the user works.
fn visible(tenancy: &Tenancy, tenant_id: u64, assigned_user_id: Option<u64>) -> bool {
    crm::ensure_visible(tenancy, tenant_id, assigned_user_id).is_ok()
}
