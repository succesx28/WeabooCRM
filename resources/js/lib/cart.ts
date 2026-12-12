import type { CartView } from '@/types/store';

const CART_EVENT = 'store:cart-updated';

/** Tells the store header (and anything else listening) that the cart changed. */
export function announce_cart(cart: CartView): void {
    window.dispatchEvent(new CustomEvent<CartView>(CART_EVENT, { detail: cart }));
}

export function on_cart_change(listener: (cart: CartView) => void): () => void {
    const handler = (event: Event) => listener((event as CustomEvent<CartView>).detail);
    window.addEventListener(CART_EVENT, handler);

    return () => window.removeEventListener(CART_EVENT, handler);
}

export function cart_api(store_slug: string): string {
    return `/tienda/${store_slug}/api/carrito`;
}
