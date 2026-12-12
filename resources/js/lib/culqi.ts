// Culqi Checkout Custom (https://docs.culqi.com). The card form lives in Culqi's own frame, so card
// data never reaches this site: Culqi hands back a single-use token that the server charges.

const SCRIPT_URL = 'https://js.culqi.com/checkout-js';

interface CulqiInstance {
    culqi: () => void;
    open: () => void;
    close: () => void;
    token?: { id: string } | null;
    order?: unknown;
    error?: { user_message?: string; merchant_message?: string } | null;
}

type CulqiCheckoutConstructor = new (public_key: string, config: Record<string, unknown>) => CulqiInstance;

declare global {
    interface Window {
        CulqiCheckout?: CulqiCheckoutConstructor;
    }
}

let loading: Promise<CulqiCheckoutConstructor> | null = null;

function load_checkout(): Promise<CulqiCheckoutConstructor> {
    if (window.CulqiCheckout) return Promise.resolve(window.CulqiCheckout);

    loading ??= new Promise((resolve, reject) => {
        const script = document.createElement('script');
        script.src = SCRIPT_URL;
        script.async = true;
        script.onload = () =>
            window.CulqiCheckout ? resolve(window.CulqiCheckout) : reject(new Error('Culqi no cargó.'));
        script.onerror = () => {
            loading = null;
            script.remove();
            reject(new Error('No se pudo cargar la pasarela de pago.'));
        };
        document.head.appendChild(script);
    });

    return loading;
}

interface PaymentRequest {
    public_key: string;
    title: string;
    amount_in_cents: number;
    email: string;
}

interface PaymentHandlers {
    on_token: (token_id: string, close: () => void) => void;
    on_error: (message: string) => void;
}

/** Opens Culqi's payment window once its script is loaded. If the buyer just closes it, nothing is called. */
export async function open_payment_window(request: PaymentRequest, handlers: PaymentHandlers): Promise<void> {
    const CulqiCheckout = await load_checkout();

    const checkout = new CulqiCheckout(request.public_key, {
        settings: { title: request.title, currency: 'PEN', amount: request.amount_in_cents },
        client: { email: request.email },
        options: {
            lang: 'auto',
            installments: false,
            modal: true,
            paymentMethods: {
                tarjeta: true,
                yape: true,
                billetera: false,
                bancaMovil: false,
                agente: false,
                cuotealo: false,
            },
            paymentMethodsSort: ['tarjeta', 'yape'],
        },
    });

    checkout.culqi = () => {
        if (checkout.token?.id) {
            handlers.on_token(checkout.token.id, () => checkout.close());
        } else {
            checkout.close();
            handlers.on_error(checkout.error?.user_message ?? 'No se pudo procesar el pago.');
        }
    };
    checkout.open();
}

/** "259.80" → 25980, without floating point rounding. */
export function to_cents(amount: string): number {
    const [soles, centimos = ''] = amount.split('.');
    return Number(soles) * 100 + Number(centimos.padEnd(2, '0').slice(0, 2));
}
