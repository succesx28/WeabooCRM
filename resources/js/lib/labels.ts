import type { MovementType } from '@/types/catalog';
import type { DeliveryStatus, OrderStatus, PaymentStatus } from '@/types/store';
import type { Role } from '@/types';

export const role_labels: Record<Role, string> = {
    super_admin: 'Super administrador',
    admin: 'Administrador',
    seller: 'Vendedor',
    delivery_operator: 'Repartidor',
};

export const movement_labels: Record<MovementType, string> = {
    in: 'Entrada',
    out: 'Salida',
    adjustment: 'Ajuste por conteo',
    reservation: 'Reserva',
    release: 'Liberación',
};

export const order_status_labels: Record<OrderStatus, string> = {
    pending_payment: 'Pendiente de pago',
    paid: 'Pagado',
    preparing: 'En preparación',
    ready_for_delivery: 'Listo para entrega',
    out_for_delivery: 'En camino',
    delivered: 'Entregado',
    cancelled: 'Cancelado',
    refunded: 'Reembolsado',
};

export const payment_status_labels: Record<PaymentStatus, string> = {
    pending: 'Pendiente',
    processing: 'En proceso',
    paid: 'Pagado',
    failed: 'Rechazado',
    expired: 'Vencido',
    refunded: 'Reembolsado',
    partially_refunded: 'Reembolso parcial',
};

export const delivery_status_labels: Record<DeliveryStatus, string> = {
    pending: 'Por programar',
    scheduled: 'Programada',
    on_the_way: 'En camino',
    delivered: 'Entregada',
    failed: 'No se pudo entregar',
};

export const delivery_status_tones: Record<DeliveryStatus, string> = {
    pending: 'bg-amber-50 text-amber-700',
    scheduled: 'bg-sky-50 text-sky-700',
    on_the_way: 'bg-indigo-50 text-indigo-700',
    delivered: 'bg-emerald-50 text-emerald-700',
    failed: 'bg-red-50 text-red-700',
};

/** Badge colors by how the order is doing: waiting, moving, done or stopped. */
export const order_status_tones: Record<OrderStatus, string> = {
    pending_payment: 'bg-amber-50 text-amber-700',
    paid: 'bg-sky-50 text-sky-700',
    preparing: 'bg-sky-50 text-sky-700',
    ready_for_delivery: 'bg-sky-50 text-sky-700',
    out_for_delivery: 'bg-indigo-50 text-indigo-700',
    delivered: 'bg-emerald-50 text-emerald-700',
    cancelled: 'bg-zinc-100 text-zinc-500',
    refunded: 'bg-zinc-100 text-zinc-500',
};

export const payment_status_tones: Record<PaymentStatus, string> = {
    pending: 'bg-amber-50 text-amber-700',
    processing: 'bg-indigo-50 text-indigo-700',
    paid: 'bg-emerald-50 text-emerald-700',
    failed: 'bg-red-50 text-red-700',
    expired: 'bg-zinc-100 text-zinc-500',
    refunded: 'bg-zinc-100 text-zinc-500',
    partially_refunded: 'bg-zinc-100 text-zinc-500',
};

export const payment_method_labels: Record<string, string> = {
    card: 'Tarjeta',
    yape: 'Yape',
};
