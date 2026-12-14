import { Link, usePage } from '@inertiajs/react';
import { type ReactNode, useState } from 'react';

import { OrderDocuments } from '@/components/billing/OrderDocuments';
import { RelatedTasks } from '@/components/tasks/Tasks';
import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { ErrorState } from '@/components/ui/ErrorState';
import { input_class } from '@/components/ui/Field';
import { Skeleton } from '@/components/ui/Skeleton';
import { useJsonResource } from '@/hooks/useJsonResource';
import { useSubmit } from '@/hooks/useSubmit';
import PanelLayout from '@/layouts/PanelLayout';
import { format_date_time, format_day, format_money } from '@/lib/format';
import { first_error, request_json } from '@/lib/http';
import {
    delivery_status_labels,
    order_status_labels,
    order_status_tones,
    payment_method_labels,
    payment_status_labels,
    payment_status_tones,
} from '@/lib/labels';
import type { SharedProps } from '@/types';
import type { OrderDetail, OrderStatus } from '@/types/store';

interface Props {
    order_id: number;
    order_number: string;
    can_manage: boolean;
}

const document_labels: Record<OrderDetail['billing_document_type'], string> = {
    dni: 'DNI',
    ce: 'CE',
    passport: 'Pasaporte',
    ruc: 'RUC',
};

export default function OrderShow({ order_id, order_number, can_manage }: Props) {
    const url = `/panel/api/orders/${order_id}`;
    const { data: order, error, reload, replace } = useJsonResource<OrderDetail>(url);
    const sees_tasks = usePage<SharedProps>().props.auth?.permissions.includes('view_tasks') ?? false;

    return (
        <PanelLayout
            title={`Pedido ${order_number}`}
            actions={
                <Link href="/panel/pedidos" className="text-sm text-zinc-600 hover:text-zinc-900">
                    ← Pedidos
                </Link>
            }
        >
            {error ? (
                <ErrorState message={error} on_retry={reload} />
            ) : !order ? (
                <DetailSkeleton />
            ) : (
                <div className="grid gap-6 lg:grid-cols-[1fr_340px]">
                    <div className="flex flex-col gap-6">
                        <Card title="Productos">
                            <ul className="divide-y divide-zinc-100">
                                {order.items.map((item, index) => (
                                    <li key={index} className="flex justify-between gap-4 py-2.5 text-sm">
                                        <span>
                                            {item.quantity} × {item.product_name}
                                            <span className="block text-xs text-zinc-500">
                                                {item.variant_name}
                                                {item.sku && ` · ${item.sku}`} · {format_money(item.unit_price)} c/u
                                            </span>
                                        </span>
                                        <span className="tabular-nums">{format_money(item.line_total)}</span>
                                    </li>
                                ))}
                            </ul>
                            <dl className="mt-3 flex flex-col gap-1 border-t border-zinc-100 pt-3 text-sm">
                                <Total label="Subtotal" value={order.subtotal} />
                                <Total label="Envío" value={order.shipping_total} />
                                <Total label="Total" value={order.grand_total} strong />
                            </dl>
                        </Card>

                        {order.delivery && (
                            <Card title="Entrega">
                                <dl className="grid gap-4 text-sm sm:grid-cols-2">
                                    <Item label="Fecha y horario">
                                        {format_day(order.delivery.delivery_date)}
                                        <span className="block text-zinc-500">
                                            {order.delivery.delivery_time_start} – {order.delivery.delivery_time_end}
                                        </span>
                                    </Item>
                                    <Item label="Estado">{delivery_status_labels[order.delivery.delivery_status]}</Item>
                                    <Item label="Dirección">
                                        {order.delivery.address_text}
                                        {order.delivery.reference && (
                                            <span className="block text-zinc-500">
                                                Ref.: {order.delivery.reference}
                                            </span>
                                        )}
                                        <span className="block text-zinc-500">
                                            {order.delivery.district}, {order.delivery.province},{' '}
                                            {order.delivery.department}
                                        </span>
                                    </Item>
                                    <Item label="Recibe">
                                        {order.delivery.recipient_name}
                                        <span className="block text-zinc-500">{order.delivery.recipient_phone}</span>
                                    </Item>
                                    {(order.delivery.latitude || order.delivery.google_maps_url) && (
                                        <Item label="Mapa">
                                            <a
                                                href={
                                                    order.delivery.latitude
                                                        ? `https://www.google.com/maps?q=${order.delivery.latitude},${order.delivery.longitude}`
                                                        : (order.delivery.google_maps_url ?? '#')
                                                }
                                                target="_blank"
                                                rel="noreferrer noopener"
                                                className="text-sky-700 underline"
                                            >
                                                Abrir en Google Maps
                                            </a>
                                        </Item>
                                    )}
                                </dl>
                            </Card>
                        )}

                        <Card title="Pagos">
                            {order.payments.length === 0 ? (
                                <p className="text-sm text-zinc-500">Aún no hay intentos de pago.</p>
                            ) : (
                                <ul className="divide-y divide-zinc-100 text-sm">
                                    {order.payments.map((payment) => (
                                        <li key={payment.id} className="flex items-start justify-between gap-4 py-2.5">
                                            <span>
                                                {payment_method_labels[payment.payment_method] ??
                                                    payment.payment_method}{' '}
                                                · {format_money(payment.amount)}
                                                <span className="block text-xs text-zinc-500">
                                                    {format_date_time(payment.created_at)}
                                                    {payment.provider_payment_id && ` · ${payment.provider_payment_id}`}
                                                </span>
                                                {payment.failure_message && (
                                                    <span className="block text-xs text-red-600">
                                                        {payment.failure_message}
                                                    </span>
                                                )}
                                            </span>
                                            <Badge
                                                label={payment_status_labels[payment.status]}
                                                tone={payment_status_tones[payment.status]}
                                            />
                                        </li>
                                    ))}
                                </ul>
                            )}
                        </Card>
                    </div>

                    <div className="flex flex-col gap-6">
                        <Card title="Estado">
                            <div className="flex flex-wrap gap-2">
                                <Badge
                                    label={order_status_labels[order.status]}
                                    tone={order_status_tones[order.status]}
                                />
                                <Badge
                                    label={`Pago: ${payment_status_labels[order.payment_status]}`}
                                    tone={payment_status_tones[order.payment_status]}
                                />
                            </div>
                            {order.reservation_expires_at && (
                                <p className="mt-3 text-xs text-zinc-500">
                                    Stock reservado hasta: {format_date_time(order.reservation_expires_at)}
                                </p>
                            )}
                            {can_manage && order.next_statuses.length > 0 && (
                                <StatusChange order={order} url={`${url}/status-changes`} on_change={replace} />
                            )}
                        </Card>

                        <Card title="Cliente">
                            <dl className="flex flex-col gap-3 text-sm">
                                <Item label={order.receipt_type === 'factura' ? 'Factura a' : 'Boleta a'}>
                                    {order.billing_name}
                                    <span className="block text-zinc-500">
                                        {document_labels[order.billing_document_type]} {order.billing_document_number}
                                    </span>
                                </Item>
                                <Item label="Contacto">
                                    {order.contact_email}
                                    <span className="block text-zinc-500">{order.contact_phone}</span>
                                </Item>
                                {order.customer_notes && <Item label="Observaciones">{order.customer_notes}</Item>}
                            </dl>
                        </Card>

                        <OrderDocuments
                            order_id={order.id}
                            order_status={order.status}
                            receipt_type={order.receipt_type}
                            can_manage={can_manage}
                        />

                        {sees_tasks && (
                            <Card title="Tareas">
                                <RelatedTasks
                                    related={{ type: 'order', id: order.id }}
                                    empty_text="No hay tareas sobre este pedido."
                                />
                            </Card>
                        )}

                        <Card title="Historial">
                            {order.history.length === 0 && (
                                <p className="text-sm text-zinc-500">Sin cambios registrados.</p>
                            )}
                            <ol className="flex flex-col gap-3 text-sm">
                                {order.history.map((change, index) => (
                                    <li key={index}>
                                        <span className="font-medium">{order_status_labels[change.new_status]}</span>
                                        <span className="block text-xs text-zinc-500">
                                            {format_date_time(change.created_at)} · {change.author_name ?? 'Sistema'}
                                        </span>
                                        {change.comment && (
                                            <span className="block text-zinc-600">{change.comment}</span>
                                        )}
                                    </li>
                                ))}
                            </ol>
                        </Card>
                    </div>
                </div>
            )}
        </PanelLayout>
    );
}

interface StatusChangeProps {
    order: OrderDetail;
    url: string;
    on_change: (order: OrderDetail) => void;
}

function StatusChange({ order, url, on_change }: StatusChangeProps) {
    const [status, set_status] = useState<OrderStatus>(order.next_statuses[0]);
    const [comment, set_comment] = useState('');
    const { errors, form_error, is_saving, submit } = useSubmit();
    const is_cancel = status === 'cancelled';

    const save = () =>
        submit(async () => {
            on_change(await request_json<OrderDetail>('POST', url, { body: { status, comment: comment || null } }));
            set_comment('');
        });

    return (
        <div className="mt-4 flex flex-col gap-2 border-t border-zinc-100 pt-4">
            <label className="flex flex-col gap-1.5 text-sm">
                <span className="font-medium text-zinc-700">Cambiar a</span>
                <select
                    value={status}
                    onChange={(event) => set_status(event.target.value as OrderStatus)}
                    className={input_class}
                >
                    {order.next_statuses.map((next) => (
                        <option key={next} value={next}>
                            {order_status_labels[next]}
                        </option>
                    ))}
                </select>
            </label>
            <textarea
                value={comment}
                onChange={(event) => set_comment(event.target.value)}
                rows={2}
                maxLength={500}
                placeholder="Comentario (opcional)"
                aria-label="Comentario"
                className={input_class}
            />
            {is_cancel && <p className="text-xs text-amber-700">Cancelar devuelve los productos al stock.</p>}
            {(first_error(errors, 'status') ?? form_error) && (
                <p role="alert" className="text-sm text-red-600">
                    {first_error(errors, 'status') ?? form_error}
                </p>
            )}
            <Button variant={is_cancel ? 'danger' : 'primary'} onClick={save} disabled={is_saving}>
                {is_saving ? 'Guardando…' : 'Guardar cambio'}
            </Button>
        </div>
    );
}

function Card({ title, children }: { title: string; children: ReactNode }) {
    return (
        <section className="rounded-xl border border-zinc-200 bg-white p-5">
            <h2 className="mb-3 text-sm font-semibold text-zinc-900">{title}</h2>
            {children}
        </section>
    );
}

function Item({ label, children }: { label: string; children: ReactNode }) {
    return (
        <div>
            <dt className="text-xs text-zinc-500">{label}</dt>
            <dd className="mt-0.5 text-zinc-900">{children}</dd>
        </div>
    );
}

function Total({ label, value, strong = false }: { label: string; value: string; strong?: boolean }) {
    return (
        <div className={`flex justify-between ${strong ? 'text-base font-semibold' : 'text-zinc-600'}`}>
            <dt>{label}</dt>
            <dd className="tabular-nums">{format_money(value)}</dd>
        </div>
    );
}

function DetailSkeleton() {
    return (
        <div aria-busy="true" aria-label="Cargando" className="grid gap-6 lg:grid-cols-[1fr_340px]">
            <div className="flex flex-col gap-6">
                <Skeleton className="h-48 rounded-xl" />
                <Skeleton className="h-40 rounded-xl" />
            </div>
            <div className="flex flex-col gap-6">
                <Skeleton className="h-32 rounded-xl" />
                <Skeleton className="h-40 rounded-xl" />
            </div>
        </div>
    );
}
