use laravel::db;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use super::sales_documents::{DocumentResource, load};
use crate::billing;
use crate::http::tenancy::Tenancy;
use crate::models::{AuditAction, AuditEntity, Permission, SalesDocument, SalesDocumentType, VoidStatus};

#[laravel::input]
#[validate(authenticated)]
pub struct NewVoid {
    #[validate(required.message("Indica el motivo de la anulación."), max_length(100))]
    reason: String,
}

/// Voids a document. An internal note is voided at once; its number stays used, so the sequence
/// keeps no gaps. An invoice or receipt SUNAT accepted is voided through a low notice (comunicación
/// de baja) sent to Nubefact, and counts as voided only once SUNAT accepts the notice.
pub async fn store(
    tenancy: Tenancy,
    sales_document: SalesDocument,
    Valid(input): Valid<NewVoid>,
) -> laravel::Result<Json<DocumentResource>> {
    tenancy.ensure_owns(sales_document.tenant_id)?;
    tenancy.authorize(Permission::ManageOrders)?;

    let reason = input.reason.trim().to_string();
    if reason.is_empty() {
        invalid!(reason => "Indica el motivo de la anulación.");
    }

    let electronic = sales_document.document_type.is_electronic();
    if electronic && billing::credentials(sales_document.tenant_id).await?.is_none() {
        invalid!(reason => "Configura la RUTA y el TOKEN de Nubefact en Empresa y documentos.");
    }

    db::transaction(async |_| {
        let mut document = SalesDocument::query()
            .lock_for_update()
            .find_or_fail(sales_document.id)
            .await?;

        if document.is_voided() {
            invalid!(reason => "El documento ya está anulado.");
        }

        if !electronic {
            return update!(document {
                voided_at: Some(laravel::now().timestamp()),
                voided_by: Some(tenancy.user.id),
                void_reason: Some(reason.clone()),
            })
            .await;
        }

        if !matches!(
            document.document_type,
            SalesDocumentType::Invoice | SalesDocumentType::Receipt
        ) {
            invalid!(reason => "Este documento no se anula desde aquí.");
        }
        if document.void_status == Some(VoidStatus::Pending) {
            invalid!(reason => "La baja ya fue enviada; espera la respuesta de SUNAT.");
        }
        if !document.is_correctable() {
            invalid!(reason => "Solo se da de baja un comprobante que SUNAT aceptó.");
        }
        if has_standing_credit_note(document.id).await? {
            invalid!(reason => "Este comprobante ya tiene una nota de crédito.");
        }

        update!(document {
            voided_by: Some(tenancy.user.id),
            void_reason: Some(reason.clone()),
            void_status: Some(VoidStatus::Pending),
            void_message: None::<String>,
            void_requested_at: Some(laravel::now().timestamp()),
        })
        .await
    })
    .await?;

    tenancy
        .audit(
            AuditAction::DocumentVoided,
            (AuditEntity::SalesDocument, sales_document.id),
            serde_json::json!({
                "full_number": sales_document.full_number,
                "reason": reason,
                "low_notice": electronic,
            }),
        )
        .await?;

    if electronic {
        billing::request_void(sales_document.id).await?;
    }

    Ok(Json(DocumentResource::new(load(sales_document.id).await?, false)))
}

pub async fn has_standing_credit_note(document_id: u64) -> laravel::Result<bool> {
    Ok(SalesDocument::query()
        .filter(SalesDocument::related_document_id.eq(document_id))
        .get()
        .await?
        .iter()
        .any(SalesDocument::is_standing))
}
