import { Head, router } from '@inertiajs/react';
import { useState } from 'react';

import { Button } from '@/components/ui/Button';
import { input_class } from '@/components/ui/Field';
import { format_date_time, format_day } from '@/lib/format';
import { delivery_status_labels, order_status_labels, payment_status_labels } from '@/lib/labels';
import type { OrderStatus, TrackedOrder } from '@/types/store';

interface Props {
    searched: boolean;
    order: TrackedOrder | null;
}

const progress: OrderStatus[] = ['pending_payment', 'paid', 'preparing', 'out_for_delivery', 'delivered'];

export default function Tracking({ searched, order }: Props) {
    return (
        <>
            <Head title={order ? `Pedido ${order.order_number}` : 'Seguir mi pedido'} />
            <div className="min-h-screen bg-zinc-50 px-4 py-12 text-zinc-900">
                <div className="mx-auto flex max-w-xl flex-col gap-6">
                    <header className="text-center">
                        <h1 className="text-2xl font-semibold tracking-tight">Seguir mi pedido</h1>
                        <p className="mt-1 text-sm text-zinc-500">
                            Ingresa el código de 16 dígitos que recibiste al comprar.
                        </p>
                    </header>

                    <LookupForm />

                    {searched && !order && (
                        <p role="alert" className="rounded-lg border border-zinc-200 bg-white p-4 text-center text-sm">
                            No encontramos un pedido con ese código. Revisa que los 16 dígitos estén completos.
                        </p>
                    )}

                    {order && <OrderCard order={order} />}
                </div>
            </div>
        </>
    );
}

function LookupForm() {
    const [code, set_code] = useState('');
    const [is_searching, set_is_searching] = useState(false);
    const digits = code.replace(/\D/g, '');

    return (
        <form
            className="flex gap-2"
            onSubmit={(event) => {
                event.preventDefault();
                if (digits.length !== 16) return;
                router.visit(`/pedido/${digits}`, {
                    onStart: () => set_is_searching(true),
                    onFinish: () => set_is_searching(false),
                });
            }}
        >
            <input
                value={code}
                onChange={(event) => set_code(event.target.value)}
                inputMode="numeric"
                autoComplete="off"
                placeholder="0000 0000 0000 0000"
                aria-label="Código de seguimiento"
                className={`${input_class} flex-1 font-mono tracking-widest`}
            />
            <Button type="submit" disabled={digits.length !== 16 || is_searching}>
                {is_searching ? 'Buscando…' : 'Buscar'}
            </Button>
        </form>
    );
}

function OrderCard({ order }: { order: TrackedOrder }) {
    const is_closed = order.status === 'cancelled' || order.status === 'refunded';
    const reached = progress.indexOf(order.status === 'ready_for_delivery' ? 'preparing' : order.status);

    return (
        <article className="flex flex-col gap-5 rounded-xl border border-zinc-200 bg-white p-6">
            <div className="flex items-start justify-between gap-4">
                <div>
                    <p className="text-xs text-zinc-500">{order.store_name}</p>
                    <h2 className="text-lg font-semibold">Pedido {order.order_number}</h2>
                </div>
                <span className="rounded-full bg-zinc-900 px-3 py-1 text-xs font-medium text-white">
                    {order_status_labels[order.status]}
                </span>
            </div>

            {!is_closed && (
                <ol className="grid grid-cols-5 gap-1" aria-label="Avance del pedido">
                    {progress.map((step, index) => (
                        <li key={step} className="flex flex-col gap-1.5">
                            <span
                                className={`h-1.5 rounded-full ${index <= reached ? 'bg-emerald-500' : 'bg-zinc-200'}`}
                            />
                            <span className={`text-[11px] ${index <= reached ? 'text-zinc-900' : 'text-zinc-400'}`}>
                                {order_status_labels[step]}
                            </span>
                        </li>
                    ))}
                </ol>
            )}

            <dl className="grid grid-cols-2 gap-4 text-sm">
                <div>
                    <dt className="text-xs text-zinc-500">Pago</dt>
                    <dd>{payment_status_labels[order.payment_status]}</dd>
                </div>
                {order.delivery_status && (
                    <div>
                        <dt className="text-xs text-zinc-500">Entrega</dt>
                        <dd>{delivery_status_labels[order.delivery_status]}</dd>
                    </div>
                )}
                {order.delivery_date && (
                    <div>
                        <dt className="text-xs text-zinc-500">Fecha de entrega</dt>
                        <dd>
                            {format_day(order.delivery_date)}
                            {order.delivery_window && (
                                <span className="block text-zinc-500">{order.delivery_window}</span>
                            )}
                        </dd>
                    </div>
                )}
                {order.district && (
                    <div>
                        <dt className="text-xs text-zinc-500">Distrito</dt>
                        <dd>{order.district}</dd>
                    </div>
                )}
            </dl>

            <ul className="flex flex-col gap-1 border-t border-zinc-100 pt-4 text-sm">
                {order.items.map((item, index) => (
                    <li key={index}>
                        {item.quantity} × {item.name}
                        <span className="text-zinc-500"> · {item.variant_name}</span>
                    </li>
                ))}
            </ul>

            <p className="text-xs text-zinc-400">
                Pedido el {format_date_time(order.created_at)} · Actualizado el {format_date_time(order.updated_at)}
            </p>
        </article>
    );
}
