use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::http::tenancy::Tenancy;
use crate::models::{AuditAction, AuditEntity, CompanySettings, Permission, TaxRegime, is_valid_ruc};

#[laravel::input]
#[validate(authenticated)]
pub struct CompanyInput {
    #[validate(required.message("Ingresa la razón social."), max_length(200))]
    legal_name: String,
    #[validate(max_length(200))]
    trade_name: Option<String>,
    #[validate(required.message("Ingresa el RUC."))]
    ruc: String,
    #[validate(required.message("Ingresa el domicilio fiscal."), max_length(300))]
    fiscal_address: String,
    #[validate(regex(r"\A[0-9]{6}\z").message("El ubigeo tiene 6 dígitos."))]
    ubigeo: Option<String>,
    #[validate(invalid = "Elige un régimen válido.")]
    tax_regime: Option<TaxRegime>,
    #[validate(
        required.message("Ingresa la tasa de IGV."),
        min_value(0).message("La tasa no puede ser negativa."),
        max_value(100).message("La tasa no puede pasar de 100."),
    )]
    igv_rate: Decimal,
}

#[derive(Serialize)]
pub struct CompanyResource {
    legal_name: String,
    trade_name: Option<String>,
    ruc: String,
    fiscal_address: String,
    ubigeo: Option<String>,
    tax_regime: Option<TaxRegime>,
    igv_rate: Decimal,
    invoice_provider: Option<String>,
}

impl From<CompanySettings> for CompanyResource {
    fn from(settings: CompanySettings) -> Self {
        Self {
            legal_name: settings.legal_name,
            trade_name: settings.trade_name,
            ruc: settings.ruc,
            fiscal_address: settings.fiscal_address,
            ubigeo: settings.ubigeo,
            tax_regime: settings.tax_regime,
            igv_rate: settings.igv_rate,
            invoice_provider: settings.invoice_provider,
        }
    }
}

/// The store's settings, or `null` until someone fills them in.
pub async fn show(tenancy: Tenancy) -> laravel::Result<Json<Option<CompanyResource>>> {
    tenancy.authorize(Permission::ManageCompany)?;

    let settings = CompanySettings::query()
        .filter(CompanySettings::tenant_id.eq(tenancy.tenant_id()))
        .first()
        .await?;

    Ok(Json(settings.map(CompanyResource::from)))
}

pub async fn update(tenancy: Tenancy, Valid(input): Valid<CompanyInput>) -> laravel::Result<Json<CompanyResource>> {
    tenancy.authorize(Permission::ManageCompany)?;

    let ruc = input.ruc.trim().to_string();
    if !is_valid_ruc(&ruc) {
        invalid!(ruc => "El RUC no es válido: revisa los 11 dígitos.");
    }
    let clean = |value: Option<String>| {
        value
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    };
    let legal_name = input.legal_name.trim().to_string();
    let trade_name = clean(input.trade_name);
    let fiscal_address = input.fiscal_address.trim().to_string();
    let ubigeo = clean(input.ubigeo);

    let existing = CompanySettings::query()
        .filter(CompanySettings::tenant_id.eq(tenancy.tenant_id()))
        .first()
        .await?;

    let settings = match existing {
        Some(mut settings) => {
            update!(settings {
                legal_name,
                trade_name,
                ruc,
                fiscal_address,
                ubigeo,
                tax_regime: input.tax_regime,
                igv_rate: input.igv_rate,
            })
            .await?;
            settings
        }
        None => {
            create!(CompanySettings {
                tenant_id: tenancy.tenant_id(),
                legal_name,
                trade_name,
                ruc,
                fiscal_address,
                ubigeo,
                tax_regime: input.tax_regime,
                igv_rate: input.igv_rate,
            })
            .await?
        }
    };
    tenancy
        .audit(
            AuditAction::CompanySettingsChanged,
            (AuditEntity::CompanySettings, settings.id),
            serde_json::json!({
                "ruc": settings.ruc,
                "legal_name": settings.legal_name,
                "tax_regime": settings.tax_regime,
                "igv_rate": settings.igv_rate,
            }),
        )
        .await?;

    Ok(Json(settings.into()))
}
