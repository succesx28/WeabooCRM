import type { AuditAction, AuditEntity } from '@/types/reports';

export const audit_action_labels: Record<AuditAction, string> = {
    order_status_changed: 'Cambio de estado de pedido',
    order_paid: 'Pago confirmado',
    document_issued: 'Documento emitido',
    document_voided: 'Documento anulado',
    member_created: 'Usuario creado',
    member_role_changed: 'Cambio de rol',
    member_activation_changed: 'Usuario activado/desactivado',
    stock_adjusted: 'Movimiento de stock',
    reassigned: 'Reasignación',
    company_settings_changed: 'Datos tributarios',
    provider_settings_changed: 'Credenciales de facturación',
    whatsapp_settings_changed: 'Conexión de WhatsApp',
    delivery_scheduled: 'Entrega programada',
};

export const audit_entity_labels: Record<AuditEntity, string> = {
    order: 'Pedido',
    sales_document: 'Documento',
    membership: 'Usuario',
    product_variant: 'Variante',
    task: 'Tarea',
    lead: 'Prospecto',
    customer: 'Cliente',
    opportunity: 'Oportunidad',
    company_settings: 'Empresa',
    conversation: 'Conversación de WhatsApp',
    whatsapp_account: 'Número de WhatsApp',
};

/** Where the audited record lives in the panel, when it has a page of its own. */
export function audit_entity_href(entity: AuditEntity, id: number): string | null {
    switch (entity) {
        case 'order':
            return `/panel/pedidos/${id}`;
        case 'sales_document':
            return `/panel/documentos/${id}`;
        case 'task':
            return `/panel/tareas/${id}`;
        case 'lead':
            return `/panel/prospectos/${id}`;
        case 'customer':
            return `/panel/clientes/${id}`;
        case 'company_settings':
            return '/panel/empresa';
        case 'whatsapp_account':
            return '/panel/configuracion/whatsapp';
        default:
            return null;
    }
}

/** Today in Lima as YYYY-MM-DD. */
export function lima_today(): string {
    return new Intl.DateTimeFormat('en-CA', { timeZone: 'America/Lima' }).format(new Date());
}
