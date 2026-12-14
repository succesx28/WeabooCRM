export type SalesDocumentType = 'invoice' | 'receipt' | 'delivery_guide' | 'internal_dispatch_note' | 'credit_note';
export type CreditNoteReason = 'operation_cancelled' | 'ruc_error' | 'full_return';
export type VoidStatus = 'pending' | 'accepted' | 'rejected' | 'error';

export interface CreditedDocument {
    document_type: SalesDocumentType;
    series: string;
    correlative: number;
    full_number: string;
    reason: CreditNoteReason;
    description: string;
}
export type TaxRegime = 'general' | 'mype' | 'especial' | 'nuevo_rus';
export type SunatStatus = 'draft' | 'pending_submission' | 'accepted' | 'rejected' | 'voided' | 'error';

export interface CompanySettings {
    legal_name: string;
    trade_name: string | null;
    ruc: string;
    fiscal_address: string;
    ubigeo: string | null;
    tax_regime: TaxRegime | null;
    igv_rate: string;
    invoice_provider: string | null;
}

export interface DocumentSeries {
    id: number;
    document_type: SalesDocumentType;
    series: string;
    next_correlative: number;
    is_active: boolean;
    created_at: string;
}

export interface DocumentSnapshot {
    issuer: { name: string; ruc: string | null; address: string | null };
    receiver: {
        name: string;
        document_type: string;
        document_number: string;
        phone: string;
        address: string | null;
        reference: string | null;
        district: string | null;
        delivery_date: string | null;
        delivery_window: string | null;
    };
    order_number: string;
    lines: { description: string; sku: string | null; quantity: number; unit_price: string; line_total: string }[];
}

export interface SalesDocument {
    id: number;
    order_id: number;
    document_type: SalesDocumentType;
    full_number: string;
    issue_date: string;
    currency: string;
    subtotal: string;
    tax_total: string;
    total: string;
    sunat_status: SunatStatus | null;
    provider_message: string | null;
    provider_link: string | null;
    has_xml: boolean;
    has_pdf: boolean;
    has_cdr: boolean;
    creator_name: string | null;
    voided_at: string | null;
    voider_name: string | null;
    void_reason: string | null;
    void_status: VoidStatus | null;
    void_message: string | null;
    related_document_id: number | null;
    credits: CreditedDocument | null;
    is_correctable: boolean;
    created_at: string;
    snapshot?: DocumentSnapshot;
}

export interface ProviderSettings {
    provider: string | null;
    provider_url: string | null;
    has_token: boolean;
    production_enabled: boolean;
}
