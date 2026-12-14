use laravel::prelude::*;
use laravel::storage::{self, FileResponse};

use crate::http::tenancy::Tenancy;
use crate::models::{Permission, SalesDocument};

#[laravel::query]
pub struct FileChoice {
    #[validate(required, one_of("xml", "pdf", "cdr"))]
    kind: String,
}

/// The XML, PDF or CDR Nubefact sent for the document, as the zip it came in.
pub async fn show(
    tenancy: Tenancy,
    sales_document: SalesDocument,
    Query(choice): Query<FileChoice>,
) -> laravel::Result<FileResponse> {
    tenancy.ensure_owns(sales_document.tenant_id)?;
    tenancy.authorize(Permission::ViewOrders)?;

    let path = match choice.kind.as_str() {
        "xml" => sales_document.xml_path.as_deref(),
        "pdf" => sales_document.pdf_path.as_deref(),
        _ => sales_document.cdr_path.as_deref(),
    }
    .or_abort(404)?;

    Ok(storage::download(path)?.name(format!("{}-{}.zip", sales_document.full_number, choice.kind)))
}
