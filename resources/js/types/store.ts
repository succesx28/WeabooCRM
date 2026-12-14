import type { VariantAttribute } from '@/types/catalog';

export interface CartLine {
    id: number;
    product_name: string;
    product_slug: string;
    variant_name: string;
    attributes: VariantAttribute[];
    quantity: number;
    unit_price: string;
    line_total: string;
    available: number;
    image_url: string | null;
    issue: string | null;
}

export interface CartView {
    items: CartLine[];
    item_count: number;
    subtotal: string;
    has_issues: boolean;
}

export type DeliverySlot = 'morning' | 'afternoon' | 'evening';

export interface SlotOption {
    value: DeliverySlot;
    start: string;
    end: string;
}

export interface PlacedOrder {
    id: number;
    order_number: string;
    tracking_code: string;
    grand_total: string;
    pay_before: string | null;
}

export type OrderStatus =
    | 'pending_payment'
    | 'paid'
    | 'preparing'
    | 'ready_for_delivery'
    | 'out_for_delivery'
    | 'delivered'
    | 'cancelled'
    | 'refunded';

export type PaymentStatus =
    | 'pending'
    | 'processing'
    | 'paid'
    | 'failed'
    | 'expired'
    | 'refunded'
    | 'partially_refunded';

export type DeliveryStatus = 'pending' | 'scheduled' | 'on_the_way' | 'delivered' | 'failed';

export interface TrackedOrder {
    store_name: string;
    order_number: string;
    status: OrderStatus;
    payment_status: PaymentStatus;
    delivery_status: DeliveryStatus | null;
    delivery_date: string | null;
    delivery_window: string | null;
    district: string | null;
    items: { name: string; variant_name: string; quantity: number }[];
    created_at: string;
    updated_at: string;
}

export interface PaymentSettings {
    public_key: string | null;
    reservation_minutes: number;
}

export interface OrderListItem {
    id: number;
    order_number: string;
    billing_name: string;
    contact_phone: string;
    status: OrderStatus;
    payment_status: PaymentStatus;
    grand_total: string;
    delivery_date: string | null;
    district: string | null;
    reservation_expires_at: string | null;
    created_at: string;
}

export interface OrderDetail {
    id: number;
    order_number: string;
    status: OrderStatus;
    payment_status: PaymentStatus;
    receipt_type: 'boleta' | 'factura';
    billing_document_type: 'dni' | 'ce' | 'passport' | 'ruc';
    billing_document_number: string;
    billing_name: string;
    contact_email: string;
    contact_phone: string;
    subtotal: string;
    discount_total: string;
    tax_total: string;
    shipping_total: string;
    grand_total: string;
    customer_notes: string | null;
    reservation_expires_at: string | null;
    created_at: string;
    items: {
        product_id: number;
        product_name: string;
        variant_name: string;
        sku: string | null;
        quantity: number;
        unit_price: string;
        line_total: string;
    }[];
    delivery: {
        delivery_date: string;
        delivery_time_start: string;
        delivery_time_end: string;
        recipient_name: string;
        recipient_phone: string;
        address_text: string;
        reference: string | null;
        district: string;
        province: string;
        department: string;
        latitude: string | null;
        longitude: string | null;
        google_maps_url: string | null;
        delivery_status: DeliveryStatus;
    } | null;
    payments: {
        id: number;
        provider: string;
        provider_payment_id: string | null;
        payment_method: string;
        amount: string;
        status: PaymentStatus;
        failure_message: string | null;
        paid_at: string | null;
        created_at: string;
    }[];
    history: {
        old_status: OrderStatus | null;
        new_status: OrderStatus;
        comment: string | null;
        author_name: string | null;
        created_at: string;
    }[];
    next_statuses: OrderStatus[];
}

export interface DeliveryListItem {
    id: number;
    order_id: number;
    order_number: string;
    order_status: OrderStatus;
    delivery_date: string;
    delivery_time_start: string;
    delivery_time_end: string;
    recipient_name: string;
    recipient_phone: string;
    address_text: string;
    reference: string | null;
    district: string;
    latitude: string | null;
    longitude: string | null;
    google_maps_url: string | null;
    delivery_status: DeliveryStatus;
    delivery_notes: string | null;
    customer_notes: string | null;
    operator: { id: number; name: string } | null;
    items: { name: string; quantity: number }[];
    updated_at: string;
}
