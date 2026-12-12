import { Link, router } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

import { Button } from '@/components/ui/Button';
import { EmptyState } from '@/components/ui/EmptyState';
import { ErrorState } from '@/components/ui/ErrorState';
import { Field, TextField, input_class } from '@/components/ui/Field';
import { Pagination } from '@/components/ui/Pagination';
import { TableSkeleton } from '@/components/ui/Skeleton';
import { StatusBadge } from '@/components/ui/StatusBadge';
import { useDebouncedValue } from '@/hooks/useDebouncedValue';
import { useJsonResource } from '@/hooks/useJsonResource';
import { usePaginatedResource } from '@/hooks/usePaginatedResource';
import { useSubmit } from '@/hooks/useSubmit';
import PanelLayout from '@/layouts/PanelLayout';
import { format_money } from '@/lib/format';
import { first_error, request_json } from '@/lib/http';
import type { CategoryOption, ProductDetail, ProductListItem, StatusFilter } from '@/types/catalog';

const PRODUCTS_URL = '/panel/api/products';
const COLUMNS = 5;

interface Props {
    can_manage: boolean;
}

export default function ProductsIndex({ can_manage }: Props) {
    const [search, set_search] = useState('');
    const [category_id, set_category_id] = useState('');
    const [status, set_status] = useState<StatusFilter | ''>('');
    const [page_number, set_page_number] = useState(1);
    const [is_creating, set_is_creating] = useState(false);
    const debounced_search = useDebouncedValue(search);
    const categories = useJsonResource<CategoryOption[]>('/panel/api/categories/options');

    const { page, is_loading, error, reload } = usePaginatedResource<ProductListItem>(PRODUCTS_URL, {
        search: debounced_search,
        category_id,
        status,
        page: page_number,
        per_page: 15,
    });

    const change_filter = (apply: () => void) => {
        apply();
        set_page_number(1);
    };

    return (
        <PanelLayout
            title="Productos"
            actions={can_manage && <Button onClick={() => set_is_creating(true)}>Nuevo producto</Button>}
        >
            {is_creating && (
                <NewProductForm categories={categories.data ?? []} on_cancel={() => set_is_creating(false)} />
            )}

            <section className="overflow-hidden rounded-xl border border-zinc-200 bg-white">
                <div className="flex flex-wrap items-center gap-3 border-b border-zinc-100 p-4">
                    <input
                        type="search"
                        value={search}
                        onChange={(event) => change_filter(() => set_search(event.target.value))}
                        placeholder="Buscar por nombre o SKU"
                        aria-label="Buscar"
                        className="w-full max-w-xs rounded-md border border-zinc-300 px-3 py-1.5 text-sm"
                    />
                    <select
                        value={category_id}
                        onChange={(event) => change_filter(() => set_category_id(event.target.value))}
                        aria-label="Filtrar por categoría"
                        className="rounded-md border border-zinc-300 bg-white px-2 py-1.5 text-sm"
                    >
                        <option value="">Todas las categorías</option>
                        {categories.data?.map((category) => (
                            <option key={category.id} value={category.id}>
                                {category.name}
                            </option>
                        ))}
                    </select>
                    <select
                        value={status}
                        onChange={(event) => change_filter(() => set_status(event.target.value as StatusFilter | ''))}
                        aria-label="Filtrar por estado"
                        className="rounded-md border border-zinc-300 bg-white px-2 py-1.5 text-sm"
                    >
                        <option value="">Todos</option>
                        <option value="active">Activos</option>
                        <option value="inactive">Inactivos</option>
                    </select>
                </div>

                {error ? (
                    <ErrorState message={error} on_retry={reload} />
                ) : (
                    <table className="w-full text-left text-sm">
                        <thead className="bg-zinc-50 text-xs text-zinc-500 uppercase">
                            <tr>
                                <th className="px-4 py-2.5 font-medium">Producto</th>
                                <th className="px-4 py-2.5 font-medium">Categoría</th>
                                <th className="px-4 py-2.5 font-medium">Precio base</th>
                                <th className="px-4 py-2.5 font-medium">Stock</th>
                                <th className="px-4 py-2.5 font-medium">Estado</th>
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
                                                title="No hay productos que coincidan"
                                                description="Cambia los filtros o crea tu primer producto."
                                            />
                                        </td>
                                    </tr>
                                )}
                                {page?.data.map((product) => (
                                    <ProductRow key={product.id} product={product} />
                                ))}
                            </tbody>
                        )}
                    </table>
                )}

                {page && !error && <Pagination page={page} is_loading={is_loading} on_change={set_page_number} />}
            </section>
        </PanelLayout>
    );
}

function ProductRow({ product }: { product: ProductListItem }) {
    const href = `/panel/catalogo/productos/${product.id}`;

    return (
        <tr className="border-t border-zinc-100 hover:bg-zinc-50/60">
            <td className="px-4 py-3">
                <Link href={href} className="flex items-center gap-3">
                    <Thumbnail url={product.image_url} name={product.name} />
                    <span>
                        <span className="block font-medium text-zinc-900">
                            {product.name}
                            {product.is_featured && <span className="ml-2 text-xs text-amber-600">Destacado</span>}
                        </span>
                        <span className="block text-xs text-zinc-500">
                            {product.sku ?? 'Sin SKU'} · {product.variants_count}{' '}
                            {product.variants_count === 1 ? 'variante' : 'variantes'}
                        </span>
                    </span>
                </Link>
            </td>
            <td className="px-4 py-3 text-zinc-600">{product.category?.name ?? '—'}</td>
            <td className="px-4 py-3 text-zinc-900 tabular-nums">{format_money(product.base_price)}</td>
            <td className="px-4 py-3 tabular-nums">
                <span className={product.stock_total > 0 ? 'text-zinc-900' : 'text-red-600'}>
                    {product.stock_total}
                </span>
            </td>
            <td className="px-4 py-3">
                <StatusBadge is_active={product.is_active} />
            </td>
        </tr>
    );
}

function Thumbnail({ url, name }: { url: string | null; name: string }) {
    if (!url) {
        return (
            <span className="flex size-10 shrink-0 items-center justify-center rounded-md bg-zinc-100 text-xs text-zinc-400">
                —
            </span>
        );
    }

    return <img src={url} alt={name} loading="lazy" className="size-10 shrink-0 rounded-md object-cover" />;
}

interface NewProductFormProps {
    categories: CategoryOption[];
    on_cancel: () => void;
}

function NewProductForm({ categories, on_cancel }: NewProductFormProps) {
    const { errors, form_error, is_saving, submit } = useSubmit();

    const save = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const data = new FormData(event.currentTarget);
        const initial_stock = data.get('initial_stock');

        void submit(async () => {
            const product = await request_json<ProductDetail>('POST', PRODUCTS_URL, {
                body: {
                    name: data.get('name'),
                    category_id: data.get('category_id') ? Number(data.get('category_id')) : null,
                    base_price: data.get('base_price'),
                    sku: data.get('sku') || null,
                    initial_stock: initial_stock ? Number(initial_stock) : null,
                    is_featured: data.get('is_featured') === 'on',
                },
            });
            router.visit(`/panel/catalogo/productos/${product.id}`);
        }, 'No se pudo crear el producto.');
    };

    return (
        <form onSubmit={save} className="mb-6 grid gap-4 rounded-xl border border-zinc-200 bg-white p-5 sm:grid-cols-3">
            <TextField name="name" label="Nombre" error={first_error(errors, 'name')} className="sm:col-span-2" />
            <Field label="Categoría" error={first_error(errors, 'category_id')}>
                <select name="category_id" defaultValue="" className={input_class}>
                    <option value="">Sin categoría</option>
                    {categories
                        .filter((category) => category.is_active)
                        .map((category) => (
                            <option key={category.id} value={category.id}>
                                {category.name}
                            </option>
                        ))}
                </select>
            </Field>
            <TextField
                name="base_price"
                label="Precio base (S/)"
                type="number"
                step="0.01"
                min="0"
                placeholder="0.00"
                error={first_error(errors, 'base_price')}
            />
            <TextField name="sku" label="SKU (opcional)" error={first_error(errors, 'sku')} />
            <TextField
                name="initial_stock"
                label="Stock inicial"
                type="number"
                min="0"
                step="1"
                placeholder="0"
                error={first_error(errors, 'initial_stock')}
            />
            <label className="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-3">
                <input type="checkbox" name="is_featured" className="rounded border-zinc-300" />
                Destacar en la tienda
            </label>
            <div className="flex items-center justify-end gap-2 sm:col-span-3">
                {form_error && <p className="mr-auto text-sm text-red-600">{form_error}</p>}
                <Button variant="ghost" onClick={on_cancel}>
                    Cancelar
                </Button>
                <Button type="submit" disabled={is_saving}>
                    {is_saving ? 'Creando…' : 'Crear y continuar'}
                </Button>
            </div>
        </form>
    );
}
