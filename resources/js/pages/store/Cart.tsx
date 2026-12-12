import { Link } from '@inertiajs/react';
import { useState } from 'react';

import { Button } from '@/components/ui/Button';
import { EmptyState } from '@/components/ui/EmptyState';
import { ErrorState } from '@/components/ui/ErrorState';
import { Skeleton } from '@/components/ui/Skeleton';
import { useJsonResource } from '@/hooks/useJsonResource';
import StoreLayout, { type StoreSummary } from '@/layouts/StoreLayout';
import { announce_cart, cart_api } from '@/lib/cart';
import { format_money } from '@/lib/format';
import { HttpError, first_error, request_json } from '@/lib/http';
import type { CartLine, CartView } from '@/types/store';

interface Props {
    store: StoreSummary;
}

export default function Cart({ store }: Props) {
    const { data: cart, is_loading, error, reload, replace } = useJsonResource<CartView>(cart_api(store.slug));

    const update = (next: CartView) => {
        replace(next);
        announce_cart(next);
    };

    return (
        <StoreLayout store={store} title="Carrito">
            <h1 className="mb-6 text-2xl font-semibold tracking-tight">Tu carrito</h1>

            {error ? (
                <ErrorState message={error} on_retry={reload} />
            ) : is_loading && !cart ? (
                <CartSkeleton />
            ) : !cart || cart.items.length === 0 ? (
                <EmptyState
                    title="Tu carrito está vacío"
                    description="Explora el catálogo y añade lo que te guste."
                    action={
                        <Link
                            href={`/tienda/${store.slug}`}
                            className="rounded-md bg-zinc-900 px-3 py-2 text-sm font-medium text-white"
                        >
                            Ver catálogo
                        </Link>
                    }
                />
            ) : (
                <div className="grid gap-8 lg:grid-cols-[1fr_320px]">
                    <ul className="divide-y divide-zinc-100 rounded-xl border border-zinc-200">
                        {cart.items.map((line) => (
                            <CartRow key={line.id} store_slug={store.slug} line={line} on_change={update} />
                        ))}
                    </ul>

                    <aside className="flex h-fit flex-col gap-4 rounded-xl border border-zinc-200 p-5">
                        <div className="flex justify-between text-sm">
                            <span className="text-zinc-600">Subtotal ({cart.item_count} productos)</span>
                            <span className="font-semibold">{format_money(cart.subtotal)}</span>
                        </div>
                        <p className="text-xs text-zinc-500">
                            En el siguiente paso eliges la fecha y el horario de entrega. El envío se coordina con la
                            tienda.
                        </p>
                        {cart.has_issues && (
                            <p role="alert" className="text-sm text-amber-700">
                                Revisa los productos marcados antes de continuar.
                            </p>
                        )}
                        {cart.has_issues ? (
                            <Button disabled className="py-2.5">
                                Continuar con la compra
                            </Button>
                        ) : (
                            <Link
                                href={`/tienda/${store.slug}/checkout`}
                                className="rounded-md bg-zinc-900 px-3 py-2.5 text-center text-sm font-medium text-white hover:bg-zinc-800"
                            >
                                Continuar con la compra
                            </Link>
                        )}
                    </aside>
                </div>
            )}
        </StoreLayout>
    );
}

interface CartRowProps {
    store_slug: string;
    line: CartLine;
    on_change: (cart: CartView) => void;
}

function CartRow({ store_slug, line, on_change }: CartRowProps) {
    const [is_busy, set_is_busy] = useState(false);
    const [error, set_error] = useState<string | null>(null);
    const item_url = `${cart_api(store_slug)}/items/${line.id}`;
    const max = Math.max(Math.min(line.available, 99), line.quantity);

    const send = async (method: 'PATCH' | 'DELETE', body?: unknown) => {
        set_is_busy(true);
        set_error(null);
        try {
            on_change(await request_json<CartView>(method, item_url, { body }));
        } catch (caught) {
            set_error(
                caught instanceof HttpError
                    ? (first_error(caught.errors, 'quantity') ?? caught.message)
                    : 'No se pudo actualizar el carrito.',
            );
        } finally {
            set_is_busy(false);
        }
    };

    return (
        <li className={`flex gap-4 p-4 ${is_busy ? 'opacity-60' : ''}`}>
            <div className="size-20 shrink-0 overflow-hidden rounded-lg bg-zinc-100">
                {line.image_url && <img src={line.image_url} alt="" className="size-full object-cover" />}
            </div>
            <div className="flex flex-1 flex-col gap-1">
                <div className="flex justify-between gap-4">
                    <Link
                        href={`/tienda/${store_slug}/productos/${line.product_slug}`}
                        className="text-sm font-medium hover:underline"
                    >
                        {line.product_name}
                    </Link>
                    <span className="text-sm font-semibold">{format_money(line.line_total)}</span>
                </div>
                <p className="text-xs text-zinc-500">
                    {line.variant_name} · {format_money(line.unit_price)} c/u
                </p>
                {line.issue && <p className="text-sm text-amber-700">{line.issue}</p>}
                {error && (
                    <p role="alert" className="text-sm text-red-600">
                        {error}
                    </p>
                )}
                <div className="mt-1 flex items-center gap-3">
                    <label className="flex items-center gap-2 text-xs text-zinc-600">
                        Cantidad
                        <select
                            value={line.quantity}
                            disabled={is_busy}
                            onChange={(event) => send('PATCH', { quantity: Number(event.target.value) })}
                            className="rounded-md border border-zinc-300 bg-white px-2 py-1 text-sm"
                        >
                            {Array.from({ length: max }, (_, index) => index + 1).map((value) => (
                                <option key={value} value={value}>
                                    {value}
                                </option>
                            ))}
                        </select>
                    </label>
                    <Button variant="ghost" size="sm" disabled={is_busy} onClick={() => send('DELETE')}>
                        Quitar
                    </Button>
                </div>
            </div>
        </li>
    );
}

function CartSkeleton() {
    return (
        <div aria-busy="true" aria-label="Cargando" className="grid gap-8 lg:grid-cols-[1fr_320px]">
            <div className="flex flex-col gap-4 rounded-xl border border-zinc-200 p-4">
                {Array.from({ length: 3 }, (_, index) => (
                    <div key={index} className="flex gap-4">
                        <Skeleton className="size-20 rounded-lg" />
                        <div className="flex flex-1 flex-col gap-2">
                            <Skeleton className="h-4 w-1/2" />
                            <Skeleton className="h-3 w-1/3" />
                            <Skeleton className="h-6 w-24" />
                        </div>
                    </div>
                ))}
            </div>
            <Skeleton className="h-40 rounded-xl" />
        </div>
    );
}
