use laravel::db;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use super::deliveries::{DeliveryResource, ensure_can_work, find};
use crate::http::tenancy::Tenancy;
use crate::models::{AuditAction, AuditEntity, Delivery, DeliveryStatus, Order, OrderStatus};

#[laravel::input]
#[validate(authenticated)]
pub struct DeliveryUpdate {
    #[validate(
        required.message("Elige qué pasó con la entrega."),
        one_of("on_the_way", "delivered", "failed").message("Elige en camino, entregada o no se pudo entregar.")
    )]
    status: DeliveryStatus,
    #[validate(
        required_if(status, "failed").message("Cuenta qué pasó para reprogramarla."),
        max_length(500)
    )]
    notes: Option<String>,
}

/// What the operator reports from the road: leaving, delivered, or could not deliver.
///
/// A failed delivery sends the order back to "ready for delivery", so it can be rescheduled and go
/// out again.
pub async fn store(
    tenancy: Tenancy,
    delivery: Delivery,
    Valid(input): Valid<DeliveryUpdate>,
) -> laravel::Result<Json<DeliveryResource>> {
    let order = ensure_can_work(&tenancy, &delivery).await?;
    let delivery_id = delivery.id;
    let notes = input
        .notes
        .as_deref()
        .map(str::trim)
        .filter(|notes| !notes.is_empty())
        .map(str::to_string);

    let (from, to, comment) = match input.status {
        DeliveryStatus::OnTheWay => (OrderStatus::ReadyForDelivery, OrderStatus::OutForDelivery, None),
        DeliveryStatus::Delivered => (OrderStatus::OutForDelivery, OrderStatus::Delivered, notes.clone()),
        _ => (
            OrderStatus::OutForDelivery,
            OrderStatus::ReadyForDelivery,
            notes.as_ref().map(|notes| format!("No se pudo entregar: {notes}")),
        ),
    };

    db::transaction(async |_| {
        let mut order = Order::lock(order.id).await?;
        if order.status != from {
            invalid!(status => match input.status {
                DeliveryStatus::OnTheWay => "El pedido aún no está listo para salir.",
                _ => "El pedido no está en camino.",
            });
        }

        order
            .change_status(to, comment.as_deref(), Some(tenancy.user.id))
            .await?;

        let mut delivery = delivery;
        let delivery_notes = notes.clone().or(delivery.delivery_notes.clone());
        update!(delivery {
            delivery_status: input.status,
            delivery_notes,
        })
        .await?;

        Ok(())
    })
    .await?;

    tenancy
        .audit(
            AuditAction::OrderStatusChanged,
            (AuditEntity::Order, order.id),
            serde_json::json!({
                "order_number": order.order_number,
                "from": from,
                "to": to,
                "comment": comment,
            }),
        )
        .await?;

    Ok(Json(find(delivery_id).await?))
}
