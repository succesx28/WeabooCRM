import { Link } from '@inertiajs/react';
import { type FormEvent, useEffect, useState } from 'react';

import { DeliveryRulesForm } from '@/components/store/DeliveryRulesForm';
import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { EmptyState } from '@/components/ui/EmptyState';
import { ErrorState } from '@/components/ui/ErrorState';
import { Field, input_class } from '@/components/ui/Field';
import { Pagination } from '@/components/ui/Pagination';
import { CardSkeleton } from '@/components/ui/Skeleton';
import { usePaginatedResource } from '@/hooks/usePaginatedResource';
import { useSubmit } from '@/hooks/useSubmit';
import PanelLayout from '@/layouts/PanelLayout';
import { format_day } from '@/lib/format';
import { first_error, request_json } from '@/lib/http';
import { delivery_status_labels, delivery_status_tones, order_status_labels } from '@/lib/labels';
import type { DeliveryListItem, DeliverySlot, DeliveryStatus, SlotOption } from '@/types/store';

interface Props {
    today: string;
    can_manage: boolean;
    can_configure: boolean;
    delivery_slots: SlotOption[];
}

interface Operator {
    id: number;
    name: string;
}

export default function DeliveriesIndex({ today, can_manage, can_configure, delivery_slots }: Props) {
    const [is_configuring, set_is_configuring] = useState(false);
    const [date, set_date] = useState(today);
    const [status, set_status] = useState<DeliveryStatus | ''>('');
    const [operator, set_operator] = useState('');
    const [page_number, set_page_number] = useState(1);
    const [operators, set_operators] = useState<Operator[]>([]);

    useEffect(() => {
        if (!can_manage) return;
        request_json<Operator[]>('GET', '/panel/api/delivery-operators')
            .then(set_operators)
            .catch(() => set_operators([]));
    }, [can_manage]);

    const { page, is_loading, error, reload } = usePaginatedResource<DeliveryListItem>('/panel/api/deliveries', {
        date,
        status,
        operator_id: operator === 'none' ? '' : operator,
        unassigned: operator === 'none' ? 'true' : '',
        page: page_number,
        per_page: 20,
    });

    const change_filter = (apply: () => void) => {
        apply();
        set_page_number(1);
    };

    return (
        <PanelLayout
            title="Entregas"
            actions={
                can_configure &&
                !is_configuring && (
                    <Button variant="secondary" onClick={() => set_is_configuring(true)}>
                        Reglas de entrega
                    </Button>
                )
            }
        >
            {is_configuring && (
                <div className="mb-6">
                    <DeliveryRulesForm on_close={() => set_is_configuring(false)} />
                </div>
            )}
            <div className="mb-4 flex flex-wrap items-center gap-3">
                <input
                    type="date"
                    value={date}
                    onChange={(event) => change_filter(() => set_date(event.target.value))}
                    aria-label="Fecha de entrega"
                    className="rounded-md border border-zinc-300 bg-white px-2 py-1.5 text-sm"
                />
                <Button variant="secondary" size="sm" onClick={() => change_filter(() => set_date(today))}>
                    Hoy
                </Button>
                <Button variant="ghost" size="sm" onClick={() => change_filter(() => set_date(''))}>
                    Todas las fechas
                </Button>
                <select
                    value={status}
                    onChange={(event) => change_filter(() => set_status(event.target.value as DeliveryStatus | ''))}
                    aria-label="Filtrar por estado"
                    className="rounded-md border border-zinc-300 bg-white px-2 py-1.5 text-sm"
                >
                    <option value="">Todos los estados</option>
                    {Object.entries(delivery_status_labels).map(([value, label]) => (
                        <option key={value} value={value}>
                            {label}
                        </option>
                    ))}
                </select>
                {can_manage && (
                    <select
                        value={operator}
                        onChange={(event) => change_filter(() => set_operator(event.target.value))}
                        aria-label="Filtrar por repartidor"
                        className="rounded-md border border-zinc-300 bg-white px-2 py-1.5 text-sm"
                    >
                        <option value="">Todos los repartidores</option>
                        <option value="none">Sin repartidor</option>
                        {operators.map((member) => (
                            <option key={member.id} value={member.id}>
                                {member.name}
                            </option>
                        ))}
                    </select>
                )}
            </div>

            {error ? (
                <ErrorState message={error} on_retry={reload} />
            ) : is_loading && !page ? (
                <div className="grid gap-4 lg:grid-cols-2">
                    <CardSkeleton />
                    <CardSkeleton />
                </div>
            ) : page?.data.length === 0 ? (
                <EmptyState
                    title="No hay entregas que coincidan"
                    description={
                        can_manage
                            ? 'Aquí aparecen los pedidos pagados con su dirección de entrega.'
                            : 'Aquí aparecen las entregas que te asignen.'
                    }
                />
            ) : (
                <div className={`grid gap-4 lg:grid-cols-2 ${is_loading ? 'opacity-60 transition-opacity' : ''}`}>
                    {page?.data.map((delivery) => (
                        <DeliveryCard
                            key={delivery.id}
                            delivery={delivery}
                            can_manage={can_manage}
                            operators={operators}
                            slots={delivery_slots}
                            today={today}
                            on_changed={reload}
                        />
                    ))}
                </div>
            )}

            {page && !error && page.data.length > 0 && (
                <div className="mt-4 overflow-hidden rounded-xl border border-zinc-200 bg-white">
                    <Pagination page={page} is_loading={is_loading} on_change={set_page_number} />
                </div>
            )}
        </PanelLayout>
    );
}

interface CardProps {
    delivery: DeliveryListItem;
    can_manage: boolean;
    operators: Operator[];
    slots: SlotOption[];
    today: string;
    on_changed: () => void;
}

function DeliveryCard({ delivery: initial, can_manage, operators, slots, today, on_changed }: CardProps) {
    const [delivery, set_delivery] = useState(initial);
    const [panel, set_panel] = useState<'none' | 'schedule' | 'failed'>('none');
    const { errors, form_error, is_saving, submit } = useSubmit();

    useEffect(() => set_delivery(initial), [initial]);

    const map_url =
        delivery.google_maps_url ??
        (delivery.latitude && delivery.longitude
            ? `https://www.google.com/maps?q=${delivery.latitude},${delivery.longitude}`
            : null);
    const is_out = delivery.order_status === 'out_for_delivery';
    const can_leave = delivery.order_status === 'ready_for_delivery';
    const can_schedule = can_manage && !is_out && delivery.order_status !== 'delivered';

    const report = (status: 'on_the_way' | 'delivered' | 'failed', notes?: string) =>
        submit(async () => {
            const updated = await request_json<DeliveryListItem>(
                'POST',
                `/panel/api/deliveries/${delivery.id}/updates`,
                { body: { status, notes } },
            );
            set_delivery(updated);
            set_panel('none');
            on_changed();
        });

    const report_failure = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        const notes = new FormData(event.currentTarget).get('notes');
        void report('failed', typeof notes === 'string' ? notes : '');
    };

    const schedule = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        const data = new FormData(event.currentTarget);
        const operator_id = data.get('assigned_operator_id');
        void submit(async () => {
            const updated = await request_json<DeliveryListItem>('PUT', `/panel/api/deliveries/${delivery.id}`, {
                body: {
                    assigned_operator_id: operator_id ? Number(operator_id) : null,
                    delivery_date: data.get('delivery_date'),
                    slot: data.get('slot'),
                },
            });
            set_delivery(updated);
            set_panel('none');
            on_changed();
        });
    };

    const current_slot: DeliverySlot | undefined = slots.find(
        (slot) => slot.start === delivery.delivery_time_start,
    )?.value;

    return (
        <article className="flex flex-col gap-3 rounded-xl border border-zinc-200 bg-white p-4">
            <header className="flex flex-wrap items-start justify-between gap-2">
                <div>
                    <p className="text-sm font-semibold text-zinc-900">
                        {format_day(delivery.delivery_date)} · {delivery.delivery_time_start}–
                        {delivery.delivery_time_end}
                    </p>
                    <p className="text-xs text-zinc-500">
                        {can_manage ? (
                            <Link href={`/panel/pedidos/${delivery.order_id}`} className="hover:underline">
                                Pedido {delivery.order_number}
                            </Link>
                        ) : (
                            <>Pedido {delivery.order_number}</>
                        )}{' '}
                        · {order_status_labels[delivery.order_status]}
                    </p>
                </div>
                <Badge
                    label={delivery_status_labels[delivery.delivery_status]}
                    tone={delivery_status_tones[delivery.delivery_status]}
                />
            </header>

            <dl className="grid gap-1 text-sm">
                <div>
                    <dt className="sr-only">Recibe</dt>
                    <dd className="font-medium text-zinc-900">
                        {delivery.recipient_name} ·{' '}
                        <a href={`tel:${delivery.recipient_phone.replace(/\s/g, '')}`} className="text-sky-700">
                            {delivery.recipient_phone}
                        </a>
                    </dd>
                </div>
                <div>
                    <dt className="sr-only">Dirección</dt>
                    <dd className="text-zinc-700">
                        {delivery.address_text}, {delivery.district}
                        {delivery.reference && (
                            <span className="block text-xs text-zinc-500">Ref.: {delivery.reference}</span>
                        )}
                        {map_url && (
                            <a
                                href={map_url}
                                target="_blank"
                                rel="noreferrer"
                                className="block text-xs text-sky-700 hover:underline"
                            >
                                Abrir en el mapa
                            </a>
                        )}
                    </dd>
                </div>
                <div>
                    <dt className="sr-only">Productos</dt>
                    <dd>
                        <ul className="text-xs text-zinc-600">
                            {delivery.items.map((item, index) => (
                                <li key={index}>
                                    {item.quantity} × {item.name}
                                </li>
                            ))}
                        </ul>
                    </dd>
                </div>
                {delivery.customer_notes && (
                    <p className="text-xs text-zinc-500">Nota del cliente: {delivery.customer_notes}</p>
                )}
                {delivery.delivery_notes && (
                    <p className="text-xs text-red-700">Última novedad: {delivery.delivery_notes}</p>
                )}
                <p className="text-xs text-zinc-500">Repartidor: {delivery.operator?.name ?? 'sin asignar'}</p>
            </dl>

            {form_error && <p className="text-sm text-red-600">{form_error}</p>}
            {first_error(errors, 'status') && <p className="text-sm text-red-600">{first_error(errors, 'status')}</p>}

            {panel === 'failed' && (
                <form onSubmit={report_failure} className="flex flex-col gap-2">
                    <Field label="¿Qué pasó?" error={first_error(errors, 'notes')}>
                        <textarea name="notes" rows={2} maxLength={500} className={input_class} />
                    </Field>
                    <div className="flex gap-2">
                        <Button type="submit" variant="danger" size="sm" disabled={is_saving}>
                            Registrar
                        </Button>
                        <Button variant="ghost" size="sm" onClick={() => set_panel('none')}>
                            Volver
                        </Button>
                    </div>
                </form>
            )}

            {panel === 'schedule' && (
                <form onSubmit={schedule} className="grid gap-3 sm:grid-cols-3">
                    <Field label="Repartidor" error={first_error(errors, 'assigned_operator_id')}>
                        <select
                            name="assigned_operator_id"
                            defaultValue={delivery.operator?.id ?? ''}
                            className={input_class}
                        >
                            <option value="">Sin asignar</option>
                            {operators.map((member) => (
                                <option key={member.id} value={member.id}>
                                    {member.name}
                                </option>
                            ))}
                        </select>
                    </Field>
                    <Field label="Fecha" error={first_error(errors, 'delivery_date')}>
                        <input
                            type="date"
                            name="delivery_date"
                            min={today}
                            defaultValue={delivery.delivery_date}
                            className={input_class}
                        />
                    </Field>
                    <Field label="Horario" error={first_error(errors, 'slot')}>
                        <select name="slot" defaultValue={current_slot ?? slots[0]?.value} className={input_class}>
                            {slots.map((slot) => (
                                <option key={slot.value} value={slot.value}>
                                    {slot.start}–{slot.end}
                                </option>
                            ))}
                        </select>
                    </Field>
                    <div className="flex gap-2 sm:col-span-3">
                        <Button type="submit" size="sm" disabled={is_saving}>
                            Guardar
                        </Button>
                        <Button variant="ghost" size="sm" onClick={() => set_panel('none')}>
                            Volver
                        </Button>
                    </div>
                </form>
            )}

            {panel === 'none' && (
                <footer className="flex flex-wrap gap-2">
                    {can_leave && (
                        <Button size="sm" disabled={is_saving} onClick={() => void report('on_the_way')}>
                            Salí a entregar
                        </Button>
                    )}
                    {is_out && (
                        <>
                            <Button size="sm" disabled={is_saving} onClick={() => void report('delivered')}>
                                Entregado
                            </Button>
                            <Button variant="danger" size="sm" onClick={() => set_panel('failed')}>
                                No se pudo entregar
                            </Button>
                        </>
                    )}
                    {can_schedule && (
                        <Button variant="secondary" size="sm" onClick={() => set_panel('schedule')}>
                            Programar
                        </Button>
                    )}
                </footer>
            )}
        </article>
    );
}
