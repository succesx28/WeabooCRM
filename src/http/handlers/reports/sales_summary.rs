use laravel::db::{self, col};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use serde::Serialize;

use super::{Period, PeriodFilters, authorize, orders_in, paid_orders_in};
use crate::http::tenancy::Tenancy;
use crate::models::OrderStatus;

#[derive(Serialize)]
pub struct SalesSummary {
    period: Period,
    orders: u64,
    paid_orders: u64,
    cancelled_orders: u64,
    revenue: Decimal,
    average_ticket: Decimal,
    new_customers: u64,
    by_status: Vec<StatusCount>,
}

#[derive(Serialize)]
pub struct StatusCount {
    status: OrderStatus,
    count: i64,
}

pub async fn index(tenancy: Tenancy, Query(filters): Query<PeriodFilters>) -> laravel::Result<Json<SalesSummary>> {
    let period = authorize(&tenancy, &filters)?;

    let paid_orders = paid_orders_in(&tenancy, &period).count().await?;
    let revenue: Decimal = paid_orders_in(&tenancy, &period)
        .sum("o.grand_total")
        .await?
        .unwrap_or_default();
    let average_ticket = if paid_orders == 0 {
        Decimal::from(0)
    } else {
        (revenue.clone() / Decimal::from(paid_orders)).round(2)
    };

    let by_status = orders_in(&tenancy, &period)
        .select(("o.status", col("*").count().alias("count")))
        .group_by(["o.status"])
        .order_by("o.status")
        .get::<(OrderStatus, i64)>()
        .await?
        .into_iter()
        .map(|(status, count)| StatusCount { status, count })
        .collect::<Vec<_>>();
    let cancelled_orders = by_status
        .iter()
        .find(|row| row.status == OrderStatus::Cancelled)
        .map_or(0, |row| row.count as u64);

    let new_customers = db::table("customers")
        .filter(
            col("tenant_id").eq(tenancy.tenant_id())
                & col("created_at").ge(period.starts_at)
                & col("created_at").lt(period.ends_before),
        )
        .count()
        .await?;

    Ok(Json(SalesSummary {
        period,
        orders: by_status.iter().map(|row| row.count as u64).sum(),
        paid_orders,
        cancelled_orders,
        revenue: revenue.round(2),
        average_ticket,
        new_customers,
        by_status,
    }))
}
