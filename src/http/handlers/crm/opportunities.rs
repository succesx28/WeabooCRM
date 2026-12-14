use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::validation::{Sometimes, invalid};
use serde::Serialize;

use super::{
    UserSummary, assignee_for_new, audit_reassignment, clean, ensure_can_reassign, ensure_visible, restricted_to,
};
use crate::http::tenancy::Tenancy;
use crate::models::{AuditEntity, Customer, Opportunity, OpportunityStage, Permission};

#[laravel::query]
pub struct OpportunityFilters {
    #[default]
    search: String,
    stage: Option<OpportunityStage>,
    assigned_user_id: Option<u64>,
    customer_id: Option<u64>,
    #[default = 1]
    #[validate(min_value(1))]
    page: u64,
    #[default = 20]
    #[validate(min_value(1), max_value(100))]
    per_page: u32,
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewOpportunity {
    #[validate(required.message("Elige el cliente."))]
    customer_id: u64,
    #[validate(required.message("Describe la oportunidad."), max_length(160))]
    title: String,
    #[validate(
        required.message("Ingresa el monto estimado."),
        min_value(0),
        max_value(9_999_999_999)
    )]
    estimated_amount: Decimal,
    stage: Option<OpportunityStage>,
    expected_close_date: Option<Date>,
    assigned_user_id: Option<u64>,
    #[validate(max_length(2000))]
    notes: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct OpportunityChanges {
    #[validate(required.message("Describe la oportunidad."), max_length(160))]
    title: Sometimes<String>,
    stage: Sometimes<OpportunityStage>,
    #[validate(
        required.message("Ingresa el monto estimado."),
        min_value(0),
        max_value(9_999_999_999)
    )]
    estimated_amount: Sometimes<Decimal>,
    expected_close_date: Sometimes<Option<Date>>,
    assigned_user_id: Sometimes<Option<u64>>,
    #[validate(max_length(2000))]
    notes: Sometimes<Option<String>>,
}

#[derive(Serialize)]
pub struct CustomerSummary {
    id: u64,
    name: String,
}

#[derive(Serialize)]
pub struct OpportunityResource {
    id: u64,
    title: String,
    stage: OpportunityStage,
    estimated_amount: Decimal,
    expected_close_date: Option<Date>,
    customer: CustomerSummary,
    lead_id: Option<u64>,
    assignee: Option<UserSummary>,
    notes: Option<String>,
    closed_at: Option<Timestamp>,
    created_at: Timestamp,
}

impl From<Opportunity> for OpportunityResource {
    fn from(opportunity: Opportunity) -> Self {
        Self {
            customer: CustomerSummary {
                id: opportunity.customer_id,
                name: opportunity.customer.display_name(),
            },
            assignee: opportunity.assignee.as_ref().map(UserSummary::from),
            id: opportunity.id,
            title: opportunity.title,
            stage: opportunity.stage,
            estimated_amount: opportunity.estimated_amount,
            expected_close_date: opportunity.expected_close_date,
            lead_id: opportunity.lead_id,
            notes: opportunity.notes,
            closed_at: opportunity.closed_at,
            created_at: opportunity.created_at,
        }
    }
}

pub async fn index(
    tenancy: Tenancy,
    Query(filters): Query<OpportunityFilters>,
) -> laravel::Result<Json<Paginator<OpportunityResource>>> {
    tenancy.authorize(Permission::ViewCrm)?;

    let mut opportunities = Opportunity::query()
        .with((Opportunity::customer, Opportunity::assignee))
        .filter(Opportunity::tenant_id.eq(tenancy.tenant_id()))
        .order_by(Opportunity::updated_at.desc())
        .order_by(Opportunity::id.desc());

    if let Some(user_id) = restricted_to(&tenancy) {
        opportunities = opportunities.filter(Opportunity::assigned_user_id.eq(user_id));
    } else if let Some(user_id) = filters.assigned_user_id {
        opportunities = opportunities.filter(Opportunity::assigned_user_id.eq(user_id));
    }

    let search = filters.search.trim();
    if !search.is_empty() {
        opportunities = opportunities.filter(Opportunity::title.contains(search));
    }
    if let Some(stage) = filters.stage {
        opportunities = opportunities.filter(Opportunity::stage.eq(stage));
    }
    if let Some(customer_id) = filters.customer_id {
        opportunities = opportunities.filter(Opportunity::customer_id.eq(customer_id));
    }

    let page = opportunities
        .paginate(filters.per_page.into())
        .page(Some(filters.page))
        .await?
        .map(OpportunityResource::from);

    Ok(Json(page))
}

pub async fn store(
    tenancy: Tenancy,
    Valid(input): Valid<NewOpportunity>,
) -> laravel::Result<(StatusCode, Json<OpportunityResource>)> {
    tenancy.authorize(Permission::ViewCrm)?;

    let Some(customer) = Customer::query()
        .filter(Customer::tenant_id.eq(tenancy.tenant_id()) & Customer::id.eq(input.customer_id))
        .first()
        .await?
        .filter(|customer| restricted_to(&tenancy).is_none_or(|user_id| customer.assigned_user_id == Some(user_id)))
    else {
        invalid!(customer_id => "Elige uno de tus clientes.");
    };
    let assigned_user_id = assignee_for_new(&tenancy, input.assigned_user_id).await?;
    let stage = input.stage.unwrap_or(OpportunityStage::New);

    let opportunity = create!(Opportunity {
        tenant_id: tenancy.tenant_id(),
        customer_id: customer.id,
        title: input.title.trim(),
        stage,
        estimated_amount: input.estimated_amount,
        expected_close_date: input.expected_close_date,
        assigned_user_id,
        notes: clean(input.notes.as_deref()),
        closed_at: stage.is_closed().then(|| laravel::now().timestamp()),
    })
    .await?;

    Ok((StatusCode::CREATED, Json(load(opportunity.id).await?.into())))
}

pub async fn update(
    tenancy: Tenancy,
    mut opportunity: Opportunity,
    Valid(input): Valid<OpportunityChanges>,
) -> laravel::Result<Json<OpportunityResource>> {
    ensure_visible(&tenancy, opportunity.tenant_id, opportunity.assigned_user_id)?;
    let previous_owner = opportunity.assigned_user_id;

    if let Some(assigned_user_id) = input.assigned_user_id.present() {
        ensure_can_reassign(&tenancy, *assigned_user_id).await?;
        opportunity.assigned_user_id = *assigned_user_id;
    }
    if let Some(title) = input.title.present() {
        opportunity.title = title.trim().to_string();
    }
    if let Some(estimated_amount) = input.estimated_amount.present() {
        opportunity.estimated_amount = estimated_amount.clone();
    }
    if let Some(expected_close_date) = input.expected_close_date.present() {
        opportunity.expected_close_date = *expected_close_date;
    }
    if let Some(notes) = input.notes.present() {
        opportunity.notes = clean(notes.as_deref()).map(str::to_string);
    }
    if let Some(stage) = input.stage.present() {
        if stage.is_closed() != opportunity.stage.is_closed() {
            opportunity.closed_at = stage.is_closed().then(|| laravel::now().timestamp());
        }
        opportunity.stage = *stage;
    }

    let mut saved = load(opportunity.id).await?;
    update!(saved {
        title: opportunity.title,
        stage: opportunity.stage,
        estimated_amount: opportunity.estimated_amount,
        expected_close_date: opportunity.expected_close_date,
        notes: opportunity.notes,
        assigned_user_id: opportunity.assigned_user_id,
        closed_at: opportunity.closed_at,
    })
    .await?;
    audit_reassignment(
        &tenancy,
        (AuditEntity::Opportunity, opportunity.id),
        previous_owner,
        opportunity.assigned_user_id,
    )
    .await?;

    Ok(Json(load(opportunity.id).await?.into()))
}

async fn load(id: u64) -> laravel::Result<Opportunity> {
    Opportunity::query()
        .with((Opportunity::customer, Opportunity::assignee))
        .find_or_fail(id)
        .await
}
