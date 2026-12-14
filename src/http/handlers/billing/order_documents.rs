use laravel::db;
use laravel::db::Json as JsonColumn;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use super::sales_documents::{DocumentResource, load};
use crate::billing;
use crate::http::handlers::catalog::products::DEFAULT_VARIANT;
use crate::http::handlers::crm::leads::today;
use crate::http::tenancy::Tenancy;
use crate::models::{
    AuditAction, AuditEntity, CompanySettings, Delivery, DocumentSeries, DocumentSnapshot, DocumentType, GuideDetails,
    Issuer, Order, OrderItem, OrderStatus, Permission, ReceiptType, Receiver, SalesDocument, SalesDocumentType,
    SnapshotLine, SunatStatus, TaxRegime, Tenant,
};

#[laravel::input]
#[validate(authenticated)]
pub struct NewDocument {
    #[validate(required.message("Elige el tipo de documento."), invalid = "Elige un tipo de documento válido.")]
    document_type: SalesDocumentType,
}

pub async fn index(tenancy: Tenancy, order: Order) -> laravel::Result<Json<Vec<DocumentResource>>> {
    tenancy.ensure_owns(order.tenant_id)?;
    tenancy.authorize(Permission::ViewOrders)?;

    let documents = SalesDocument::query()
        .with((SalesDocument::creator, SalesDocument::voider))
        .filter(SalesDocument::order_id.eq(order.id))
        .order_by(SalesDocument::id.desc())
        .get()
        .await?;

    Ok(Json(
        documents
            .into_iter()
            .map(|document| DocumentResource::new(document, false))
            .collect(),
    ))
}

/// Issues a receipt, an invoice or an internal dispatch note for the order. Remission guides need
/// transport details and come through `order_delivery_guides`.
pub async fn store(
    tenancy: Tenancy,
    order: Order,
    Valid(input): Valid<NewDocument>,
) -> laravel::Result<(StatusCode, Json<DocumentResource>)> {
    tenancy.ensure_owns(order.tenant_id)?;
    tenancy.authorize(Permission::ManageOrders)?;

    match input.document_type {
        SalesDocumentType::DeliveryGuide => {
            invalid!(document_type => "La guía de remisión se emite con sus datos de traslado.");
        }
        SalesDocumentType::CreditNote => {
            invalid!(document_type => "La nota de crédito se emite desde el comprobante que corrige.");
        }
        _ => {}
    }

    issue(&tenancy, &order, input.document_type, None).await
}

/// Issues a document for the order. Asking again while one stands returns that one, so a retried
/// request never takes a second number. Electronic documents go to Nubefact right after their
/// number is saved.
pub async fn issue(
    tenancy: &Tenancy,
    order: &Order,
    document_type: SalesDocumentType,
    guide: Option<GuideDetails>,
) -> laravel::Result<(StatusCode, Json<DocumentResource>)> {
    let electronic = document_type.is_electronic();
    let company = CompanySettings::query()
        .filter(CompanySettings::tenant_id.eq(order.tenant_id))
        .first()
        .await?;

    if electronic {
        let Some(company) = &company else {
            invalid!(document_type => "Completa los datos tributarios en Empresa y documentos.");
        };
        if billing::credentials(order.tenant_id).await?.is_none() {
            invalid!(document_type => "Configura la RUTA y el TOKEN de Nubefact en Empresa y documentos.");
        }
        match document_type {
            SalesDocumentType::Receipt if order.receipt_type != ReceiptType::Boleta => {
                invalid!(document_type => "El cliente pidió factura para este pedido.");
            }
            SalesDocumentType::Invoice if order.receipt_type != ReceiptType::Factura => {
                invalid!(document_type => "El cliente pidió boleta para este pedido.");
            }
            SalesDocumentType::Invoice if order.billing_document_type != DocumentType::Ruc => {
                invalid!(document_type => "La factura necesita el RUC del cliente.");
            }
            SalesDocumentType::Invoice if company.tax_regime == Some(TaxRegime::NuevoRus) => {
                invalid!(document_type => "En el Nuevo RUS no se emiten facturas.");
            }
            _ => {}
        }
    }

    let (status, document_id) = db::transaction(async |_| {
        let order = Order::lock(order.id).await?;

        use OrderStatus::*;
        if !matches!(
            order.status,
            Paid | Preparing | ReadyForDelivery | OutForDelivery | Delivered
        ) {
            invalid!(document_type => "Solo se emite para pedidos pagados y no cancelados.");
        }

        // A sale gets one receipt or one invoice, never both.
        let competing = match document_type {
            SalesDocumentType::Receipt | SalesDocumentType::Invoice => {
                vec![SalesDocumentType::Receipt, SalesDocumentType::Invoice]
            }
            other => vec![other],
        };
        // A document a standing credit note undoes no longer holds the sale.
        let credited: Vec<u64> = SalesDocument::query()
            .filter(
                SalesDocument::order_id.eq(order.id) & SalesDocument::document_type.eq(SalesDocumentType::CreditNote),
            )
            .get()
            .await?
            .into_iter()
            .filter(SalesDocument::is_standing)
            .filter_map(|note| note.related_document_id)
            .collect();
        let standing = SalesDocument::query()
            .filter(SalesDocument::order_id.eq(order.id) & SalesDocument::document_type.is_in(competing))
            .order_by(SalesDocument::id.desc())
            .get()
            .await?
            .into_iter()
            .find(|document| document.is_standing() && !credited.contains(&document.id));
        if let Some(document) = standing {
            if document.document_type != document_type {
                invalid!(document_type => "Este pedido ya tiene un comprobante emitido.");
            }
            return Ok((StatusCode::OK, document.id));
        }

        let (series, correlative) = DocumentSeries::take_number(order.tenant_id, document_type, None).await?;
        let mut snapshot = snapshot(&order, company.as_ref()).await?;
        let (mut subtotal, mut tax_total) = (order.subtotal.clone(), order.tax_total.clone());
        if matches!(document_type, SalesDocumentType::Receipt | SalesDocumentType::Invoice) {
            let rate = company
                .as_ref()
                .map(|company| company.igv_rate.clone())
                .unwrap_or_default();
            (subtotal, tax_total) = billing::nubefact::split_igv(&order.grand_total, &rate);
            snapshot.igv_rate = Some(rate);
        }
        snapshot.guide = guide;

        let document = create!(SalesDocument {
            tenant_id: order.tenant_id,
            order_id: order.id,
            customer_id: order.customer_id,
            document_type,
            full_number: format!("{series}-{correlative:08}"),
            series,
            correlative,
            issue_date: today()?,
            currency: &order.currency,
            subtotal,
            tax_total,
            total: order.grand_total.clone(),
            snapshot_json: JsonColumn(snapshot),
            sunat_status: electronic.then_some(SunatStatus::PendingSubmission),
            created_by: Some(tenancy.user.id),
        })
        .await?;

        Ok((StatusCode::CREATED, document.id))
    })
    .await?;

    if status == StatusCode::CREATED {
        let document = SalesDocument::find_or_fail(document_id).await?;
        tenancy
            .audit(
                AuditAction::DocumentIssued,
                (AuditEntity::SalesDocument, document.id),
                serde_json::json!({
                    "document_type": document.document_type,
                    "full_number": document.full_number,
                    "order_id": document.order_id,
                    "total": document.total,
                }),
            )
            .await?;

        if electronic {
            billing::submit(document_id).await?;
        }
    }

    Ok((status, Json(DocumentResource::new(load(document_id).await?, false))))
}

async fn snapshot(order: &Order, company: Option<&CompanySettings>) -> laravel::Result<DocumentSnapshot> {
    let issuer = match company {
        Some(company) => Issuer {
            name: company.trade_name.clone().unwrap_or_else(|| company.legal_name.clone()),
            ruc: Some(company.ruc.clone()),
            address: Some(company.fiscal_address.clone()),
        },
        None => Issuer {
            name: Tenant::find_or_fail(order.tenant_id).await?.name,
            ruc: None,
            address: None,
        },
    };

    let delivery = Delivery::query()
        .filter(Delivery::order_id.eq(order.id))
        .first()
        .await?;
    let items = OrderItem::query()
        .filter(OrderItem::order_id.eq(order.id))
        .order_by(OrderItem::id)
        .get()
        .await?;

    Ok(DocumentSnapshot {
        issuer,
        receiver: Receiver {
            name: order.billing_name.clone(),
            document_type: serde_json::to_value(order.billing_document_type)?
                .as_str()
                .unwrap_or_default()
                .to_string(),
            document_number: order.billing_document_number.clone(),
            phone: order.contact_phone.clone(),
            address: delivery.as_ref().map(|delivery| delivery.address_text.clone()),
            reference: delivery.as_ref().and_then(|delivery| delivery.reference.clone()),
            district: delivery.as_ref().map(|delivery| delivery.district.clone()),
            delivery_date: delivery.as_ref().map(|delivery| delivery.delivery_date),
            delivery_window: delivery
                .as_ref()
                .map(|delivery| format!("{}–{}", delivery.delivery_time_start, delivery.delivery_time_end)),
        },
        order_number: order.order_number.clone(),
        igv_rate: None,
        guide: None,
        credits: None,
        lines: items
            .into_iter()
            .map(|item| SnapshotLine {
                description: if item.variant_name_snapshot.is_empty() || item.variant_name_snapshot == DEFAULT_VARIANT {
                    item.product_name_snapshot
                } else {
                    format!("{} — {}", item.product_name_snapshot, item.variant_name_snapshot)
                },
                sku: item.sku_snapshot,
                quantity: item.quantity,
                unit_price: item.unit_price,
                line_total: item.line_total,
                unit: "NIU".to_string(),
            })
            .chain((!order.shipping_total.is_zero()).then(|| SnapshotLine {
                description: "Servicio de envío".to_string(),
                sku: None,
                quantity: 1,
                unit_price: order.shipping_total.clone(),
                line_total: order.shipping_total.clone(),
                unit: "ZZ".to_string(),
            }))
            .collect(),
    })
}
