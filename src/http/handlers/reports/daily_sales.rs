use std::collections::HashMap;

use laravel::db::{self, col};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::ToSpan;
use laravel::time::civil::Date;
use serde::Serialize;

use super::{PeriodFilters, authorize, paid_orders_in};
use crate::http::tenancy::Tenancy;

#[derive(Serialize)]
pub struct DaySales {
    day: Date,
    orders: i64,
    revenue: Decimal,
}

/// Collected sales per day of the period, with the quiet days included as zeros.
pub async fn index(tenancy: Tenancy, Query(filters): Query<PeriodFilters>) -> laravel::Result<Json<Vec<DaySales>>> {
    let period = authorize(&tenancy, &filters)?;

    // Lima keeps UTC-5 all year, with no daylight saving, so a fixed shift finds the local day.
    let local_day = || db::raw!("date(date_sub(o.created_at, interval 5 hour))");
    let rows: HashMap<Date, (i64, Decimal)> = paid_orders_in(&tenancy, &period)
        .select((
            local_day().alias("day"),
            col("*").count().alias("orders"),
            col("o.grand_total").sum().alias("revenue"),
        ))
        .group_by([local_day()])
        .get::<(Date, i64, Decimal)>()
        .await?
        .into_iter()
        .map(|(day, orders, revenue)| (day, (orders, revenue)))
        .collect();

    let mut days = Vec::new();
    let mut day = period.from;
    while day <= period.to {
        let (orders, revenue) = rows.get(&day).cloned().unwrap_or((0, Decimal::from(0)));
        days.push(DaySales { day, orders, revenue });
        day = day.checked_add(1.day())?;
    }

    Ok(Json(days))
}
