//! The dashboard's cards. Each one is its own request, so a slow card never holds up the others,
//! and each counts only what the user may see.

use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::ToSpan;
use serde::Serialize;

use crate::http::handlers::crm::leads::today;
use crate::http::handlers::crm::restricted_to;
use crate::http::tenancy::Tenancy;
use crate::models::{Lead, LeadStatus, Opportunity, OpportunityStage, Order, OrderStatus, Permission};

const OPEN_LEADS: [LeadStatus; 3] = [LeadStatus::New, LeadStatus::Contacted, LeadStatus::Qualified];
const OPEN_STAGES: [OpportunityStage; 4] = [
    OpportunityStage::New,
    OpportunityStage::Contacted,
    OpportunityStage::Qualified,
    OpportunityStage::Proposal,
];

#[derive(Serialize)]
pub struct LeadsWidget {
    new_this_week: u64,
    follow_ups_due: u64,
    open: u64,
}

#[derive(Serialize)]
pub struct OpportunitiesWidget {
    open: u64,
    open_amount: Decimal,
    won_this_month: u64,
    won_amount_this_month: Decimal,
}

#[derive(Serialize)]
pub struct StatusCount {
    status: OrderStatus,
    count: u64,
}

fn leads(tenancy: &Tenancy) -> laravel::db::Builder<Lead> {
    let leads = Lead::query().filter(Lead::tenant_id.eq(tenancy.tenant_id()));
    match restricted_to(tenancy) {
        Some(user_id) => leads.filter(Lead::assigned_user_id.eq(user_id)),
        None => leads,
    }
}

fn opportunities(tenancy: &Tenancy) -> laravel::db::Builder<Opportunity> {
    let opportunities = Opportunity::query().filter(Opportunity::tenant_id.eq(tenancy.tenant_id()));
    match restricted_to(tenancy) {
        Some(user_id) => opportunities.filter(Opportunity::assigned_user_id.eq(user_id)),
        None => opportunities,
    }
}

pub async fn leads_summary(tenancy: Tenancy) -> laravel::Result<Json<LeadsWidget>> {
    tenancy.authorize(Permission::ViewCrm)?;

    let week_ago = laravel::now().timestamp() - (7 * 24).hours();

    Ok(Json(LeadsWidget {
        new_this_week: leads(&tenancy).filter(Lead::created_at.ge(week_ago)).count().await?,
        follow_ups_due: leads(&tenancy)
            .filter(Lead::status.is_in(OPEN_LEADS))
            .filter(Lead::next_follow_up_on.le(today()?))
            .count()
            .await?,
        open: leads(&tenancy).filter(Lead::status.is_in(OPEN_LEADS)).count().await?,
    }))
}

pub async fn opportunities_summary(tenancy: Tenancy) -> laravel::Result<Json<OpportunitiesWidget>> {
    tenancy.authorize(Permission::ViewCrm)?;

    let month_start = today()?.first_of_month().in_tz("America/Lima")?.timestamp();
    let open = opportunities(&tenancy)
        .filter(Opportunity::stage.is_in(OPEN_STAGES))
        .get()
        .await?;
    let won = opportunities(&tenancy)
        .filter(Opportunity::stage.eq(OpportunityStage::Won) & Opportunity::closed_at.ge(month_start))
        .get()
        .await?;

    Ok(Json(OpportunitiesWidget {
        open: open.len() as u64,
        open_amount: open
            .iter()
            .map(|opportunity| opportunity.estimated_amount.clone())
            .sum(),
        won_this_month: won.len() as u64,
        won_amount_this_month: won.iter().map(|opportunity| opportunity.estimated_amount.clone()).sum(),
    }))
}

pub async fn orders_by_status(tenancy: Tenancy) -> laravel::Result<Json<Vec<StatusCount>>> {
    tenancy.authorize(Permission::ViewOrders)?;

    let mut counts = Vec::new();
    for status in [
        OrderStatus::PendingPayment,
        OrderStatus::Paid,
        OrderStatus::Preparing,
        OrderStatus::ReadyForDelivery,
        OrderStatus::OutForDelivery,
    ] {
        let count = Order::query()
            .filter(Order::tenant_id.eq(tenancy.tenant_id()) & Order::status.eq(status))
            .count()
            .await?;
        counts.push(StatusCount { status, count });
    }

    Ok(Json(counts))
}
