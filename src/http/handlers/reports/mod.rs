//! Reports over a period of the store's sales. Each card has its own endpoint, and every one of
//! them counts what was collected: orders whose payment was confirmed, by the day they were placed.

pub mod audit_logs;
pub mod audit_pages;
pub mod daily_sales;
pub mod report_pages;
pub mod sales_exports;
pub mod sales_summary;
pub mod top_customers;
pub mod top_products;

use laravel::db::{self, Builder, col};
use laravel::time::civil::Date;
use laravel::time::{Timestamp, ToSpan};
use laravel::validation::invalid;
use serde::Serialize;

use crate::http::handlers::crm::leads::today;
use crate::http::tenancy::Tenancy;
use crate::models::{PaymentStatus, Permission};

/// The longest period one report may cover, so a report never scans years of orders.
const MAX_DAYS: i32 = 366;

#[laravel::query]
pub struct PeriodFilters {
    from: Option<Date>,
    to: Option<Date>,
}

/// A validated span of whole days in Lima, with the UTC instants that bound it.
#[derive(Clone, Copy, Serialize)]
pub struct Period {
    pub from: Date,
    pub to: Date,
    #[serde(skip)]
    pub starts_at: Timestamp,
    #[serde(skip)]
    pub ends_before: Timestamp,
}

impl PeriodFilters {
    pub fn new(from: Option<Date>, to: Option<Date>) -> Self {
        Self { from, to }
    }

    /// Defaults to the current month so far.
    pub fn period(&self) -> laravel::Result<Period> {
        let today = today()?;
        let to = self.to.unwrap_or(today);
        let from = self.from.unwrap_or(to.first_of_month());

        if from > to {
            invalid!(from => "La fecha inicial debe ser anterior a la final.");
        }
        if to >= from.checked_add(MAX_DAYS.days())? {
            invalid!(from => "El periodo no puede superar un año.");
        }

        Ok(Period {
            from,
            to,
            starts_at: from.in_tz("America/Lima")?.timestamp(),
            ends_before: to.checked_add(1.day())?.in_tz("America/Lima")?.timestamp(),
        })
    }
}

pub fn authorize(tenancy: &Tenancy, filters: &PeriodFilters) -> laravel::Result<Period> {
    tenancy.authorize(Permission::ViewReports)?;
    filters.period()
}

/// The tenant's orders placed in the period, under the alias `o`.
pub fn orders_in(tenancy: &Tenancy, period: &Period) -> Builder {
    db::table("orders as o").filter(
        col("o.tenant_id").eq(tenancy.tenant_id())
            & col("o.created_at").ge(period.starts_at)
            & col("o.created_at").lt(period.ends_before),
    )
}

/// Of those, the ones whose payment was confirmed.
pub fn paid_orders_in(tenancy: &Tenancy, period: &Period) -> Builder {
    orders_in(tenancy, period).filter(col("o.payment_status").eq(PaymentStatus::Paid))
}
