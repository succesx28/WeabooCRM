export type Role = 'super_admin' | 'admin' | 'seller' | 'delivery_operator';

export type Permission =
    | 'view_dashboard'
    | 'view_users'
    | 'manage_users'
    | 'assign_super_admin'
    | 'view_catalog'
    | 'manage_catalog'
    | 'view_orders'
    | 'manage_orders'
    | 'view_crm'
    | 'manage_crm'
    | 'view_tasks'
    | 'manage_tasks'
    | 'manage_company'
    | 'view_reports'
    | 'view_audit_log'
    | 'view_deliveries';

export interface TenantSummary {
    id: number;
    name: string;
}

export interface Auth {
    user: { id: number; name: string; email: string };
    tenant: (TenantSummary & { slug: string }) | null;
    role: Role | null;
    permissions: Permission[];
    tenants: TenantSummary[];
}

export interface SharedProps {
    name: string;
    status: string | null;
    auth: Auth | null;
    [key: string]: unknown;
}

export interface Paginated<T> {
    data: T[];
    current_page: number;
    last_page: number;
    per_page: number;
    total: number;
    from: number | null;
    to: number | null;
}
