use laravel::prelude::*;
use laravel::validation::invalid;

use super::sales_documents::{DocumentResource, load};
use crate::billing;
use crate::http::tenancy::Tenancy;
use crate::models::{Permission, SalesDocument};

/// Checks the document, or its low notice, with Nubefact again, resending it under the same number
/// when Nubefact never got it or answered with an error.
pub async fn store(tenancy: Tenancy, sales_document: SalesDocument) -> laravel::Result<Json<DocumentResource>> {
    tenancy.ensure_owns(sales_document.tenant_id)?;
    tenancy.authorize(Permission::ManageOrders)?;

    if sales_document.awaits_void() {
        billing::refresh_void(sales_document.id).await?;
    } else if sales_document.document_type.is_electronic() && sales_document.awaits_provider() {
        billing::refresh(sales_document.id).await?;
    } else {
        invalid!(document => "Este documento no está esperando respuesta del proveedor.");
    }

    Ok(Json(DocumentResource::new(load(sales_document.id).await?, false)))
}
