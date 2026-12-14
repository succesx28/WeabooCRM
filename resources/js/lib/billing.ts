import type { CreditNoteReason, SalesDocumentType, SunatStatus, TaxRegime, VoidStatus } from '@/types/billing';

export const sales_document_labels: Record<SalesDocumentType, string> = {
    invoice: 'Factura electrónica',
    receipt: 'Boleta electrónica',
    delivery_guide: 'Guía de remisión electrónica',
    internal_dispatch_note: 'Nota interna de despacho',
    credit_note: 'Nota de crédito electrónica',
};

export const credit_note_reason_labels: Record<CreditNoteReason, string> = {
    operation_cancelled: 'Anulación de la operación',
    ruc_error: 'Anulación por error en el RUC',
    full_return: 'Devolución total',
};

export const void_status_labels: Record<VoidStatus, string> = {
    pending: 'Baja pendiente SUNAT',
    accepted: 'Baja aceptada',
    rejected: 'Baja rechazada',
    error: 'Error en la baja',
};

export const void_status_tones: Record<VoidStatus, string> = {
    pending: 'bg-amber-50 text-amber-700',
    accepted: 'bg-zinc-100 text-zinc-600',
    rejected: 'bg-red-50 text-red-700',
    error: 'bg-red-50 text-red-700',
};

export const tax_regime_labels: Record<TaxRegime, string> = {
    general: 'Régimen General',
    mype: 'Régimen MYPE Tributario',
    especial: 'Régimen Especial (RER)',
    nuevo_rus: 'Nuevo RUS',
};

export const identity_document_labels: Record<string, string> = {
    dni: 'DNI',
    ce: 'CE',
    passport: 'Pasaporte',
    ruc: 'RUC',
};

export const sunat_status_labels: Record<SunatStatus, string> = {
    draft: 'Borrador',
    pending_submission: 'Pendiente SUNAT',
    accepted: 'Aceptado SUNAT',
    rejected: 'Rechazado SUNAT',
    voided: 'Anulado SUNAT',
    error: 'Error de envío',
};

export const sunat_status_tones: Record<SunatStatus, string> = {
    draft: 'bg-zinc-100 text-zinc-600',
    pending_submission: 'bg-amber-50 text-amber-700',
    accepted: 'bg-emerald-50 text-emerald-700',
    rejected: 'bg-red-50 text-red-700',
    voided: 'bg-zinc-100 text-zinc-600',
    error: 'bg-red-50 text-red-700',
};
