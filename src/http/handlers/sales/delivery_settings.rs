use laravel::db;
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::tenancy::Tenancy;
use crate::models::{DeliveryRules, DeliverySettings, Permission};

#[laravel::input]
#[validate(authenticated)]
pub struct DeliveryRulesInput {
    #[validate(
        required.message("Indica con cuántos días de anticipación se entrega."),
        min_value(0).message("No puede ser negativo."),
        max_value(30).message("Como máximo 30 días.")
    )]
    min_days_ahead: i32,
    #[validate(
        required.message("Indica hasta cuántos días adelante se puede elegir."),
        min_value(1).message("Al menos 1 día."),
        max_value(60).message("Como máximo 60 días.")
    )]
    max_days_ahead: i32,
    #[serde(default)]
    closed_weekdays: Vec<i8>,
    #[validate(min_value(1).message("Al menos 1 pedido por horario."), max_value(1000))]
    slot_capacity: Option<i32>,
    #[validate(
        required.message("Indica el costo de envío (0 si es gratis)."),
        min_value(0).message("No puede ser negativo.")
    )]
    shipping_cost: Decimal,
    #[validate(min_value(0).message("No puede ser negativo."))]
    free_shipping_from: Option<Decimal>,
}

pub async fn show(tenancy: Tenancy) -> laravel::Result<Json<DeliveryRules>> {
    tenancy.authorize(Permission::ManageCompany)?;

    Ok(Json(DeliveryRules::of(tenancy.tenant_id()).await?))
}

pub async fn update(tenancy: Tenancy, Valid(input): Valid<DeliveryRulesInput>) -> laravel::Result<Json<DeliveryRules>> {
    tenancy.authorize(Permission::ManageCompany)?;

    if input.max_days_ahead < input.min_days_ahead {
        invalid!(max_days_ahead => "Debe ser mayor o igual a la anticipación mínima.");
    }
    let mut closed_weekdays = input.closed_weekdays;
    closed_weekdays.sort_unstable();
    closed_weekdays.dedup();
    if closed_weekdays.iter().any(|day| !(1..=7).contains(day)) {
        invalid!(closed_weekdays => "Elige días de lunes a domingo.");
    }
    if closed_weekdays.len() == 7 {
        invalid!(closed_weekdays => "Deja al menos un día con entregas.");
    }

    let closed_weekdays = db::Json(closed_weekdays);
    let existing = DeliverySettings::query()
        .filter(DeliverySettings::tenant_id.eq(tenancy.tenant_id()))
        .first()
        .await?;
    match existing {
        Some(mut settings) => {
            update!(settings {
                min_days_ahead: input.min_days_ahead,
                max_days_ahead: input.max_days_ahead,
                closed_weekdays,
                slot_capacity: input.slot_capacity,
                shipping_cost: input.shipping_cost,
                free_shipping_from: input.free_shipping_from,
            })
            .await?;
        }
        None => {
            create!(DeliverySettings {
                tenant_id: tenancy.tenant_id(),
                min_days_ahead: input.min_days_ahead,
                max_days_ahead: input.max_days_ahead,
                closed_weekdays,
                slot_capacity: input.slot_capacity,
                shipping_cost: input.shipping_cost,
                free_shipping_from: input.free_shipping_from,
            })
            .await?;
        }
    }

    Ok(Json(DeliveryRules::of(tenancy.tenant_id()).await?))
}
