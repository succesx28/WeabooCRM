import type { UserSummary } from '@/types/crm';

export type ConversationStatus = 'open' | 'pending' | 'closed';
export type MessageDirection = 'inbound' | 'outbound';
export type MessageStatus = 'received' | 'accepted' | 'sent' | 'delivered' | 'read' | 'failed';

export interface LinkSummary {
    id: number;
    label: string;
}

export interface Conversation {
    id: number;
    contact_name: string | null;
    contact_wa_id: string;
    status: ConversationStatus;
    assignee: UserSummary | null;
    customer: LinkSummary | null;
    order: LinkSummary | null;
    opportunity: LinkSummary | null;
    unread_count: number;
    last_message_preview: string | null;
    last_message_at: string | null;
    can_reply: boolean;
    reply_window_ends_at: string | null;
}

export interface Message {
    id: number;
    direction: MessageDirection;
    message_type: string;
    type_label: string;
    body: string | null;
    delivery_status: MessageStatus;
    error_message: string | null;
    author: UserSummary | null;
    sent_at: string;
    media: MessageMedia | null;
}

export type MediaStatus = 'pending' | 'ready' | 'failed';

export interface MessageMedia {
    status: MediaStatus;
    mime_type: string | null;
    filename: string | null;
    url: string | null;
    error: string | null;
}

export interface MessagePage {
    data: Message[];
    has_more: boolean;
}

export interface WhatsappAccount {
    phone_number_id: string | null;
    business_account_id: string | null;
    display_phone_number: string | null;
    has_token: boolean;
    is_active: boolean;
    webhook_path: string;
    webhook_ready: boolean;
}
