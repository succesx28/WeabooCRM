use laravel::db::{self, col};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use serde::Serialize;

use super::{PeriodFilters, authorize, paid_orders_in};
use crate::http::tenancy::Tenancy;

const LIMIT: u64 = 10;

#[derive(Serialize)]
pub struct CustomerSales {
    customer_id: u64,
    name: String,
    orders: i64,
    revenue: Decimal,
}

/// The customers who spent the most in the period.
pub async fn index(
    tenancy: Tenancy,
    Query(filters): Query<PeriodFilters>,
) -> laravel::Result<Json<Vec<CustomerSales>>> {
    let period = authorize(&tenancy, &filters)?;

    let customers = paid_orders_in(&tenancy, &period)
        .select((
            "o.customer_id",
            col("o.billing_name").max().alias("name"),
            col("*").count().alias("orders"),
            col("o.grand_total").sum().alias("revenue"),
        ))
        .group_by(["o.customer_id"])
        .order_by(db::raw!("revenue").desc())
        .limit(LIMIT)
        .get::<(u64, String, i64, Decimal)>()
        .await?
        .into_iter()
        .map(|(customer_id, name, orders, revenue)| CustomerSales {
            customer_id,
            name,
            orders,
            revenue,
        })
        .collect();

    Ok(Json(customers))
}
