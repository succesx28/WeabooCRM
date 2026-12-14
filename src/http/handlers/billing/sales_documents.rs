use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::Serialize;

use crate::http::tenancy::Tenancy;
use crate::models::{
    CreditedDocument, DocumentSnapshot, Permission, SalesDocument, SalesDocumentType, SunatStatus, VoidStatus,
};

#[derive(Serialize)]
pub struct DocumentResource {
    id: u64,
    order_id: u64,
    document_type: SalesDocumentType,
    full_number: String,
    issue_date: Date,
    currency: String,
    subtotal: Decimal,
    tax_total: Decimal,
    total: Decimal,
    sunat_status: Option<SunatStatus>,
    provider_message: Option<String>,
    provider_link: Option<String>,
    has_xml: bool,
    has_pdf: bool,
    has_cdr: bool,
    creator_name: Option<String>,
    voided_at: Option<Timestamp>,
    voider_name: Option<String>,
    void_reason: Option<String>,
    void_status: Option<VoidStatus>,
    void_message: Option<String>,
    related_document_id: Option<u64>,
    /// For a credit note: what it corrects and why.
    credits: Option<CreditedDocument>,
    /// An invoice or receipt a low notice or a credit note may still correct.
    is_correctable: bool,
    created_at: Timestamp,
    /// Only on the document's own page.
    #[serde(skip_serializing_if = "Option::is_none")]
    snapshot: Option<DocumentSnapshot>,
}

impl DocumentResource {
    /// `document` must come with its creator and voider loaded.
    pub fn new(document: SalesDocument, with_snapshot: bool) -> Self {
        Self {
            creator_name: document.creator.as_ref().map(|user| user.name.clone()),
            voider_name: document.voider.as_ref().map(|user| user.name.clone()),
            snapshot: with_snapshot.then(|| document.snapshot_json.0.clone()),
            credits: document.snapshot_json.0.credits.clone(),
            is_correctable: document.is_correctable(),
            id: document.id,
            order_id: document.order_id,
            document_type: document.document_type,
            full_number: document.full_number,
            issue_date: document.issue_date,
            currency: document.currency,
            subtotal: document.subtotal,
            tax_total: document.tax_total,
            total: document.total,
            sunat_status: document.sunat_status,
            has_xml: document.xml_path.is_some(),
            has_pdf: document.pdf_path.is_some(),
            has_cdr: document.cdr_path.is_some(),
            provider_message: document.provider_message,
            provider_link: document.provider_link,
            voided_at: document.voided_at,
            void_reason: document.void_reason,
            void_status: document.void_status,
            void_message: document.void_message,
            related_document_id: document.related_document_id,
            created_at: document.created_at,
        }
    }
}

pub async fn show(tenancy: Tenancy, sales_document: SalesDocument) -> laravel::Result<Json<DocumentResource>> {
    tenancy.ensure_owns(sales_document.tenant_id)?;
    tenancy.authorize(Permission::ViewOrders)?;

    Ok(Json(DocumentResource::new(load(sales_document.id).await?, true)))
}

pub async fn load(id: u64) -> laravel::Result<SalesDocument> {
    SalesDocument::query()
        .with((SalesDocument::creator, SalesDocument::voider))
        .find_or_fail(id)
        .await
}
