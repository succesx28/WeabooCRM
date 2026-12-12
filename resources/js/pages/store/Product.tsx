import { Link } from '@inertiajs/react';
import { useState } from 'react';

import { Button } from '@/components/ui/Button';
import { useSubmit } from '@/hooks/useSubmit';
import StoreLayout, { type StoreSummary } from '@/layouts/StoreLayout';
import { announce_cart, cart_api } from '@/lib/cart';
import { format_money } from '@/lib/format';
import { first_error, request_json } from '@/lib/http';
import type { VariantAttribute } from '@/types/catalog';
import type { CartView } from '@/types/store';

interface StoreVariant {
    id: number;
    name: string;
    price: string;
    stock_quantity: number;
    attributes: VariantAttribute[];
}

interface StoreImage {
    url: string;
    variant_id: number | null;
}

interface StoreProductDetail {
    name: string;
    slug: string;
    description: string | null;
    category: { name: string; slug: string } | null;
    variants: StoreVariant[];
    images: StoreImage[];
}

interface Props {
    store: StoreSummary;
    product: StoreProductDetail;
}

export default function Product({ store, product }: Props) {
    const first_available = product.variants.find((variant) => variant.stock_quantity > 0) ?? product.variants[0];
    const [variant_id, set_variant_id] = useState<number | undefined>(first_available?.id);
    const variant = product.variants.find((item) => item.id === variant_id);
    const variant_image = product.images.find((image) => image.variant_id === variant_id);
    const [image_url, set_image_url] = useState<string | undefined>(product.images[0]?.url);
    const shown_image = variant_image?.url ?? image_url;

    return (
        <StoreLayout store={store} title={product.name}>
            <nav aria-label="Ruta" className="mb-6 text-sm text-zinc-500">
                <Link href={`/tienda/${store.slug}`} className="hover:text-zinc-900">
                    Catálogo
                </Link>
                {product.category && <span> / {product.category.name}</span>}
            </nav>

            <div className="grid gap-10 md:grid-cols-2">
                <div className="flex flex-col gap-3">
                    <div className="aspect-square overflow-hidden rounded-2xl bg-zinc-100">
                        {shown_image ? (
                            <img src={shown_image} alt={product.name} className="size-full object-cover" />
                        ) : (
                            <span className="flex size-full items-center justify-center text-sm text-zinc-400">
                                Sin imagen
                            </span>
                        )}
                    </div>
                    {product.images.length > 1 && (
                        <div className="flex gap-2">
                            {product.images.map((image) => (
                                <button
                                    key={image.url}
                                    type="button"
                                    onClick={() => set_image_url(image.url)}
                                    className={`size-16 overflow-hidden rounded-lg border-2 ${
                                        image.url === shown_image ? 'border-zinc-900' : 'border-transparent'
                                    }`}
                                >
                                    <img src={image.url} alt="" className="size-full object-cover" />
                                </button>
                            ))}
                        </div>
                    )}
                </div>

                <div className="flex flex-col gap-6">
                    <div>
                        <h1 className="text-2xl font-semibold tracking-tight">{product.name}</h1>
                        {variant && <p className="mt-2 text-xl text-zinc-900">{format_money(variant.price)}</p>}
                    </div>

                    {product.variants.length > 1 && (
                        <fieldset className="flex flex-col gap-2">
                            <legend className="mb-2 text-sm font-medium text-zinc-700">Elige una opción</legend>
                            <div className="flex flex-wrap gap-2">
                                {product.variants.map((item) => (
                                    <button
                                        key={item.id}
                                        type="button"
                                        onClick={() => set_variant_id(item.id)}
                                        aria-pressed={item.id === variant_id}
                                        className={`rounded-lg border px-3 py-2 text-sm ${
                                            item.id === variant_id
                                                ? 'border-zinc-900 bg-zinc-900 text-white'
                                                : 'border-zinc-300 text-zinc-800 hover:border-zinc-500'
                                        } ${item.stock_quantity === 0 ? 'line-through opacity-60' : ''}`}
                                    >
                                        {item.name}
                                    </button>
                                ))}
                            </div>
                        </fieldset>
                    )}

                    {variant && (
                        <div className="flex flex-col gap-1 text-sm">
                            {variant.stock_quantity > 0 ? (
                                <p className="font-medium text-emerald-700">
                                    Disponible
                                    {variant.stock_quantity <= 5 && ` · quedan ${variant.stock_quantity}`}
                                </p>
                            ) : (
                                <p className="font-medium text-red-600">Agotado</p>
                            )}
                            {variant.attributes.length > 0 && (
                                <p className="text-zinc-500">
                                    {variant.attributes
                                        .map((attribute) => `${attribute.name}: ${attribute.value}`)
                                        .join(' · ')}
                                </p>
                            )}
                        </div>
                    )}

                    {variant && variant.stock_quantity > 0 && (
                        <AddToCart key={variant.id} store_slug={store.slug} variant={variant} />
                    )}

                    {product.description && (
                        <p className="text-sm leading-relaxed whitespace-pre-line text-zinc-700">
                            {product.description}
                        </p>
                    )}
                </div>
            </div>
        </StoreLayout>
    );
}

function AddToCart({ store_slug, variant }: { store_slug: string; variant: StoreVariant }) {
    const [quantity, set_quantity] = useState(1);
    const [added, set_added] = useState(false);
    const { errors, form_error, is_saving, submit } = useSubmit();
    const max = Math.min(variant.stock_quantity, 99);

    const add = async () => {
        set_added(false);
        const saved = await submit(async () => {
            const cart = await request_json<CartView>('POST', `${cart_api(store_slug)}/items`, {
                body: { variant_id: variant.id, quantity },
            });
            announce_cart(cart);
        }, 'No se pudo añadir al carrito.');
        set_added(saved);
    };

    const error = first_error(errors, 'quantity') ?? first_error(errors, 'variant_id') ?? form_error;

    return (
        <div className="flex flex-col gap-3">
            <div className="flex items-center gap-3">
                <label className="flex items-center gap-2 text-sm text-zinc-700">
                    Cantidad
                    <select
                        value={quantity}
                        onChange={(event) => set_quantity(Number(event.target.value))}
                        className="rounded-md border border-zinc-300 bg-white px-2 py-2 text-sm"
                    >
                        {Array.from({ length: max }, (_, index) => index + 1).map((value) => (
                            <option key={value} value={value}>
                                {value}
                            </option>
                        ))}
                    </select>
                </label>
                <Button onClick={add} disabled={is_saving} className="flex-1 py-2.5">
                    {is_saving ? 'Añadiendo…' : 'Añadir al carrito'}
                </Button>
            </div>
            {error && (
                <p role="alert" className="text-sm text-red-600">
                    {error}
                </p>
            )}
            {added && (
                <p role="status" className="text-sm text-emerald-700">
                    Añadido al carrito ·{' '}
                    <Link href={`/tienda/${store_slug}/carrito`} className="font-medium underline">
                        Ver carrito
                    </Link>
                </p>
            )}
        </div>
    );
}
