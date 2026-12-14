//! Collecting an order's total. Orders only see these types; the provider lives in `culqi`.

pub mod culqi;

use laravel::db;
use laravel::mail;
use laravel::model::{create, update};
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde_json::Value;

use crate::mail::OrderPaid;
use crate::models::{
    AuditAction, AuditEntity, AuditLog, Order, OrderStatus, OrderStatusChange, Payment, PaymentStatus,
};

const PROVIDER: &str = "culqi";

/// A charge the provider confirmed as collected.
#[derive(Clone, Debug)]
pub struct ConfirmedCharge {
    pub id: String,
    pub amount_in_cents: i64,
    pub currency: String,
    /// Our order, as written in the charge's metadata.
    pub order_id: Option<u64>,
    pub raw: Value,
}

pub enum ChargeOutcome {
    Paid(ConfirmedCharge),
    Declined {
        message: String,
        raw: Option<Value>,
    },
    NeedsAuthentication {
        raw: Option<Value>,
    },
    /// The provider didn't answer. Its webhook decides later.
    Unconfirmed,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PaymentResult {
    Paid,
    Processing,
    Declined(String),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Settlement {
    Paid,
    AlreadySettled,
    AmountMismatch,
    UnknownOrder,
}

/// Charges an unpaid order to a token from the provider's checkout.
pub async fn pay_order(order_id: u64, token_id: &str) -> laravel::Result<PaymentResult> {
    let payment_method = if token_id.starts_with("ype_") { "yape" } else { "card" };

    let (order, payment) = db::transaction(async |_| {
        let mut order = Order::lock(order_id).await?;

        if order.payment_status == PaymentStatus::Paid {
            invalid!(token_id => "Este pedido ya está pagado.");
        }
        if order.payment_status == PaymentStatus::Processing {
            invalid!(token_id => "Ya estamos procesando un pago de este pedido.");
        }
        let is_expired = order
            .reservation_expires_at
            .is_some_and(|expires_at| expires_at <= laravel::now().timestamp());
        if order.status != OrderStatus::PendingPayment || is_expired {
            invalid!(token_id => "Este pedido ya no se puede pagar. Haz un pedido nuevo.");
        }

        let payment = create!(Payment {
            tenant_id: order.tenant_id,
            order_id: order.id,
            provider: PROVIDER,
            payment_method,
            amount: order.grand_total.clone(),
            currency: &order.currency,
            status: PaymentStatus::Processing,
        })
        .await?;
        update!(order {
            payment_status: PaymentStatus::Processing
        })
        .await?;

        Ok((order, payment))
    })
    .await?;

    match culqi::charge(&order, token_id).await? {
        ChargeOutcome::Paid(charge) => match settle(charge, Some(payment.id)).await? {
            Settlement::Paid | Settlement::AlreadySettled => Ok(PaymentResult::Paid),
            _ => Ok(PaymentResult::Declined(
                "No pudimos confirmar el pago. Escríbenos antes de intentarlo de nuevo.".into(),
            )),
        },
        ChargeOutcome::Declined { message, raw } => {
            fail(payment.id, &message, raw).await?;
            Ok(PaymentResult::Declined(message))
        }
        ChargeOutcome::NeedsAuthentication { raw } => {
            let message = "Tu banco pide una verificación adicional que aún no está disponible. Prueba con otra tarjeta o con Yape.";
            fail(payment.id, message, raw).await?;
            Ok(PaymentResult::Declined(message.into()))
        }
        ChargeOutcome::Unconfirmed => Ok(PaymentResult::Processing),
    }
}

/// Records a failed attempt and lets the customer try again while the reservation lasts.
async fn fail(payment_id: u64, message: &str, raw: Option<Value>) -> laravel::Result<()> {
    db::transaction(async |_| {
        let mut payment = Payment::find_or_fail(payment_id).await?;
        let mut order = Order::lock(payment.order_id).await?;

        update!(payment {
            status: PaymentStatus::Failed,
            failure_message: Some(message),
            raw_response_json: raw.clone(),
        })
        .await?;

        if order.payment_status == PaymentStatus::Processing {
            update!(order {
                payment_status: PaymentStatus::Failed
            })
            .await?;
        }

        Ok(())
    })
    .await
}

/// Marks an order paid from a charge the provider confirmed. Safe to call any number of times for
/// the same charge, from the checkout and from webhooks alike.
pub async fn settle(charge: ConfirmedCharge, payment_id: Option<u64>) -> laravel::Result<Settlement> {
    let (settlement, newly_paid) = db::transaction(async |_| {
        let known = Payment::query()
            .filter(Payment::provider_payment_id.eq(&charge.id))
            .first()
            .await?;
        if known
            .as_ref()
            .is_some_and(|payment| payment.status == PaymentStatus::Paid)
        {
            return Ok((Settlement::AlreadySettled, None));
        }

        let attempt = match (known, payment_id) {
            (Some(payment), _) => Some(payment),
            (None, Some(id)) => Payment::find(id).await?,
            (None, None) => None,
        };
        let Some(order_id) = attempt.as_ref().map(|payment| payment.order_id).or(charge.order_id) else {
            return Ok((Settlement::UnknownOrder, None));
        };
        let Some(mut order) = Order::query()
            .filter(Order::id.eq(order_id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok((Settlement::UnknownOrder, None));
        };

        // The latest open attempt of the order, when the charge arrives without one (a webhook
        // after a timeout).
        let attempt = match attempt {
            Some(payment) => Some(payment),
            None => {
                Payment::query()
                    .filter(Payment::order_id.eq(order.id) & Payment::status.ne(PaymentStatus::Paid))
                    .order_by(Payment::id.desc())
                    .first()
                    .await?
            }
        };

        if charge.amount_in_cents != order.amount_in_cents() || charge.currency != order.currency {
            if let Some(mut payment) = attempt {
                update!(payment {
                    status: PaymentStatus::Failed,
                    provider_payment_id: Some(charge.id.as_str()),
                    failure_message: Some("El importe cobrado no coincide con el pedido."),
                    raw_response_json: Some(charge.raw.clone()),
                })
                .await?;
            }
            OrderStatusChange::record(
                &order,
                Some(order.status),
                order.status,
                Some(&format!(
                    "Cobro {} por un importe distinto al del pedido: revisar.",
                    charge.id
                )),
                None,
            )
            .await?;
            tracing::error!(order = order.id, charge = %charge.id, "charge amount does not match the order");

            return Ok((Settlement::AmountMismatch, None));
        }

        let now = laravel::now().timestamp();
        match attempt {
            Some(mut payment) => {
                update!(payment {
                    status: PaymentStatus::Paid,
                    provider_payment_id: Some(charge.id.as_str()),
                    failure_message: None::<String>,
                    paid_at: Some(now),
                    raw_response_json: Some(charge.raw.clone()),
                })
                .await?;
            }
            None => {
                create!(Payment {
                    tenant_id: order.tenant_id,
                    order_id: order.id,
                    provider: PROVIDER,
                    provider_payment_id: Some(charge.id.as_str()),
                    payment_method: "card",
                    amount: order.grand_total.clone(),
                    currency: &order.currency,
                    status: PaymentStatus::Paid,
                    paid_at: Some(now),
                    raw_response_json: Some(charge.raw.clone()),
                })
                .await?;
            }
        }

        if order.payment_status == PaymentStatus::Paid {
            OrderStatusChange::record(
                &order,
                Some(order.status),
                order.status,
                Some(&format!("Cobro duplicado {}: revisar devolución.", charge.id)),
                None,
            )
            .await?;
            return Ok((Settlement::AlreadySettled, None));
        }

        update!(order {
            payment_status: PaymentStatus::Paid,
            reservation_expires_at: None::<Timestamp>,
        })
        .await?;
        AuditLog::record(
            order.tenant_id,
            None,
            AuditAction::OrderPaid,
            (AuditEntity::Order, order.id),
            serde_json::json!({
                "order_number": order.order_number,
                "provider": PROVIDER,
                "charge_id": charge.id,
                "amount": order.grand_total,
            }),
        )
        .await?;

        if order.status == OrderStatus::PendingPayment {
            order
                .change_status(OrderStatus::Paid, Some("Pago confirmado por Culqi."), None)
                .await?;
            Ok((Settlement::Paid, Some(order)))
        } else {
            OrderStatusChange::record(
                &order,
                Some(order.status),
                order.status,
                Some("Pago recibido en un pedido cancelado: revisar devolución."),
                None,
            )
            .await?;
            Ok((Settlement::Paid, None))
        }
    })
    .await?;

    if let Some(order) = newly_paid {
        mail::to(order.contact_email.as_str())
            .queue(OrderPaid::new(&order).await?)
            .await?;
    }

    Ok(settlement)
}
