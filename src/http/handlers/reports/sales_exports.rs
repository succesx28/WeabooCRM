use laravel::http::Download;
use laravel::prelude::*;

use super::{PeriodFilters, authorize};
use crate::http::tenancy::Tenancy;
use crate::models::{Order, OrderStatus, PaymentStatus};

/// The collected sales of the period as a CSV for Excel, one order per row.
pub async fn index(tenancy: Tenancy, Query(filters): Query<PeriodFilters>) -> laravel::Result<Download> {
    let period = authorize(&tenancy, &filters)?;

    let orders = Order::query()
        .filter(
            Order::tenant_id.eq(tenancy.tenant_id())
                & Order::payment_status.eq(PaymentStatus::Paid)
                & Order::created_at.ge(period.starts_at)
                & Order::created_at.lt(period.ends_before),
        )
        .order_by(Order::id)
        .get()
        .await?;

    // The byte order mark makes Excel read the file as UTF-8, so accents survive.
    let mut csv = String::from("\u{feff}");
    push_row(
        &mut csv,
        &[
            "Pedido",
            "Fecha",
            "Cliente",
            "Documento",
            "Número",
            "Comprobante",
            "Estado",
            "Subtotal",
            "Envío",
            "Total",
        ],
    );
    for order in &orders {
        let placed = order
            .created_at
            .in_tz("America/Lima")?
            .strftime("%d/%m/%Y %H:%M")
            .to_string();
        let document_type = serde_json::to_value(order.billing_document_type)?;
        let receipt_type = serde_json::to_value(order.receipt_type)?;
        push_row(
            &mut csv,
            &[
                &order.order_number,
                &placed,
                &order.billing_name,
                document_type.as_str().unwrap_or_default(),
                &order.billing_document_number,
                receipt_type.as_str().unwrap_or_default(),
                status_label(order.status),
                &order.subtotal.to_string(),
                &order.shipping_total.to_string(),
                &order.grand_total.to_string(),
            ],
        );
    }

    Ok(Download::new(
        format!("ventas-{}-a-{}.csv", period.from, period.to),
        csv,
    ))
}

fn push_row(csv: &mut String, cells: &[&str]) {
    let row: Vec<String> = cells.iter().map(|cell| cell_text(cell)).collect();
    csv.push_str(&row.join(","));
    csv.push_str("\r\n");
}

/// Quotes a cell, and defuses text Excel would run as a formula (a customer named "=HYPERLINK(…)").
fn cell_text(cell: &str) -> String {
    let defused = if cell.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{cell}")
    } else {
        cell.to_string()
    };

    format!("\"{}\"", defused.replace('"', "\"\""))
}

fn status_label(status: OrderStatus) -> &'static str {
    match status {
        OrderStatus::PendingPayment => "Pendiente de pago",
        OrderStatus::Paid => "Pagado",
        OrderStatus::Preparing => "En preparación",
        OrderStatus::ReadyForDelivery => "Listo para entrega",
        OrderStatus::OutForDelivery => "En camino",
        OrderStatus::Delivered => "Entregado",
        OrderStatus::Cancelled => "Cancelado",
        OrderStatus::Refunded => "Reembolsado",
    }
}
