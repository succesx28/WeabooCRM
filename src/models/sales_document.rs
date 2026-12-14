use laravel::db::Json;
use laravel::model::{BelongsTo, model, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};

use crate::models::{Order, Tenant, User};

/// What a sales document is. Invoices, receipts and remission guides go to SUNAT through the
/// electronic invoicing provider; the internal dispatch note is for the warehouse only and is never
/// a valid remission guide.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SalesDocumentType {
    Invoice,
    Receipt,
    DeliveryGuide,
    InternalDispatchNote,
    /// Corrects an invoice or a receipt SUNAT already accepted.
    CreditNote,
}

impl SalesDocumentType {
    /// Why `series` can't number documents of this type, if it can't. SUNAT's electronic series
    /// are four characters starting with F (invoices), B (receipts) or T (remission guides).
    pub fn series_error(self, series: &str) -> Option<&'static str> {
        let alphanumeric = series
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit());
        let sunat = |prefix: u8| series.len() == 4 && alphanumeric && series.as_bytes()[0] == prefix;

        match self {
            SalesDocumentType::Invoice if !sunat(b'F') => {
                Some("La serie de facturas tiene 4 caracteres y empieza con F (ej.: F001).")
            }
            SalesDocumentType::Receipt if !sunat(b'B') => {
                Some("La serie de boletas tiene 4 caracteres y empieza con B (ej.: B001).")
            }
            SalesDocumentType::DeliveryGuide if !sunat(b'T') => {
                Some("La serie de guías de remisión tiene 4 caracteres y empieza con T (ej.: T001).")
            }
            SalesDocumentType::CreditNote if !(sunat(b'F') || sunat(b'B')) => Some(
                "La serie de notas de crédito tiene 4 caracteres y empieza con F (para facturas) o B (para boletas).",
            ),
            SalesDocumentType::InternalDispatchNote if !((1..=4).contains(&series.len()) && alphanumeric) => {
                Some("La serie interna tiene de 1 a 4 letras mayúsculas o números.")
            }
            _ => None,
        }
    }

    /// Sent to SUNAT through the invoicing provider, rather than kept inside the store.
    pub fn is_electronic(self) -> bool {
        self != SalesDocumentType::InternalDispatchNote
    }
}

/// Why a credit note is issued, from SUNAT's catalog 09. Only the reasons that undo the whole sale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum CreditNoteReason {
    /// 01: anulación de la operación.
    OperationCancelled,
    /// 02: anulación por error en el RUC. Invoices only.
    RucError,
    /// 06: devolución total.
    FullReturn,
}

impl CreditNoteReason {
    pub fn sunat_code(self) -> u8 {
        match self {
            CreditNoteReason::OperationCancelled => 1,
            CreditNoteReason::RucError => 2,
            CreditNoteReason::FullReturn => 6,
        }
    }
}

/// Where a low notice (comunicación de baja) stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum VoidStatus {
    Pending,
    Accepted,
    Rejected,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TaxRegime {
    General,
    Mype,
    Especial,
    NuevoRus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SunatStatus {
    Draft,
    PendingSubmission,
    Accepted,
    Rejected,
    Voided,
    Error,
}

/// Whether `ruc` is a well-formed RUC: 11 digits, a known prefix and a valid check digit.
pub fn is_valid_ruc(ruc: &str) -> bool {
    const WEIGHTS: [u32; 10] = [5, 4, 3, 2, 7, 6, 5, 4, 3, 2];

    if ruc.len() != 11 || !ruc.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    if !["10", "15", "17", "20"].contains(&&ruc[..2]) {
        return false;
    }

    let digits: Vec<u32> = ruc.bytes().map(|byte| u32::from(byte - b'0')).collect();
    let sum: u32 = digits.iter().zip(WEIGHTS).map(|(digit, weight)| digit * weight).sum();
    let check = match 11 - sum % 11 {
        10 => 0,
        11 => 1,
        check => check,
    };

    digits[10] == check
}

#[model(table = "company_settings")]
pub struct CompanySettings {
    pub id: u64,
    pub tenant_id: u64,
    pub legal_name: String,
    pub trade_name: Option<String>,
    pub ruc: String,
    pub fiscal_address: String,
    pub ubigeo: Option<String>,
    pub tax_regime: Option<TaxRegime>,
    pub igv_rate: Decimal,
    pub invoice_provider: Option<String>,
    pub provider_url: Option<String>,
    /// Encrypted with the application key; read it through `crate::billing`.
    #[serde(skip)]
    pub provider_token: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
}

#[model(table = "document_series")]
pub struct DocumentSeries {
    pub id: u64,
    pub tenant_id: u64,
    pub document_type: SalesDocumentType,
    pub series: String,
    pub next_correlative: u32,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl DocumentSeries {
    /// Takes the next number of the store's active series for `document_type`. Call it inside a
    /// transaction: the series stays locked until it ends, so two documents never share a number.
    /// `prefix` narrows the choice to series starting with it, as credit notes need: F for those
    /// correcting invoices, B for those correcting receipts.
    pub async fn take_number(
        tenant_id: u64,
        document_type: SalesDocumentType,
        prefix: Option<char>,
    ) -> laravel::Result<(String, u32)> {
        let Some(mut series) = DocumentSeries::query()
            .filter(
                DocumentSeries::tenant_id.eq(tenant_id)
                    & DocumentSeries::document_type.eq(document_type)
                    & DocumentSeries::is_active.eq(true),
            )
            .order_by(DocumentSeries::id)
            .lock_for_update()
            .get()
            .await?
            .into_iter()
            .find(|series| prefix.is_none_or(|prefix| series.series.starts_with(prefix)))
        else {
            match prefix {
                Some(prefix) => invalid!(document_type => format!(
                    "Configura en Empresa una serie activa de notas de crédito que empiece con {prefix}."
                )),
                None => invalid!(document_type => "Configura una serie activa para este tipo de documento en Empresa."),
            }
        };

        let correlative = series.next_correlative;
        update!(series {
            next_correlative: correlative + 1,
        })
        .await?;

        Ok((series.series, correlative))
    }
}

/// Who issued, who receives and what is delivered, frozen when the document is issued.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DocumentSnapshot {
    pub issuer: Issuer,
    pub receiver: Receiver,
    pub order_number: String,
    pub lines: Vec<SnapshotLine>,
    /// The IGV rate the amounts were split with, for receipts and invoices.
    #[serde(default)]
    pub igv_rate: Option<Decimal>,
    #[serde(default)]
    pub guide: Option<GuideDetails>,
    /// For a credit note: the document it corrects and why.
    #[serde(default)]
    pub credits: Option<CreditedDocument>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CreditedDocument {
    pub document_type: SalesDocumentType,
    pub series: String,
    pub correlative: u32,
    pub full_number: String,
    pub reason: CreditNoteReason,
    pub description: String,
}

/// How the goods of a remission guide travel.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GuideDetails {
    pub transfer_start_date: Date,
    pub gross_weight_kg: Decimal,
    pub packages: u32,
    pub transport_mode: TransportMode,
    pub vehicle_plate: String,
    pub carrier: Option<Carrier>,
    pub driver: Option<Driver>,
    pub departure_ubigeo: String,
    pub departure_address: String,
    pub arrival_ubigeo: String,
    pub arrival_address: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TransportMode {
    /// A hired carrier moves the goods.
    Public,
    /// The store moves them in its own vehicle.
    Private,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Carrier {
    pub ruc: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Driver {
    pub dni: String,
    pub first_name: String,
    pub last_name: String,
    pub license: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Issuer {
    pub name: String,
    pub ruc: Option<String>,
    pub address: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Receiver {
    pub name: String,
    pub document_type: String,
    pub document_number: String,
    pub phone: String,
    pub address: Option<String>,
    pub reference: Option<String>,
    pub district: Option<String>,
    pub delivery_date: Option<Date>,
    pub delivery_window: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SnapshotLine {
    pub description: String,
    pub sku: Option<String>,
    pub quantity: i32,
    pub unit_price: Decimal,
    pub line_total: Decimal,
    /// "NIU" for goods, "ZZ" for services such as shipping.
    #[serde(default = "goods_unit")]
    pub unit: String,
}

fn goods_unit() -> String {
    "NIU".to_string()
}

#[model]
pub struct SalesDocument {
    pub id: u64,
    pub tenant_id: u64,
    pub order_id: u64,
    pub customer_id: u64,
    pub document_type: SalesDocumentType,
    pub series: String,
    pub correlative: u32,
    pub full_number: String,
    pub issue_date: Date,
    pub currency: String,
    pub subtotal: Decimal,
    pub tax_total: Decimal,
    pub total: Decimal,
    pub snapshot_json: Json<DocumentSnapshot>,
    pub sunat_status: Option<SunatStatus>,
    pub provider_status: Option<String>,
    pub xml_path: Option<String>,
    pub pdf_path: Option<String>,
    pub cdr_path: Option<String>,
    pub provider_response_json: Option<serde_json::Value>,
    pub created_by: Option<u64>,
    pub voided_at: Option<Timestamp>,
    pub voided_by: Option<u64>,
    pub void_reason: Option<String>,
    /// What the provider or SUNAT said last, in words.
    pub provider_message: Option<String>,
    /// The provider's page for the document, with its PDF, XML and CDR.
    pub provider_link: Option<String>,
    pub submitted_at: Option<Timestamp>,
    /// For a credit note, the invoice or receipt it corrects.
    pub related_document_id: Option<u64>,
    /// A low notice: requested when `void_requested_at` is set, and `voided_at` once SUNAT accepts it.
    pub void_status: Option<VoidStatus>,
    pub void_message: Option<String>,
    pub void_requested_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub order: BelongsTo<Order>,
    #[belongs_to(foreign_key = "created_by")]
    pub creator: BelongsTo<Option<User>>,
    #[belongs_to(foreign_key = "voided_by")]
    pub voider: BelongsTo<Option<User>>,
}

impl SalesDocument {
    pub fn is_voided(&self) -> bool {
        self.voided_at.is_some()
    }

    /// Still holds its place for the order: not voided and not rejected by SUNAT.
    pub fn is_standing(&self) -> bool {
        !self.is_voided() && self.sunat_status != Some(SunatStatus::Rejected)
    }

    /// Waiting on the provider: never answered, or answered with an error to fix and resend.
    pub fn awaits_provider(&self) -> bool {
        matches!(
            self.sunat_status,
            Some(SunatStatus::PendingSubmission | SunatStatus::Error)
        )
    }

    /// A low notice sent and not yet settled, or one that failed and may be sent again.
    pub fn awaits_void(&self) -> bool {
        matches!(self.void_status, Some(VoidStatus::Pending | VoidStatus::Error))
    }

    /// An accepted invoice or receipt with no low notice in progress or done: one that a low
    /// notice or a credit note may still correct.
    pub fn is_correctable(&self) -> bool {
        matches!(
            self.document_type,
            SalesDocumentType::Invoice | SalesDocumentType::Receipt
        ) && self.sunat_status == Some(SunatStatus::Accepted)
            && !self.is_voided()
            && !matches!(self.void_status, Some(VoidStatus::Pending | VoidStatus::Accepted))
    }
}
