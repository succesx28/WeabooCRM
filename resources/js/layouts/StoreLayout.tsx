import { Head, Link } from '@inertiajs/react';
import { type ReactNode, useEffect, useState } from 'react';

import { cart_api, on_cart_change } from '@/lib/cart';
import { request_json } from '@/lib/http';
import type { CartView } from '@/types/store';

export interface StoreSummary {
    name: string;
    slug: string;
}

interface StoreLayoutProps {
    store: StoreSummary;
    title: string;
    children: ReactNode;
}

export default function StoreLayout({ store, title, children }: StoreLayoutProps) {
    const item_count = useCartCount(store.slug);

    return (
        <>
            <Head title={`${title} · ${store.name}`} />
            <div className="flex min-h-screen flex-col bg-white text-zinc-900">
                <header className="sticky top-0 z-10 border-b border-zinc-200 bg-white/95 backdrop-blur">
                    <div className="mx-auto flex max-w-6xl items-center justify-between gap-4 px-4 py-4">
                        <Link href={`/tienda/${store.slug}`} className="text-lg font-semibold tracking-tight">
                            {store.name}
                        </Link>
                        <nav aria-label="Tienda" className="flex items-center gap-5 text-sm">
                            <Link href="/pedido" className="text-zinc-600 hover:text-zinc-900">
                                Seguir mi pedido
                            </Link>
                            <Link
                                href={`/tienda/${store.slug}/carrito`}
                                className="flex items-center gap-2 rounded-full bg-zinc-900 px-3.5 py-1.5 font-medium text-white hover:bg-zinc-800"
                            >
                                Carrito
                                <span
                                    aria-label={`${item_count ?? 0} productos`}
                                    className="min-w-5 rounded-full bg-white px-1.5 text-center text-xs text-zinc-900"
                                >
                                    {item_count ?? '·'}
                                </span>
                            </Link>
                        </nav>
                    </div>
                </header>
                <main className="mx-auto w-full max-w-6xl flex-1 px-4 py-8">{children}</main>
                <footer className="border-t border-zinc-100 bg-zinc-50">
                    <div className="mx-auto flex max-w-6xl flex-col gap-2 px-4 py-8 text-sm text-zinc-500 sm:flex-row sm:justify-between">
                        <p>
                            <span className="font-medium text-zinc-700">{store.name}</span> · Precios en soles (PEN),
                            con IGV incluido.
                        </p>
                        <Link href="/pedido" className="hover:text-zinc-900">
                            Consultar el estado de un pedido
                        </Link>
                    </div>
                </footer>
            </div>
        </>
    );
}

/** Units in the visitor's cart: loaded once, then kept current by pages that change the cart. */
function useCartCount(store_slug: string): number | null {
    const [count, set_count] = useState<number | null>(null);

    useEffect(() => {
        const controller = new AbortController();
        request_json<CartView>('GET', cart_api(store_slug), { signal: controller.signal })
            .then((cart) => set_count(cart.item_count))
            .catch(() => undefined);

        const stop_listening = on_cart_change((cart) => set_count(cart.item_count));

        return () => {
            controller.abort();
            stop_listening();
        };
    }, [store_slug]);

    return count;
}
