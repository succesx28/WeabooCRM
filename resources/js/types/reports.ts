import type { OrderStatus } from '@/types/store';

export interface SalesSummary {
    period: { from: string; to: string };
    orders: number;
    paid_orders: number;
    cancelled_orders: number;
    revenue: string;
    average_ticket: string;
    new_customers: number;
    by_status: { status: OrderStatus; count: number }[];
}

export interface DaySales {
    day: string;
    orders: number;
    revenue: string;
}

export interface ProductSales {
    product_id: number;
    product_name: string;
    units: string;
    revenue: string;
}

export interface CustomerSales {
    customer_id: number;
    name: string;
    orders: number;
    revenue: string;
}

export interface SalesWidget {
    today_revenue: string;
    today_orders: number;
    month_revenue: string;
    month_orders: number;
}

export type AuditAction =
    | 'order_status_changed'
    | 'order_paid'
    | 'document_issued'
    | 'document_voided'
    | 'member_created'
    | 'member_role_changed'
    | 'member_activation_changed'
    | 'stock_adjusted'
    | 'reassigned'
    | 'company_settings_changed'
    | 'provider_settings_changed'
    | 'whatsapp_settings_changed'
    | 'delivery_scheduled';

export type AuditEntity =
    | 'order'
    | 'sales_document'
    | 'membership'
    | 'product_variant'
    | 'task'
    | 'lead'
    | 'customer'
    | 'opportunity'
    | 'company_settings'
    | 'conversation'
    | 'whatsapp_account';

export interface AuditEntry {
    id: number;
    action: AuditAction;
    entity_type: AuditEntity;
    entity_id: number;
    metadata: Record<string, unknown> | null;
    ip_address: string | null;
    author_name: string | null;
    created_at: string;
}
