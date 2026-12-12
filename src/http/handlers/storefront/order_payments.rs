use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use super::ensure_open;
use super::orders::placed_in_this_session;
use crate::models::{Order, Tenant};
use crate::payments::{PaymentResult, culqi, pay_order};

#[laravel::input]
#[validate(anyone)]
pub struct NewPayment {
    /// A card (`tkn_…`) or Yape (`ype_…`) token from Culqi's checkout. Never card data itself.
    #[validate(
        required.message("No se pudo iniciar el pago. Inténtalo de nuevo."),
        regex(r"\A(tkn|ype)_(test|live)_[A-Za-z0-9]+\z").message("No se pudo iniciar el pago. Inténtalo de nuevo.")
    )]
    token_id: String,
}

#[derive(Serialize)]
pub struct PaymentReply {
    status: &'static str,
}

pub async fn store(
    tenant: Tenant,
    session: Session,
    order: Order,
    Valid(input): Valid<NewPayment>,
) -> laravel::Result<(StatusCode, Json<PaymentReply>)> {
    ensure_open(&tenant)?;

    if order.tenant_id != tenant.id || !placed_in_this_session(&session, order.id) {
        return Err(laravel::abort(404));
    }
    if !culqi::is_enabled() {
        invalid!(token_id => "Los pagos en línea no están disponibles en este momento.");
    }

    match pay_order(order.id, &input.token_id).await? {
        PaymentResult::Paid => Ok((StatusCode::OK, Json(PaymentReply { status: "paid" }))),
        PaymentResult::Processing => Ok((StatusCode::ACCEPTED, Json(PaymentReply { status: "processing" }))),
        PaymentResult::Declined(message) => invalid!(token_id => message),
    }
}
