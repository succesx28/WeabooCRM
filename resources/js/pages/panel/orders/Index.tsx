import { Link } from '@inertiajs/react';
import { useState } from 'react';

import { Badge } from '@/components/ui/Badge';
import { EmptyState } from '@/components/ui/EmptyState';
import { ErrorState } from '@/components/ui/ErrorState';
import { Pagination } from '@/components/ui/Pagination';
import { TableSkeleton } from '@/components/ui/Skeleton';
import { useDebouncedValue } from '@/hooks/useDebouncedValue';
import { usePaginatedResource } from '@/hooks/usePaginatedResource';
import PanelLayout from '@/layouts/PanelLayout';
import { format_date_time, format_day, format_money } from '@/lib/format';
import { order_status_labels, order_status_tones, payment_status_labels, payment_status_tones } from '@/lib/labels';
import type { OrderListItem, OrderStatus, PaymentStatus } from '@/types/store';

const COLUMNS = 6;

export default function OrdersIndex() {
    const [search, set_search] = useState('');
    const [status, set_status] = useState<OrderStatus | ''>('');
    const [payment_status, set_payment_status] = useState<PaymentStatus | ''>('');
    const [page_number, set_page_number] = useState(1);
    const debounced_search = useDebouncedValue(search);

    const { page, is_loading, error, reload } = usePaginatedResource<OrderListItem>('/panel/api/orders', {
        search: debounced_search,
        status,
        payment_status,
        page: page_number,
        per_page: 20,
    });

    const change_filter = (apply: () => void) => {
        apply();
        set_page_number(1);
    };

    return (
        <PanelLayout title="Pedidos">
            <section className="overflow-hidden rounded-xl border border-zinc-200 bg-white">
                <div className="flex flex-wrap items-center gap-3 border-b border-zinc-100 p-4">
                    <input
                        type="search"
                        value={search}
                        onChange={(event) => change_filter(() => set_search(event.target.value))}
                        placeholder="Número, cliente, documento o teléfono"
                        aria-label="Buscar pedidos"
                        className="w-full max-w-xs rounded-md border border-zinc-300 px-3 py-1.5 text-sm"
                    />
                    <select
                        value={status}
                        onChange={(event) => change_filter(() => set_status(event.target.value as OrderStatus | ''))}
                        aria-label="Filtrar por estado"
                        className="rounded-md border border-zinc-300 bg-white px-2 py-1.5 text-sm"
                    >
                        <option value="">Todos los estados</option>
                        {Object.entries(order_status_labels).map(([value, label]) => (
                            <option key={value} value={value}>
                                {label}
                            </option>
                        ))}
                    </select>
                    <select
                        value={payment_status}
                        onChange={(event) =>
                            change_filter(() => set_payment_status(event.target.value as PaymentStatus | ''))
                        }
                        aria-label="Filtrar por pago"
                        className="rounded-md border border-zinc-300 bg-white px-2 py-1.5 text-sm"
                    >
                        <option value="">Todos los pagos</option>
                        {Object.entries(payment_status_labels).map(([value, label]) => (
                            <option key={value} value={value}>
                                {label}
                            </option>
                        ))}
                    </select>
                </div>

                {error ? (
                    <ErrorState message={error} on_retry={reload} />
                ) : (
                    <div className="overflow-x-auto">
                        <table className="w-full text-left text-sm">
                            <thead className="bg-zinc-50 text-xs text-zinc-500 uppercase">
                                <tr>
                                    <th className="px-4 py-2.5 font-medium">Pedido</th>
                                    <th className="px-4 py-2.5 font-medium">Cliente</th>
                                    <th className="px-4 py-2.5 font-medium">Entrega</th>
                                    <th className="px-4 py-2.5 font-medium">Total</th>
                                    <th className="px-4 py-2.5 font-medium">Estado</th>
                                    <th className="px-4 py-2.5 font-medium">Pago</th>
                                </tr>
                            </thead>
                            {is_loading && !page ? (
                                <TableSkeleton columns={COLUMNS} />
                            ) : (
                                <tbody className={is_loading ? 'opacity-60 transition-opacity' : ''}>
                                    {page?.data.length === 0 && (
                                        <tr>
                                            <td colSpan={COLUMNS}>
                                                <EmptyState
                                                    title="No hay pedidos que coincidan"
                                                    description="Los pedidos de la tienda en línea aparecerán aquí."
                                                />
                                            </td>
                                        </tr>
                                    )}
                                    {page?.data.map((order) => (
                                        <OrderRow key={order.id} order={order} />
                                    ))}
                                </tbody>
                            )}
                        </table>
                    </div>
                )}

                {page && !error && <Pagination page={page} is_loading={is_loading} on_change={set_page_number} />}
            </section>
        </PanelLayout>
    );
}

function OrderRow({ order }: { order: OrderListItem }) {
    return (
        <tr className="border-t border-zinc-100 hover:bg-zinc-50/60">
            <td className="px-4 py-3">
                <Link href={`/panel/pedidos/${order.id}`} className="font-medium text-zinc-900 hover:underline">
                    {order.order_number}
                </Link>
                <span className="block text-xs text-zinc-500">{format_date_time(order.created_at)}</span>
            </td>
            <td className="px-4 py-3">
                {order.billing_name}
                <span className="block text-xs text-zinc-500">{order.contact_phone}</span>
            </td>
            <td className="px-4 py-3 text-zinc-600">
                {order.delivery_date ? format_day(order.delivery_date) : '—'}
                {order.district && <span className="block text-xs text-zinc-500">{order.district}</span>}
            </td>
            <td className="px-4 py-3 text-zinc-900 tabular-nums">{format_money(order.grand_total)}</td>
            <td className="px-4 py-3">
                <Badge label={order_status_labels[order.status]} tone={order_status_tones[order.status]} />
            </td>
            <td className="px-4 py-3">
                <Badge
                    label={payment_status_labels[order.payment_status]}
                    tone={payment_status_tones[order.payment_status]}
                />
            </td>
        </tr>
    );
}
