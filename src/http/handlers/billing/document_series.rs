use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::{Sometimes, invalid};
use serde::Serialize;

use crate::http::tenancy::Tenancy;
use crate::models::{DocumentSeries, Permission, SalesDocumentType};

#[laravel::input]
#[validate(authenticated)]
pub struct NewSeries {
    #[validate(required.message("Elige el tipo de documento."), invalid = "Elige un tipo válido.")]
    document_type: SalesDocumentType,
    #[transform(uppercase)]
    #[validate(required.message("Ingresa la serie."))]
    series: String,
    /// Where numbering starts, for a store that already issued documents elsewhere.
    #[validate(min_value(1).message("El correlativo empieza en 1 o más."), max_value(99999999))]
    next_correlative: Option<u32>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct SeriesChanges {
    is_active: Sometimes<bool>,
}

#[derive(Serialize)]
pub struct SeriesResource {
    id: u64,
    document_type: SalesDocumentType,
    series: String,
    next_correlative: u32,
    is_active: bool,
    created_at: Timestamp,
}

impl From<DocumentSeries> for SeriesResource {
    fn from(series: DocumentSeries) -> Self {
        Self {
            id: series.id,
            document_type: series.document_type,
            series: series.series,
            next_correlative: series.next_correlative,
            is_active: series.is_active,
            created_at: series.created_at,
        }
    }
}

pub async fn index(tenancy: Tenancy) -> laravel::Result<Json<Vec<SeriesResource>>> {
    tenancy.authorize(Permission::ManageCompany)?;

    let series = DocumentSeries::query()
        .filter(DocumentSeries::tenant_id.eq(tenancy.tenant_id()))
        .order_by(DocumentSeries::id)
        .get()
        .await?;

    Ok(Json(series.into_iter().map(SeriesResource::from).collect()))
}

pub async fn store(
    tenancy: Tenancy,
    Valid(input): Valid<NewSeries>,
) -> laravel::Result<(StatusCode, Json<SeriesResource>)> {
    tenancy.authorize(Permission::ManageCompany)?;

    let series = input.series.trim().to_string();
    if let Some(message) = input.document_type.series_error(&series) {
        invalid!(series => message);
    }
    let taken = DocumentSeries::query()
        .filter(
            DocumentSeries::tenant_id.eq(tenancy.tenant_id())
                & DocumentSeries::document_type.eq(input.document_type)
                & DocumentSeries::series.eq(&series),
        )
        .exists()
        .await?;
    if taken {
        invalid!(series => "Esa serie ya está registrada.");
    }

    let created = create!(DocumentSeries {
        tenant_id: tenancy.tenant_id(),
        document_type: input.document_type,
        series,
        next_correlative: input.next_correlative.unwrap_or(1),
    })
    .await?;

    Ok((StatusCode::CREATED, Json(created.into())))
}

/// Only switches a series on or off: its numbering never goes back.
pub async fn update(
    tenancy: Tenancy,
    mut document_series: DocumentSeries,
    Valid(input): Valid<SeriesChanges>,
) -> laravel::Result<Json<SeriesResource>> {
    tenancy.ensure_owns(document_series.tenant_id)?;
    tenancy.authorize(Permission::ManageCompany)?;

    if let Some(&is_active) = input.is_active.present() {
        update!(document_series { is_active }).await?;
    }

    Ok(Json(document_series.into()))
}
