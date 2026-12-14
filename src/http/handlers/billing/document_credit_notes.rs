use laravel::db;
use laravel::db::Json as JsonColumn;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use super::document_voids::has_standing_credit_note;
use super::sales_documents::{DocumentResource, load};
use crate::billing;
use crate::http::handlers::crm::leads::today;
use crate::http::tenancy::Tenancy;
use crate::models::{
    AuditAction, AuditEntity, CreditNoteReason, CreditedDocument, DocumentSeries, Permission, SalesDocument,
    SalesDocumentType, SunatStatus,
};

#[laravel::input]
#[validate(authenticated)]
pub struct NewCreditNote {
    #[validate(required.message("Elige el motivo."), invalid = "Elige un motivo válido.")]
    reason: CreditNoteReason,
    #[validate(required.message("Describe el motivo de la nota de crédito."), max_length(250))]
    description: String,
}

/// Issues a credit note that undoes a whole invoice or receipt SUNAT accepted. It repeats the
/// corrected document's lines and amounts, and frees the order for a new invoice or receipt.
pub async fn store(
    tenancy: Tenancy,
    sales_document: SalesDocument,
    Valid(input): Valid<NewCreditNote>,
) -> laravel::Result<(StatusCode, Json<DocumentResource>)> {
    tenancy.ensure_owns(sales_document.tenant_id)?;
    tenancy.authorize(Permission::ManageOrders)?;

    let description = input.description.trim().to_string();
    if description.is_empty() {
        invalid!(description => "Describe el motivo de la nota de crédito.");
    }
    if billing::credentials(sales_document.tenant_id).await?.is_none() {
        invalid!(reason => "Configura la RUTA y el TOKEN de Nubefact en Empresa y documentos.");
    }

    let note_id = db::transaction(async |_| {
        let original = SalesDocument::query()
            .lock_for_update()
            .find_or_fail(sales_document.id)
            .await?;

        if !original.is_correctable() {
            invalid!(reason => "Solo se emite para una factura o boleta que SUNAT aceptó y que no está dada de baja.");
        }
        if input.reason == CreditNoteReason::RucError && original.document_type != SalesDocumentType::Invoice {
            invalid!(reason => "El error en el RUC solo aplica a facturas.");
        }
        if has_standing_credit_note(original.id).await? {
            invalid!(reason => "Este comprobante ya tiene una nota de crédito.");
        }

        let prefix = original.series.chars().next();
        let (series, correlative) =
            DocumentSeries::take_number(original.tenant_id, SalesDocumentType::CreditNote, prefix).await?;

        let mut snapshot = original.snapshot_json.0.clone();
        snapshot.credits = Some(CreditedDocument {
            document_type: original.document_type,
            series: original.series.clone(),
            correlative: original.correlative,
            full_number: original.full_number.clone(),
            reason: input.reason,
            description: description.clone(),
        });

        let note = create!(SalesDocument {
            tenant_id: original.tenant_id,
            order_id: original.order_id,
            customer_id: original.customer_id,
            document_type: SalesDocumentType::CreditNote,
            full_number: format!("{series}-{correlative:08}"),
            series,
            correlative,
            issue_date: today()?,
            currency: &original.currency,
            subtotal: original.subtotal.clone(),
            tax_total: original.tax_total.clone(),
            total: original.total.clone(),
            snapshot_json: JsonColumn(snapshot),
            sunat_status: Some(SunatStatus::PendingSubmission),
            created_by: Some(tenancy.user.id),
            related_document_id: Some(original.id),
        })
        .await?;

        Ok(note.id)
    })
    .await?;

    let note = SalesDocument::find_or_fail(note_id).await?;
    tenancy
        .audit(
            AuditAction::DocumentIssued,
            (AuditEntity::SalesDocument, note.id),
            serde_json::json!({
                "document_type": note.document_type,
                "full_number": note.full_number,
                "credits": sales_document.full_number,
                "reason": input.reason,
                "total": note.total,
            }),
        )
        .await?;

    billing::submit(note.id).await?;

    Ok((
        StatusCode::CREATED,
        Json(DocumentResource::new(load(note_id).await?, false)),
    ))
}
