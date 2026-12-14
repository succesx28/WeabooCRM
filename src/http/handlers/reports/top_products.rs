use laravel::db::{self, col};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use serde::Serialize;

use super::{PeriodFilters, authorize, paid_orders_in};
use crate::http::tenancy::Tenancy;

const LIMIT: u64 = 10;

#[derive(Serialize)]
pub struct ProductSales {
    product_id: u64,
    product_name: String,
    units: Decimal,
    revenue: Decimal,
}

/// The products that brought in the most in the period.
pub async fn index(tenancy: Tenancy, Query(filters): Query<PeriodFilters>) -> laravel::Result<Json<Vec<ProductSales>>> {
    let period = authorize(&tenancy, &filters)?;

    let products = paid_orders_in(&tenancy, &period)
        .join("order_items as i", col("i.order_id").eq(col("o.id")))
        .select((
            "i.product_id",
            col("i.product_name_snapshot").max().alias("product_name"),
            col("i.quantity").sum().alias("units"),
            col("i.line_total").sum().alias("revenue"),
        ))
        .group_by(["i.product_id"])
        .order_by(db::raw!("revenue").desc())
        .limit(LIMIT)
        .get::<(u64, String, Decimal, Decimal)>()
        .await?
        .into_iter()
        .map(|(product_id, product_name, units, revenue)| ProductSales {
            product_id,
            product_name,
            units,
            revenue,
        })
        .collect();

    Ok(Json(products))
}
