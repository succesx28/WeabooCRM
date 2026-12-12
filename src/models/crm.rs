//! The sales side of the CRM: leads being worked, opportunities in the pipeline, and the activity
//! log sellers keep on both.

use laravel::model::{BelongsTo, model};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use crate::models::{Customer, DocumentType, Tenant, User};

/// Where a contact came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ContactSource {
    TiendaOnline,
    Web,
    Whatsapp,
    Referral,
    Social,
    Campaign,
    Manual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum LeadStatus {
    New,
    Contacted,
    Qualified,
    Converted,
    Discarded,
}

impl LeadStatus {
    pub fn is_open(self) -> bool {
        matches!(self, LeadStatus::New | LeadStatus::Contacted | LeadStatus::Qualified)
    }
}

/// Someone who might buy, not yet a customer. Holds their contact data until converted.
#[model]
pub struct Lead {
    pub id: u64,
    pub tenant_id: u64,
    pub customer_id: Option<u64>,
    pub title: String,
    pub contact_name: String,
    pub company_name: Option<String>,
    pub document_type: Option<DocumentType>,
    pub document_number: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub source: ContactSource,
    pub status: LeadStatus,
    pub estimated_value: Option<Decimal>,
    pub assigned_user_id: Option<u64>,
    pub next_follow_up_on: Option<Date>,
    pub notes: Option<String>,
    pub converted_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[belongs_to]
    pub customer: BelongsTo<Option<Customer>>,
    #[belongs_to(foreign_key = "assigned_user_id")]
    pub assignee: BelongsTo<Option<User>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum OpportunityStage {
    New,
    Contacted,
    Qualified,
    Proposal,
    Won,
    Lost,
}

impl OpportunityStage {
    pub fn is_closed(self) -> bool {
        matches!(self, OpportunityStage::Won | OpportunityStage::Lost)
    }
}

/// A possible sale to a customer, moved through the pipeline by hand. Not an order: one
/// opportunity may end in several orders, or none.
#[model(table = "sales_opportunities")]
pub struct Opportunity {
    pub id: u64,
    pub tenant_id: u64,
    pub customer_id: u64,
    pub lead_id: Option<u64>,
    pub title: String,
    pub stage: OpportunityStage,
    pub estimated_amount: Decimal,
    pub expected_close_date: Option<Date>,
    pub assigned_user_id: Option<u64>,
    pub notes: Option<String>,
    pub closed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[belongs_to]
    pub customer: BelongsTo<Customer>,
    #[belongs_to(foreign_key = "assigned_user_id")]
    pub assignee: BelongsTo<Option<User>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ActivityType {
    Call,
    Whatsapp,
    Email,
    Meeting,
    Visit,
    Note,
}

/// One contact with a lead or customer, as the seller recorded it.
#[model(table = "customer_activities")]
pub struct Activity {
    pub id: u64,
    pub tenant_id: u64,
    pub customer_id: Option<u64>,
    pub lead_id: Option<u64>,
    pub user_id: Option<u64>,
    pub activity_type: ActivityType,
    pub description: String,
    pub occurred_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to(foreign_key = "user_id")]
    pub author: BelongsTo<Option<User>>,
}
