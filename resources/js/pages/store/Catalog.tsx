import { Link } from '@inertiajs/react';
import { useState } from 'react';

import { EmptyState } from '@/components/ui/EmptyState';
import { ErrorState } from '@/components/ui/ErrorState';
import { Pagination } from '@/components/ui/Pagination';
import { Skeleton } from '@/components/ui/Skeleton';
import { useDebouncedValue } from '@/hooks/useDebouncedValue';
import { usePaginatedResource } from '@/hooks/usePaginatedResource';
import { ContactForm } from '@/components/store/ContactForm';
import StoreLayout, { type StoreSummary } from '@/layouts/StoreLayout';
import { format_money } from '@/lib/format';

interface StoreCategory {
    name: string;
    slug: string;
}

interface StoreProduct {
    name: string;
    slug: string;
    price_from: string | null;
    has_price_range: boolean;
    in_stock: boolean;
    is_featured: boolean;
    image_url: string | null;
}

interface Props {
    store: StoreSummary;
    categories: StoreCategory[];
}

export default function Catalog({ store, categories }: Props) {
    const [search, set_search] = useState('');
    const [category, set_category] = useState('');
    const [page_number, set_page_number] = useState(1);
    const debounced_search = useDebouncedValue(search);

    const { page, is_loading, error, reload } = usePaginatedResource<StoreProduct>(
        `/tienda/${store.slug}/api/productos`,
        {
            search: debounced_search,
            category,
            page: page_number,
        },
    );

    const choose_category = (slug: string) => {
        set_category(slug);
        set_page_number(1);
    };

    return (
        <StoreLayout store={store} title="Catálogo">
            <Hero store={store} />
            <Featured store_slug={store.slug} />

            <h2 id="catalogo" className="mb-4 scroll-mt-24 text-xl font-semibold tracking-tight">
                Catálogo
            </h2>
            <div className="mb-6 flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
                <nav aria-label="Categorías" className="flex flex-wrap gap-2">
                    <CategoryChip label="Todo" is_active={category === ''} on_click={() => choose_category('')} />
                    {categories.map((item) => (
                        <CategoryChip
                            key={item.slug}
                            label={item.name}
                            is_active={category === item.slug}
                            on_click={() => choose_category(item.slug)}
                        />
                    ))}
                </nav>
                <input
                    type="search"
                    value={search}
                    onChange={(event) => {
                        set_search(event.target.value);
                        set_page_number(1);
                    }}
                    placeholder="Buscar productos"
                    aria-label="Buscar productos"
                    className="w-full rounded-full border border-zinc-300 px-4 py-2 text-sm sm:max-w-xs"
                />
            </div>

            {error ? (
                <ErrorState message={error} on_retry={reload} />
            ) : is_loading && !page ? (
                <ProductGridSkeleton />
            ) : page?.data.length === 0 ? (
                <EmptyState title="No encontramos productos" description="Prueba con otra búsqueda o categoría." />
            ) : (
                <ul
                    className={`grid grid-cols-2 gap-x-4 gap-y-8 sm:grid-cols-3 lg:grid-cols-4 ${
                        is_loading ? 'opacity-60 transition-opacity' : ''
                    }`}
                >
                    {page?.data.map((product) => (
                        <li key={product.slug}>
                            <ProductCard store_slug={store.slug} product={product} />
                        </li>
                    ))}
                </ul>
            )}

            {page && !error && page.last_page > 1 && (
                <div className="mt-8 overflow-hidden rounded-xl border border-zinc-200">
                    <Pagination page={page} is_loading={is_loading} on_change={set_page_number} />
                </div>
            )}

            <Benefits />
            <ContactForm store={store} />
        </StoreLayout>
    );
}

interface CategoryChipProps {
    label: string;
    is_active: boolean;
    on_click: () => void;
}

function CategoryChip({ label, is_active, on_click }: CategoryChipProps) {
    return (
        <button
            type="button"
            onClick={on_click}
            aria-pressed={is_active}
            className={`rounded-full px-3.5 py-1.5 text-sm font-medium ${
                is_active ? 'bg-zinc-900 text-white' : 'bg-zinc-100 text-zinc-700 hover:bg-zinc-200'
            }`}
        >
            {label}
        </button>
    );
}

function ProductCard({ store_slug, product }: { store_slug: string; product: StoreProduct }) {
    return (
        <Link href={`/tienda/${store_slug}/productos/${product.slug}`} className="group flex flex-col gap-2">
            <div className="relative aspect-square overflow-hidden rounded-xl bg-zinc-100">
                {product.image_url ? (
                    <img
                        src={product.image_url}
                        alt={product.name}
                        loading="lazy"
                        className="size-full object-cover transition-transform group-hover:scale-105"
                    />
                ) : (
                    <span className="flex size-full items-center justify-center text-xs text-zinc-400">Sin imagen</span>
                )}
                {!product.in_stock && (
                    <span className="absolute top-2 left-2 rounded-full bg-white/90 px-2 py-0.5 text-xs font-medium text-zinc-700">
                        Agotado
                    </span>
                )}
            </div>
            <p className="text-sm font-medium text-zinc-900">{product.name}</p>
            {product.price_from && (
                <p className="text-sm text-zinc-700">
                    {product.has_price_range && 'Desde '}
                    {format_money(product.price_from)}
                </p>
            )}
        </Link>
    );
}

function ProductGridSkeleton({ count = 8 }: { count?: number }) {
    return (
        <ul
            aria-busy="true"
            aria-label="Cargando"
            className="grid grid-cols-2 gap-x-4 gap-y-8 sm:grid-cols-3 lg:grid-cols-4"
        >
            {Array.from({ length: count }, (_, index) => (
                <li key={index} className="flex flex-col gap-2">
                    <Skeleton className="aspect-square w-full rounded-xl" />
                    <Skeleton className="h-4 w-3/4" />
                    <Skeleton className="h-4 w-1/3" />
                </li>
            ))}
        </ul>
    );
}

function Hero({ store }: { store: StoreSummary }) {
    return (
        <section className="mb-10 rounded-2xl bg-zinc-900 px-6 py-12 text-white sm:px-10 sm:py-16">
            <p className="text-sm font-medium text-zinc-400">Bienvenido a</p>
            <h1 className="mt-1 text-3xl font-semibold tracking-tight sm:text-4xl">{store.name}</h1>
            <p className="mt-3 max-w-lg text-sm text-zinc-300 sm:text-base">
                Elige tus productos, programa la entrega a tu domicilio y sigue tu pedido con un código.
            </p>
            <a
                href="#catalogo"
                className="mt-6 inline-block rounded-full bg-white px-5 py-2.5 text-sm font-medium text-zinc-900 hover:bg-zinc-100"
            >
                Ver catálogo
            </a>
        </section>
    );
}

function Featured({ store_slug }: { store_slug: string }) {
    const { page, is_loading } = usePaginatedResource<StoreProduct>(`/tienda/${store_slug}/api/productos`, {
        featured: true,
        per_page: 4,
    });

    if (!is_loading && (!page || page.data.length === 0)) {
        return null;
    }

    return (
        <section className="mb-12" aria-labelledby="destacados">
            <h2 id="destacados" className="mb-4 text-xl font-semibold tracking-tight">
                Destacados
            </h2>
            {is_loading && !page ? (
                <ProductGridSkeleton count={4} />
            ) : (
                <ul className="grid grid-cols-2 gap-x-4 gap-y-8 sm:grid-cols-4">
                    {page?.data.map((product) => (
                        <li key={product.slug}>
                            <ProductCard store_slug={store_slug} product={product} />
                        </li>
                    ))}
                </ul>
            )}
        </section>
    );
}

const benefits = [
    { title: 'Entrega a domicilio', text: 'Elige el día y el horario que mejor te acomode.' },
    { title: 'Boleta o factura', text: 'Pide tu comprobante con DNI o RUC al finalizar la compra.' },
    { title: 'Sigue tu pedido', text: 'Con tu código de 16 dígitos ves el avance en todo momento.' },
];

function Benefits() {
    return (
        <section aria-label="Beneficios" className="mt-16 grid gap-4 sm:grid-cols-3">
            {benefits.map((benefit) => (
                <div key={benefit.title} className="rounded-xl border border-zinc-200 p-5">
                    <h3 className="text-sm font-semibold">{benefit.title}</h3>
                    <p className="mt-1 text-sm text-zinc-600">{benefit.text}</p>
                </div>
            ))}
        </section>
    );
}
