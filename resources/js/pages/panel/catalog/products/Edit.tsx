import { Link, usePage } from '@inertiajs/react';
import { type ChangeEvent, type FormEvent, useState } from 'react';

import { Button } from '@/components/ui/Button';
import { EmptyState } from '@/components/ui/EmptyState';
import { ErrorState } from '@/components/ui/ErrorState';
import { Field, TextField, input_class } from '@/components/ui/Field';
import { Pagination } from '@/components/ui/Pagination';
import { Skeleton } from '@/components/ui/Skeleton';
import { StatusBadge } from '@/components/ui/StatusBadge';
import { useJsonResource } from '@/hooks/useJsonResource';
import { usePaginatedResource } from '@/hooks/usePaginatedResource';
import { useSubmit } from '@/hooks/useSubmit';
import PanelLayout from '@/layouts/PanelLayout';
import { format_date_time, format_money } from '@/lib/format';
import { HttpError, first_error, request_json } from '@/lib/http';
import { movement_labels } from '@/lib/labels';
import type { SharedProps } from '@/types';
import type {
    CategoryOption,
    Movement,
    MovementType,
    ProductDetail,
    ProductImage,
    Variant,
    VariantAttribute,
} from '@/types/catalog';

interface Props {
    product_id: number;
    product_name: string;
    can_manage: boolean;
}

const section_class = 'rounded-xl border border-zinc-200 bg-white';

export default function ProductEdit({ product_id, product_name, can_manage }: Props) {
    const { auth } = usePage<SharedProps>().props;
    const product_url = `/panel/api/products/${product_id}`;
    const product = useJsonResource<ProductDetail>(product_url);
    const categories = useJsonResource<CategoryOption[]>('/panel/api/categories/options');
    const [stock_variant_id, set_stock_variant_id] = useState<number | null>(null);

    const detail = product.data;
    const stock_variant = detail?.variants.find((variant) => variant.id === stock_variant_id) ?? null;

    const replace_variant = (updated: Variant) => {
        if (!detail) return;
        product.replace({
            ...detail,
            variants: detail.variants.map((variant) => (variant.id === updated.id ? updated : variant)),
        });
    };

    return (
        <PanelLayout
            title={detail?.name ?? product_name}
            actions={
                <div className="flex items-center gap-3 text-sm">
                    {detail?.is_active && auth?.tenant && (
                        <a
                            href={`/tienda/${auth.tenant.slug}/productos/${detail.slug}`}
                            target="_blank"
                            rel="noreferrer"
                            className="font-medium text-zinc-600 hover:text-zinc-900"
                        >
                            Ver en la tienda
                        </a>
                    )}
                    <Link href="/panel/catalogo/productos" className="font-medium text-zinc-600 hover:text-zinc-900">
                        Volver a productos
                    </Link>
                </div>
            }
        >
            {product.error && !detail ? (
                <div className={section_class}>
                    <ErrorState message={product.error} on_retry={product.reload} />
                </div>
            ) : !detail ? (
                <EditSkeleton />
            ) : (
                <div className="grid gap-6 xl:grid-cols-[minmax(0,1fr)_22rem]">
                    <div className="flex min-w-0 flex-col gap-6">
                        <GeneralForm
                            key={`${detail.id}-${detail.base_price}-${detail.name}`}
                            product={detail}
                            categories={categories.data ?? []}
                            can_manage={can_manage}
                            url={product_url}
                            on_saved={product.replace}
                        />
                        <VariantsSection
                            product={detail}
                            can_manage={can_manage}
                            selected_id={stock_variant_id}
                            on_select={set_stock_variant_id}
                            on_changed={product.reload}
                            on_variant_saved={replace_variant}
                        />
                        {stock_variant && (
                            <StockSection
                                key={stock_variant.id}
                                variant={stock_variant}
                                can_manage={can_manage}
                                on_recorded={replace_variant}
                                on_close={() => set_stock_variant_id(null)}
                            />
                        )}
                    </div>
                    <ImagesSection product={detail} can_manage={can_manage} on_changed={product.reload} />
                </div>
            )}
        </PanelLayout>
    );
}

function EditSkeleton() {
    return (
        <div aria-busy="true" aria-label="Cargando" className="grid gap-6 xl:grid-cols-[minmax(0,1fr)_22rem]">
            <div className="flex flex-col gap-6">
                <div className={`${section_class} grid gap-4 p-5 sm:grid-cols-2`}>
                    {Array.from({ length: 6 }, (_, index) => (
                        <div key={index} className="flex flex-col gap-2">
                            <Skeleton className="h-3 w-24" />
                            <Skeleton className="h-9 w-full" />
                        </div>
                    ))}
                </div>
                <div className={`${section_class} flex flex-col gap-3 p-5`}>
                    <Skeleton className="h-4 w-32" />
                    <Skeleton className="h-10 w-full" />
                    <Skeleton className="h-10 w-full" />
                </div>
            </div>
            <div className={`${section_class} grid grid-cols-2 gap-3 p-5`}>
                <Skeleton className="aspect-square w-full" />
                <Skeleton className="aspect-square w-full" />
            </div>
        </div>
    );
}

interface GeneralFormProps {
    product: ProductDetail;
    categories: CategoryOption[];
    can_manage: boolean;
    url: string;
    on_saved: (product: ProductDetail) => void;
}

function GeneralForm({ product, categories, can_manage, url, on_saved }: GeneralFormProps) {
    const { errors, form_error, is_saving, submit } = useSubmit();
    const [saved, set_saved] = useState(false);

    const save = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const data = new FormData(event.currentTarget);
        set_saved(false);

        void submit(async () => {
            const updated = await request_json<ProductDetail>('PATCH', url, {
                body: {
                    name: data.get('name'),
                    category_id: data.get('category_id') ? Number(data.get('category_id')) : null,
                    base_price: data.get('base_price'),
                    sku: data.get('sku') || null,
                    description: data.get('description') || null,
                    is_active: data.get('is_active') === 'on',
                    is_featured: data.get('is_featured') === 'on',
                },
            });
            on_saved(updated);
            set_saved(true);
        });
    };

    return (
        <form onSubmit={save} className={section_class}>
            <fieldset disabled={!can_manage} className="grid gap-4 p-5 sm:grid-cols-2">
                <legend className="sr-only">Datos generales</legend>
                <TextField
                    name="name"
                    label="Nombre"
                    default_value={product.name}
                    error={first_error(errors, 'name')}
                />
                <Field label="Categoría" error={first_error(errors, 'category_id')}>
                    <select name="category_id" defaultValue={product.category_id ?? ''} className={input_class}>
                        <option value="">Sin categoría</option>
                        {categories.map((category) => (
                            <option key={category.id} value={category.id}>
                                {category.name}
                                {category.is_active ? '' : ' (inactiva)'}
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
                    default_value={product.base_price}
                    hint="Lo usan las variantes que no tienen precio propio."
                    error={first_error(errors, 'base_price')}
                />
                <TextField name="sku" label="SKU" default_value={product.sku} error={first_error(errors, 'sku')} />
                <Field label="Descripción" error={first_error(errors, 'description')} className="sm:col-span-2">
                    <textarea
                        name="description"
                        rows={4}
                        defaultValue={product.description ?? ''}
                        className={input_class}
                    />
                </Field>
                <div className="flex flex-wrap gap-5 text-sm text-zinc-700 sm:col-span-2">
                    <label className="flex items-center gap-2">
                        <input type="checkbox" name="is_active" defaultChecked={product.is_active} />
                        Activo (visible en la tienda)
                    </label>
                    <label className="flex items-center gap-2">
                        <input type="checkbox" name="is_featured" defaultChecked={product.is_featured} />
                        Destacado
                    </label>
                </div>
            </fieldset>
            {can_manage && (
                <div className="flex items-center justify-end gap-3 border-t border-zinc-100 px-5 py-3">
                    {form_error && <p className="mr-auto text-sm text-red-600">{form_error}</p>}
                    {saved && !is_saving && <p className="mr-auto text-sm text-emerald-700">Cambios guardados.</p>}
                    <Button type="submit" disabled={is_saving}>
                        {is_saving ? 'Guardando…' : 'Guardar cambios'}
                    </Button>
                </div>
            )}
        </form>
    );
}

interface VariantsSectionProps {
    product: ProductDetail;
    can_manage: boolean;
    selected_id: number | null;
    on_select: (id: number | null) => void;
    on_changed: () => void;
    on_variant_saved: (variant: Variant) => void;
}

function VariantsSection({
    product,
    can_manage,
    selected_id,
    on_select,
    on_changed,
    on_variant_saved,
}: VariantsSectionProps) {
    const [is_creating, set_is_creating] = useState(false);
    const [editing_id, set_editing_id] = useState<number | null>(null);

    return (
        <section className={section_class}>
            <header className="flex items-center justify-between gap-3 border-b border-zinc-100 px-5 py-3">
                <div>
                    <h2 className="text-sm font-semibold text-zinc-900">Variantes</h2>
                    <p className="text-xs text-zinc-500">
                        Cada variante tiene su propio stock y, si quieres, su propio precio.
                    </p>
                </div>
                {can_manage && !is_creating && (
                    <Button variant="secondary" size="sm" onClick={() => set_is_creating(true)}>
                        Agregar variante
                    </Button>
                )}
            </header>

            {is_creating && (
                <div className="border-b border-zinc-100 p-5">
                    <VariantForm
                        product_id={product.id}
                        on_cancel={() => set_is_creating(false)}
                        on_saved={() => {
                            set_is_creating(false);
                            on_changed();
                        }}
                    />
                </div>
            )}

            <div className="overflow-x-auto">
                <table className="w-full text-left text-sm">
                    <thead className="bg-zinc-50 text-xs text-zinc-500 uppercase">
                        <tr>
                            <th className="px-4 py-2.5 font-medium">Variante</th>
                            <th className="px-4 py-2.5 font-medium">Precio final</th>
                            <th className="px-4 py-2.5 font-medium">Stock</th>
                            <th className="px-4 py-2.5 font-medium">Estado</th>
                            <th className="px-4 py-2.5" />
                        </tr>
                    </thead>
                    <tbody>
                        {product.variants.map((variant) =>
                            editing_id === variant.id ? (
                                <tr key={variant.id} className="border-t border-zinc-100">
                                    <td colSpan={5} className="p-4">
                                        <VariantForm
                                            product_id={product.id}
                                            variant={variant}
                                            on_cancel={() => set_editing_id(null)}
                                            on_saved={(saved) => {
                                                set_editing_id(null);
                                                on_variant_saved(saved);
                                            }}
                                        />
                                    </td>
                                </tr>
                            ) : (
                                <VariantRow
                                    key={variant.id}
                                    variant={variant}
                                    can_manage={can_manage}
                                    is_selected={selected_id === variant.id}
                                    on_edit={() => set_editing_id(variant.id)}
                                    on_stock={() => on_select(selected_id === variant.id ? null : variant.id)}
                                    on_saved={on_variant_saved}
                                />
                            ),
                        )}
                    </tbody>
                </table>
            </div>
        </section>
    );
}

interface VariantRowProps {
    variant: Variant;
    can_manage: boolean;
    is_selected: boolean;
    on_edit: () => void;
    on_stock: () => void;
    on_saved: (variant: Variant) => void;
}

function VariantRow({ variant, can_manage, is_selected, on_edit, on_stock, on_saved }: VariantRowProps) {
    const { form_error, is_saving, submit } = useSubmit();

    const toggle = () =>
        submit(async () => {
            on_saved(
                await request_json<Variant>('PATCH', `/panel/api/variants/${variant.id}`, {
                    body: { is_active: !variant.is_active },
                }),
            );
        });

    return (
        <tr className={`border-t border-zinc-100 align-top ${is_selected ? 'bg-zinc-50' : ''}`}>
            <td className="px-4 py-3">
                <p className="font-medium text-zinc-900">{variant.name}</p>
                <p className="text-xs text-zinc-500">
                    {[variant.sku, ...variant.attributes.map((attribute) => `${attribute.name}: ${attribute.value}`)]
                        .filter(Boolean)
                        .join(' · ') || 'Sin atributos'}
                </p>
                {form_error && <p className="mt-1 text-xs text-red-600">{form_error}</p>}
            </td>
            <td className="px-4 py-3 tabular-nums">
                {format_money(variant.final_price)}
                {variant.price === null && <span className="block text-xs text-zinc-500">Precio base</span>}
            </td>
            <td className="px-4 py-3 tabular-nums">
                <span className={variant.stock_quantity > 0 ? 'text-zinc-900' : 'text-red-600'}>
                    {variant.stock_quantity}
                </span>
            </td>
            <td className="px-4 py-3">
                <StatusBadge is_active={variant.is_active} active_label="Activa" inactive_label="Inactiva" />
            </td>
            <td className="px-4 py-3">
                <div className="flex justify-end gap-2">
                    <Button variant={is_selected ? 'primary' : 'secondary'} size="sm" onClick={on_stock}>
                        Stock
                    </Button>
                    {can_manage && (
                        <>
                            <Button variant="secondary" size="sm" onClick={on_edit}>
                                Editar
                            </Button>
                            <Button variant="secondary" size="sm" disabled={is_saving} onClick={() => void toggle()}>
                                {variant.is_active ? 'Desactivar' : 'Activar'}
                            </Button>
                        </>
                    )}
                </div>
            </td>
        </tr>
    );
}

interface VariantFormProps {
    product_id: number;
    variant?: Variant;
    on_cancel: () => void;
    on_saved: (variant: Variant) => void;
}

function VariantForm({ product_id, variant, on_cancel, on_saved }: VariantFormProps) {
    const { errors, form_error, is_saving, submit } = useSubmit();
    const [attributes, set_attributes] = useState<VariantAttribute[]>(variant?.attributes ?? []);

    const attributes_error =
        first_error(errors, 'attributes') ??
        Object.entries(errors).find(([field]) => field.startsWith('attributes.'))?.[1][0];

    const update_attribute = (index: number, field: keyof VariantAttribute, value: string) =>
        set_attributes((current) =>
            current.map((attribute, position) => (position === index ? { ...attribute, [field]: value } : attribute)),
        );

    const save = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const data = new FormData(event.currentTarget);
        const price = data.get('price');
        const body: Record<string, unknown> = {
            name: data.get('name'),
            sku: data.get('sku') || null,
            price: typeof price === 'string' && price !== '' ? price : null,
            attributes,
        };

        if (!variant) {
            const initial_stock = data.get('initial_stock');
            body.initial_stock = initial_stock ? Number(initial_stock) : null;
        }

        void submit(async () => {
            const saved = await request_json<Variant>(
                variant ? 'PATCH' : 'POST',
                variant ? `/panel/api/variants/${variant.id}` : `/panel/api/products/${product_id}/variants`,
                { body },
            );
            on_saved(saved);
        });
    };

    return (
        <form onSubmit={save} className="grid gap-4 sm:grid-cols-2">
            <TextField
                name="name"
                label="Nombre"
                placeholder="Talla M / Negro"
                default_value={variant?.name}
                error={first_error(errors, 'name')}
            />
            <TextField
                name="sku"
                label="SKU (opcional)"
                default_value={variant?.sku}
                error={first_error(errors, 'sku')}
            />
            <TextField
                name="price"
                label="Precio propio (S/)"
                type="number"
                step="0.01"
                min="0"
                default_value={variant?.price}
                hint="Déjalo vacío para usar el precio base."
                error={first_error(errors, 'price')}
            />
            {!variant && (
                <TextField
                    name="initial_stock"
                    label="Stock inicial"
                    type="number"
                    min="0"
                    step="1"
                    error={first_error(errors, 'initial_stock')}
                />
            )}

            <div className="flex flex-col gap-2 sm:col-span-2">
                <span className="text-sm font-medium text-zinc-700">Atributos</span>
                {attributes.map((attribute, index) => (
                    <div key={index} className="flex gap-2">
                        <input
                            aria-label="Atributo"
                            value={attribute.name}
                            placeholder="talla"
                            onChange={(event) => update_attribute(index, 'name', event.target.value)}
                            className={`${input_class} w-36`}
                        />
                        <input
                            aria-label="Valor"
                            value={attribute.value}
                            placeholder="M"
                            onChange={(event) => update_attribute(index, 'value', event.target.value)}
                            className={`${input_class} flex-1`}
                        />
                        <Button
                            variant="ghost"
                            size="sm"
                            onClick={() =>
                                set_attributes((current) => current.filter((_, position) => position !== index))
                            }
                        >
                            Quitar
                        </Button>
                    </div>
                ))}
                {attributes_error && <span className="text-sm text-red-600">{attributes_error}</span>}
                {attributes.length < 10 && (
                    <Button
                        variant="secondary"
                        size="sm"
                        className="self-start"
                        onClick={() => set_attributes((current) => [...current, { name: '', value: '' }])}
                    >
                        Agregar atributo
                    </Button>
                )}
            </div>

            <div className="flex items-center justify-end gap-2 sm:col-span-2">
                {form_error && <p className="mr-auto text-sm text-red-600">{form_error}</p>}
                <Button variant="ghost" onClick={on_cancel}>
                    Cancelar
                </Button>
                <Button type="submit" disabled={is_saving}>
                    {is_saving ? 'Guardando…' : variant ? 'Guardar variante' : 'Crear variante'}
                </Button>
            </div>
        </form>
    );
}

interface StockSectionProps {
    variant: Variant;
    can_manage: boolean;
    on_recorded: (variant: Variant) => void;
    on_close: () => void;
}

const MANUAL_MOVEMENTS: MovementType[] = ['in', 'out', 'adjustment'];

function StockSection({ variant, can_manage, on_recorded, on_close }: StockSectionProps) {
    const [page_number, set_page_number] = useState(1);
    const [movement_type, set_movement_type] = useState<MovementType>('in');
    const { errors, form_error, is_saving, submit } = useSubmit();
    const url = `/panel/api/variants/${variant.id}/movements`;
    const movements = usePaginatedResource<Movement>(url, { page: page_number, per_page: 10 });

    const record = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const form = event.currentTarget;
        const data = new FormData(form);

        void submit(async () => {
            const result = await request_json<{ variant: Variant }>('POST', url, {
                body: {
                    movement_type,
                    quantity: Number(data.get('quantity')),
                    notes: data.get('notes') || null,
                },
            });
            form.reset();
            on_recorded(result.variant);
            set_page_number(1);
            movements.reload();
        });
    };

    return (
        <section className={section_class}>
            <header className="flex items-center justify-between gap-3 border-b border-zinc-100 px-5 py-3">
                <div>
                    <h2 className="text-sm font-semibold text-zinc-900">Stock de «{variant.name}»</h2>
                    <p className="text-xs text-zinc-500">
                        Disponible ahora: <span className="font-medium text-zinc-900">{variant.stock_quantity}</span>
                    </p>
                </div>
                <Button variant="ghost" size="sm" onClick={on_close}>
                    Cerrar
                </Button>
            </header>

            {can_manage && (
                <form
                    onSubmit={record}
                    className="grid gap-4 border-b border-zinc-100 p-5 sm:grid-cols-[10rem_8rem_1fr_auto]"
                >
                    <Field label="Movimiento" error={first_error(errors, 'movement_type')}>
                        <select
                            value={movement_type}
                            onChange={(event: ChangeEvent<HTMLSelectElement>) =>
                                set_movement_type(event.target.value as MovementType)
                            }
                            className={input_class}
                        >
                            {MANUAL_MOVEMENTS.map((type) => (
                                <option key={type} value={type}>
                                    {movement_labels[type]}
                                </option>
                            ))}
                        </select>
                    </Field>
                    <TextField
                        name="quantity"
                        label={movement_type === 'adjustment' ? 'Stock contado' : 'Cantidad'}
                        type="number"
                        min="0"
                        step="1"
                        error={first_error(errors, 'quantity')}
                    />
                    <TextField name="notes" label="Nota (opcional)" error={first_error(errors, 'notes')} />
                    <div className="flex items-end">
                        <Button type="submit" disabled={is_saving}>
                            {is_saving ? 'Registrando…' : 'Registrar'}
                        </Button>
                    </div>
                    {form_error && <p className="text-sm text-red-600 sm:col-span-4">{form_error}</p>}
                </form>
            )}

            {movements.error ? (
                <ErrorState message={movements.error} on_retry={movements.reload} />
            ) : movements.is_loading && !movements.page ? (
                <div aria-busy="true" aria-label="Cargando" className="flex flex-col gap-3 p-5">
                    <Skeleton className="h-4 w-full" />
                    <Skeleton className="h-4 w-full" />
                    <Skeleton className="h-4 w-2/3" />
                </div>
            ) : movements.page?.data.length === 0 ? (
                <EmptyState title="Sin movimientos" description="Las entradas, salidas y ajustes aparecerán aquí." />
            ) : (
                <ul className={`divide-y divide-zinc-100 text-sm ${movements.is_loading ? 'opacity-60' : ''}`}>
                    {movements.page?.data.map((movement) => (
                        <li key={movement.id} className="flex items-start justify-between gap-4 px-5 py-3">
                            <div>
                                <p className="font-medium text-zinc-900">{movement_labels[movement.movement_type]}</p>
                                <p className="text-xs text-zinc-500">
                                    {format_date_time(movement.created_at)}
                                    {movement.author_name && ` · ${movement.author_name}`}
                                </p>
                                {movement.notes && <p className="mt-0.5 text-zinc-600">{movement.notes}</p>}
                            </div>
                            <div className="text-right tabular-nums">
                                <p className={movement.quantity > 0 ? 'text-emerald-700' : 'text-red-600'}>
                                    {movement.quantity > 0 ? `+${movement.quantity}` : movement.quantity}
                                </p>
                                <p className="text-xs text-zinc-500">Queda {movement.stock_after}</p>
                            </div>
                        </li>
                    ))}
                </ul>
            )}

            {movements.page && movements.page.last_page > 1 && (
                <Pagination page={movements.page} is_loading={movements.is_loading} on_change={set_page_number} />
            )}
        </section>
    );
}

interface ImagesSectionProps {
    product: ProductDetail;
    can_manage: boolean;
    on_changed: () => void;
}

function ImagesSection({ product, can_manage, on_changed }: ImagesSectionProps) {
    const [is_uploading, set_is_uploading] = useState(false);
    const [error, set_error] = useState<string | null>(null);

    const upload = async (event: ChangeEvent<HTMLInputElement>) => {
        const files = Array.from(event.target.files ?? []);
        event.target.value = '';
        if (files.length === 0) return;

        set_is_uploading(true);
        set_error(null);

        try {
            for (const file of files) {
                const body = new FormData();
                body.append('image', file);
                await request_json('POST', `/panel/api/products/${product.id}/images`, { body });
            }
        } catch (caught) {
            set_error(
                caught instanceof HttpError
                    ? (first_error(caught.errors, 'image') ?? caught.message)
                    : 'No se pudo subir la imagen.',
            );
        } finally {
            set_is_uploading(false);
            on_changed();
        }
    };

    return (
        <section className={`${section_class} self-start`}>
            <header className="flex items-center justify-between gap-3 border-b border-zinc-100 px-5 py-3">
                <h2 className="text-sm font-semibold text-zinc-900">Imágenes</h2>
                {can_manage && (
                    <label className="cursor-pointer rounded-md border border-zinc-300 bg-white px-2 py-1 text-xs font-medium text-zinc-700 hover:bg-zinc-50">
                        {is_uploading ? 'Subiendo…' : 'Subir'}
                        <input
                            type="file"
                            accept="image/jpeg,image/png,image/webp,image/gif"
                            multiple
                            disabled={is_uploading}
                            onChange={(event) => void upload(event)}
                            className="sr-only"
                        />
                    </label>
                )}
            </header>
            {error && <p className="px-5 pt-3 text-sm text-red-600">{error}</p>}
            {product.images.length === 0 && !is_uploading ? (
                <EmptyState title="Sin imágenes" description="JPG, PNG, GIF o WebP de hasta 4 MB." />
            ) : (
                <ul className="grid grid-cols-2 gap-3 p-5">
                    {product.images.map((image) => (
                        <ImageTile key={image.id} image={image} can_manage={can_manage} on_changed={on_changed} />
                    ))}
                    {is_uploading && (
                        <li>
                            <Skeleton className="aspect-square w-full" />
                        </li>
                    )}
                </ul>
            )}
        </section>
    );
}

interface ImageTileProps {
    image: ProductImage;
    can_manage: boolean;
    on_changed: () => void;
}

function ImageTile({ image, can_manage, on_changed }: ImageTileProps) {
    const { form_error, is_saving, submit } = useSubmit();

    const run = (method: 'PATCH' | 'DELETE') =>
        submit(async () => {
            await request_json(method, `/panel/api/images/${image.id}`, {
                body: method === 'PATCH' ? { is_primary: true } : undefined,
            });
            on_changed();
        });

    return (
        <li className="flex flex-col gap-1.5">
            <div className="relative">
                <img
                    src={image.url}
                    alt=""
                    loading="lazy"
                    className={`aspect-square w-full rounded-lg object-cover ${is_saving ? 'opacity-50' : ''}`}
                />
                {image.is_primary && (
                    <span className="absolute top-1.5 left-1.5 rounded bg-zinc-900/80 px-1.5 py-0.5 text-[11px] font-medium text-white">
                        Principal
                    </span>
                )}
            </div>
            {can_manage && (
                <div className="flex justify-between gap-1">
                    {!image.is_primary ? (
                        <Button variant="ghost" size="sm" disabled={is_saving} onClick={() => void run('PATCH')}>
                            Hacer principal
                        </Button>
                    ) : (
                        <span />
                    )}
                    <Button variant="ghost" size="sm" disabled={is_saving} onClick={() => void run('DELETE')}>
                        Quitar
                    </Button>
                </div>
            )}
            {form_error && <p className="text-xs text-red-600">{form_error}</p>}
        </li>
    );
}
