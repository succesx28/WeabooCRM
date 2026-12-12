export type ContactSource = 'tienda_online' | 'web' | 'whatsapp' | 'referral' | 'social' | 'campaign' | 'manual';
export type DocumentType = 'dni' | 'ce' | 'passport' | 'ruc';
export type LeadStatus = 'new' | 'contacted' | 'qualified' | 'converted' | 'discarded';
export type OpportunityStage = 'new' | 'contacted' | 'qualified' | 'proposal' | 'won' | 'lost';
export type ActivityType = 'call' | 'whatsapp' | 'email' | 'meeting' | 'visit' | 'note';

export interface UserSummary {
    id: number;
    name: string;
}

export interface CustomerListItem {
    id: number;
    name: string;
    document_type: DocumentType;
    masked_document: string;
    phone: string | null;
    email: string | null;
    source: ContactSource;
    assignee: UserSummary | null;
    last_activity_at: string | null;
    paid_orders_count: number;
    total_purchased: string;
}

export interface CustomerDetail {
    id: number;
    name: string;
    document_type: DocumentType;
    document_number: string;
    first_name: string | null;
    last_name: string | null;
    business_name: string | null;
    email: string | null;
    phone: string | null;
    whatsapp_phone: string | null;
    notes: string | null;
    source: ContactSource;
    assignee: UserSummary | null;
    last_activity_at: string | null;
    paid_orders_count: number;
    total_purchased: string;
    created_at: string;
}

export interface Lead {
    id: number;
    title: string;
    contact_name: string;
    company_name: string | null;
    document_type: DocumentType | null;
    document_number: string | null;
    email: string | null;
    phone: string | null;
    source: ContactSource;
    status: LeadStatus;
    estimated_value: string | null;
    assignee: UserSummary | null;
    next_follow_up_on: string | null;
    notes: string | null;
    customer_id: number | null;
    converted_at: string | null;
    created_at: string;
}

export interface Opportunity {
    id: number;
    title: string;
    stage: OpportunityStage;
    estimated_amount: string;
    expected_close_date: string | null;
    customer: { id: number; name: string };
    lead_id: number | null;
    assignee: UserSummary | null;
    notes: string | null;
    closed_at: string | null;
    created_at: string;
}

export interface Activity {
    id: number;
    activity_type: ActivityType;
    description: string;
    occurred_at: string;
    author_name: string | null;
}
