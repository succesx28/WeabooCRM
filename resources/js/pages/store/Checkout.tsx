import { Link } from '@inertiajs/react';
import { type ReactNode, useEffect, useState } from 'react';

import { Button } from '@/components/ui/Button';
import { EmptyState } from '@/components/ui/EmptyState';
import { ErrorState } from '@/components/ui/ErrorState';
import { Field, input_class } from '@/components/ui/Field';
import { Skeleton } from '@/components/ui/Skeleton';
import { useJsonResource } from '@/hooks/useJsonResource';
import { useSubmit } from '@/hooks/useSubmit';
import StoreLayout, { type StoreSummary } from '@/layouts/StoreLayout';
import { announce_cart, cart_api } from '@/lib/cart';
import { format_date_time, format_day, format_money } from '@/lib/format';
import { type FieldErrors, first_error, request_json } from '@/lib/http';
import { open_payment_window, to_cents } from '@/lib/culqi';
import type { CartView, DeliverySlot, PaymentSettings, PlacedOrder, SlotOption } from '@/types/store';

interface Props {
    store: StoreSummary;
    delivery_dates: string[];
    delivery_slots: SlotOption[];
    shipping: ShippingRules;
    payments: PaymentSettings;
}

interface ShippingRules {
    cost: string;
    free_from: string | null;
}

/** The store's shipping for this subtotal, worked out in céntimos as the server does. */
function shipping_for(subtotal: string, rules: ShippingRules): string {
    const is_free = rules.free_from !== null && to_cents(subtotal) >= to_cents(rules.free_from);
    return is_free ? '0.00' : (to_cents(rules.cost) / 100).toFixed(2);
}

function total_with(subtotal: string, shipping: string): string {
    return ((to_cents(subtotal) + to_cents(shipping)) / 100).toFixed(2);
}

type ReceiptType = 'boleta' | 'factura';
type DocumentType = 'dni' | 'ce' | 'passport';

interface CheckoutForm {
    receipt_type: ReceiptType;
    first_name: string;
    last_name: string;
    document_type: DocumentType;
    document_number: string;
    ruc: string;
    business_name: string;
    email: string;
    phone: string;
    other_recipient: boolean;
    recipient_name: string;
    recipient_phone: string;
    date: string;
    slot: DeliverySlot | '';
    address: string;
    reference: string;
    district: string;
    province: string;
    department: string;
    latitude: string;
    longitude: string;
    maps_url: string;
    notes: string;
}

const document_labels: Record<DocumentType, string> = {
    dni: 'DNI',
    ce: 'Carné de extranjería',
    passport: 'Pasaporte',
};

export default function Checkout({ store, delivery_dates, delivery_slots, shipping, payments }: Props) {
    const { data: cart, is_loading, error, reload } = useJsonResource<CartView>(cart_api(store.slug));
    const [form, set_form] = useState<CheckoutForm>(() => blank_form(delivery_dates[0] ?? ''));
    const [step, set_step] = useState<'form' | 'review'>('form');
    const [placed, set_placed] = useState<PlacedOrder | null>(null);
    const { errors, form_error, is_saving, submit } = useSubmit();

    const change = <K extends keyof CheckoutForm>(field: K, value: CheckoutForm[K]) =>
        set_form((current) => ({ ...current, [field]: value }));

    const confirm = async () => {
        if (!cart) return;

        const saved = await submit(async () => {
            const order = await request_json<PlacedOrder>('POST', `/tienda/${store.slug}/api/pedidos`, {
                body: to_payload(form, total_with(cart.subtotal, shipping_for(cart.subtotal, shipping))),
            });
            set_placed(order);
            announce_cart({ items: [], item_count: 0, subtotal: '0.00', has_issues: false });
        }, 'No se pudo registrar el pedido.');

        if (!saved) {
            set_step('form');
            reload();
            window.scrollTo({ top: 0, behavior: 'smooth' });
        }
    };

    if (placed) {
        return (
            <StoreLayout store={store} title="Pedido registrado">
                <OrderPlaced order={placed} store={store} email={form.email} public_key={payments.public_key} />
            </StoreLayout>
        );
    }

    return (
        <StoreLayout store={store} title="Finalizar compra">
            <h1 className="mb-6 text-2xl font-semibold tracking-tight">Finalizar compra</h1>

            {error ? (
                <ErrorState message={error} on_retry={reload} />
            ) : is_loading && !cart ? (
                <CheckoutSkeleton />
            ) : !cart || cart.items.length === 0 ? (
                <EmptyState
                    title="Tu carrito está vacío"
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
                <div className="grid gap-8 lg:grid-cols-[1fr_340px]">
                    <div className="flex flex-col gap-6">
                        <FormAlerts errors={errors} form_error={form_error} store_slug={store.slug} />
                        {step === 'form' ? (
                            <CheckoutFields
                                form={form}
                                errors={errors}
                                change={change}
                                delivery_dates={delivery_dates}
                                delivery_slots={delivery_slots}
                                store_slug={store.slug}
                                on_review={() => {
                                    set_step('review');
                                    window.scrollTo({ top: 0, behavior: 'smooth' });
                                }}
                            />
                        ) : (
                            <Review
                                form={form}
                                slots={delivery_slots}
                                pays_online={payments.public_key !== null}
                                reservation_minutes={payments.reservation_minutes}
                                is_saving={is_saving}
                                on_back={() => set_step('form')}
                                on_confirm={confirm}
                            />
                        )}
                    </div>
                    <OrderSummary cart={cart} shipping={shipping} />
                </div>
            )}
        </StoreLayout>
    );
}

function blank_form(first_date: string): CheckoutForm {
    return {
        receipt_type: 'boleta',
        first_name: '',
        last_name: '',
        document_type: 'dni',
        document_number: '',
        ruc: '',
        business_name: '',
        email: '',
        phone: '',
        other_recipient: false,
        recipient_name: '',
        recipient_phone: '',
        date: first_date,
        slot: '',
        address: '',
        reference: '',
        district: '',
        province: 'Lima',
        department: 'Lima',
        latitude: '',
        longitude: '',
        maps_url: '',
        notes: '',
    };
}

const or_null = (value: string) => (value.trim() === '' ? null : value.trim());

function to_payload(form: CheckoutForm, expected_total: string) {
    const is_factura = form.receipt_type === 'factura';

    return {
        receipt_type: form.receipt_type,
        first_name: form.first_name,
        last_name: form.last_name,
        document_type: is_factura ? null : form.document_type,
        document_number: is_factura ? null : or_null(form.document_number),
        ruc: is_factura ? or_null(form.ruc) : null,
        business_name: is_factura ? or_null(form.business_name) : null,
        email: form.email,
        phone: form.phone,
        delivery: {
            date: form.date,
            slot: form.slot || null,
            recipient_name: form.other_recipient ? or_null(form.recipient_name) : null,
            recipient_phone: form.other_recipient ? or_null(form.recipient_phone) : null,
            address: form.address,
            reference: or_null(form.reference),
            district: form.district,
            province: or_null(form.province),
            department: or_null(form.department),
            latitude: or_null(form.latitude),
            longitude: or_null(form.longitude),
            maps_url: or_null(form.maps_url),
        },
        notes: or_null(form.notes),
        expected_total,
    };
}

function FormAlerts({
    errors,
    form_error,
    store_slug,
}: {
    errors: FieldErrors;
    form_error: string | null;
    store_slug: string;
}) {
    const cart_error = first_error(errors, 'cart') ?? first_error(errors, 'expected_total');
    const has_field_errors = Object.keys(errors).some((key) => key !== 'cart' && key !== 'expected_total');
    const message = cart_error ?? form_error ?? (has_field_errors ? 'Revisa los datos marcados.' : null);

    if (!message) return null;

    return (
        <div role="alert" className="rounded-lg border border-red-200 bg-red-50 p-4 text-sm text-red-800">
            {message}
            {cart_error && (
                <>
                    {' '}
                    <Link href={`/tienda/${store_slug}/carrito`} className="font-medium underline">
                        Revisar carrito
                    </Link>
                </>
            )}
        </div>
    );
}

interface FieldsProps {
    form: CheckoutForm;
    errors: FieldErrors;
    change: <K extends keyof CheckoutForm>(field: K, value: CheckoutForm[K]) => void;
    delivery_dates: string[];
    delivery_slots: SlotOption[];
    store_slug: string;
    on_review: () => void;
}

function CheckoutFields({ form, errors, change, delivery_dates, delivery_slots, store_slug, on_review }: FieldsProps) {
    const full_slots = useFullSlots(store_slug, form.date);
    const [locating, set_locating] = useState(false);
    const [location_error, set_location_error] = useState<string | null>(null);
    const error = (field: string) => first_error(errors, field);

    const text = (field: keyof CheckoutForm, label: string, options: TextOptions = {}) => (
        <Field
            label={label}
            error={error(options.error_key ?? field)}
            hint={options.hint}
            className={options.className}
        >
            <input
                type={options.type ?? 'text'}
                value={form[field] as string}
                onChange={(event) => change(field, event.target.value)}
                autoComplete={options.autocomplete}
                inputMode={options.input_mode}
                placeholder={options.placeholder}
                aria-invalid={error(options.error_key ?? field) ? true : undefined}
                className={input_class}
            />
        </Field>
    );

    const locate = () => {
        if (!('geolocation' in navigator)) {
            set_location_error('Tu navegador no permite compartir la ubicación.');
            return;
        }
        set_locating(true);
        set_location_error(null);
        navigator.geolocation.getCurrentPosition(
            (position) => {
                change('latitude', position.coords.latitude.toFixed(7));
                change('longitude', position.coords.longitude.toFixed(7));
                set_locating(false);
            },
            () => {
                set_location_error('No pudimos obtener tu ubicación. Puedes pegar un enlace de Google Maps.');
                set_locating(false);
            },
            { enableHighAccuracy: true, timeout: 10000 },
        );
    };

    return (
        <form
            className="flex flex-col gap-6"
            onSubmit={(event) => {
                event.preventDefault();
                on_review();
            }}
        >
            <Section title="Comprobante">
                <div className="flex gap-3 sm:col-span-2">
                    {(['boleta', 'factura'] as const).map((type) => (
                        <Choice
                            key={type}
                            name="receipt_type"
                            checked={form.receipt_type === type}
                            on_select={() => change('receipt_type', type)}
                        >
                            {type === 'boleta' ? 'Boleta' : 'Factura'}
                        </Choice>
                    ))}
                </div>
                {form.receipt_type === 'factura' && (
                    <>
                        {text('ruc', 'RUC', { input_mode: 'numeric', placeholder: '20123456789' })}
                        {text('business_name', 'Razón social', { autocomplete: 'organization' })}
                    </>
                )}
            </Section>

            <Section title="Tus datos">
                {text('first_name', 'Nombres', { autocomplete: 'given-name' })}
                {text('last_name', 'Apellidos', { autocomplete: 'family-name' })}
                {form.receipt_type === 'boleta' && (
                    <>
                        <Field label="Tipo de documento" error={error('document_type')}>
                            <select
                                value={form.document_type}
                                onChange={(event) => change('document_type', event.target.value as DocumentType)}
                                className={input_class}
                            >
                                {Object.entries(document_labels).map(([value, label]) => (
                                    <option key={value} value={value}>
                                        {label}
                                    </option>
                                ))}
                            </select>
                        </Field>
                        {text('document_number', 'Número de documento', {
                            input_mode: form.document_type === 'dni' ? 'numeric' : undefined,
                        })}
                    </>
                )}
                {text('email', 'Correo electrónico', { type: 'email', autocomplete: 'email' })}
                {text('phone', 'Teléfono o WhatsApp', {
                    type: 'tel',
                    autocomplete: 'tel',
                    placeholder: '987 654 321',
                })}
            </Section>

            <Section title="Entrega">
                <Field label="Fecha" error={error('delivery.date')}>
                    <select
                        value={form.date}
                        onChange={(event) => change('date', event.target.value)}
                        className={input_class}
                    >
                        {delivery_dates.map((date) => (
                            <option key={date} value={date}>
                                {format_day(date)}
                            </option>
                        ))}
                    </select>
                </Field>
                <fieldset className="flex flex-col gap-1.5 text-sm">
                    <legend className="mb-1.5 font-medium text-zinc-700">Horario</legend>
                    <div className="flex flex-wrap gap-2">
                        {delivery_slots.map((slot) => (
                            <Choice
                                key={slot.value}
                                name="slot"
                                checked={form.slot === slot.value}
                                disabled={full_slots.includes(slot.value)}
                                on_select={() => change('slot', slot.value)}
                            >
                                {slot.start} – {slot.end}
                                {full_slots.includes(slot.value) && ' · completo'}
                            </Choice>
                        ))}
                    </div>
                    {error('delivery.slot') && <span className="text-red-600">{error('delivery.slot')}</span>}
                </fieldset>

                {text('address', 'Dirección', {
                    error_key: 'delivery.address',
                    autocomplete: 'street-address',
                    placeholder: 'Av., calle, número, dpto.',
                    className: 'sm:col-span-2',
                })}
                {text('reference', 'Referencia', {
                    error_key: 'delivery.reference',
                    placeholder: 'Frente al parque, portón negro…',
                    className: 'sm:col-span-2',
                })}
                {text('district', 'Distrito', { error_key: 'delivery.district' })}
                <div className="grid grid-cols-2 gap-3">
                    {text('province', 'Provincia', { error_key: 'delivery.province' })}
                    {text('department', 'Departamento', { error_key: 'delivery.department' })}
                </div>

                <div className="flex flex-col gap-2 rounded-lg bg-zinc-50 p-4 sm:col-span-2">
                    <p className="text-sm font-medium text-zinc-700">Ubicación exacta (opcional)</p>
                    <p className="text-xs text-zinc-500">
                        Ayuda al repartidor a llegar. La dirección escrita sigue siendo la principal.
                    </p>
                    <div className="flex flex-wrap items-center gap-3">
                        <Button variant="secondary" onClick={locate} disabled={locating}>
                            {locating ? 'Obteniendo ubicación…' : 'Usar mi ubicación actual'}
                        </Button>
                        {form.latitude && form.longitude && (
                            <span className="text-xs text-emerald-700">
                                Ubicación guardada ({form.latitude}, {form.longitude}){' '}
                                <button
                                    type="button"
                                    className="underline"
                                    onClick={() => {
                                        change('latitude', '');
                                        change('longitude', '');
                                    }}
                                >
                                    Quitar
                                </button>
                            </span>
                        )}
                    </div>
                    {location_error && <p className="text-xs text-amber-700">{location_error}</p>}
                    {(error('delivery.latitude') ?? error('delivery.longitude')) && (
                        <p className="text-xs text-red-600">
                            {error('delivery.latitude') ?? error('delivery.longitude')}
                        </p>
                    )}
                    {text('maps_url', 'O pega un enlace de Google Maps', {
                        error_key: 'delivery.maps_url',
                        type: 'url',
                        placeholder: 'https://maps.app.goo.gl/…',
                    })}
                </div>

                <label className="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-2">
                    <input
                        type="checkbox"
                        checked={form.other_recipient}
                        onChange={(event) => change('other_recipient', event.target.checked)}
                    />
                    Otra persona recibirá el pedido
                </label>
                {form.other_recipient && (
                    <>
                        {text('recipient_name', 'Nombre de quien recibe', { error_key: 'delivery.recipient_name' })}
                        {text('recipient_phone', 'Teléfono de quien recibe', {
                            error_key: 'delivery.recipient_phone',
                            type: 'tel',
                        })}
                    </>
                )}
            </Section>

            <Field label="Observaciones (opcional)" error={error('notes')}>
                <textarea
                    value={form.notes}
                    onChange={(event) => change('notes', event.target.value)}
                    rows={3}
                    maxLength={500}
                    className={input_class}
                />
            </Field>

            <Button type="submit" className="py-3">
                Revisar pedido
            </Button>
        </form>
    );
}

interface TextOptions {
    type?: string;
    hint?: string;
    placeholder?: string;
    autocomplete?: string;
    input_mode?: 'numeric' | 'tel' | 'email';
    error_key?: string;
    className?: string;
}

function Section({ title, children }: { title: string; children: ReactNode }) {
    return (
        <section className="flex flex-col gap-4">
            <h2 className="text-base font-semibold">{title}</h2>
            <div className="grid gap-4 sm:grid-cols-2">{children}</div>
        </section>
    );
}

function Choice({
    name,
    checked,
    disabled = false,
    on_select,
    children,
}: {
    name: string;
    checked: boolean;
    disabled?: boolean;
    on_select: () => void;
    children: ReactNode;
}) {
    const look = disabled
        ? 'cursor-not-allowed border-zinc-200 text-zinc-400 line-through'
        : checked
          ? 'cursor-pointer border-zinc-900 bg-zinc-900 text-white'
          : 'cursor-pointer border-zinc-300 hover:border-zinc-500';

    return (
        <label className={`rounded-lg border px-4 py-2 text-sm ${look}`}>
            <input
                type="radio"
                name={name}
                checked={checked}
                disabled={disabled}
                onChange={on_select}
                className="sr-only"
            />
            {children}
        </label>
    );
}

interface ReviewProps {
    form: CheckoutForm;
    slots: SlotOption[];
    pays_online: boolean;
    reservation_minutes: number;
    is_saving: boolean;
    on_back: () => void;
    on_confirm: () => void;
}

function Review({ form, slots, pays_online, reservation_minutes, is_saving, on_back, on_confirm }: ReviewProps) {
    const slot = slots.find((item) => item.value === form.slot);
    const recipient =
        form.other_recipient && form.recipient_name ? form.recipient_name : `${form.first_name} ${form.last_name}`;

    return (
        <section className="flex flex-col gap-5 rounded-xl border border-zinc-200 p-6">
            <h2 className="text-lg font-semibold">Confirma tu dirección y datos</h2>
            <dl className="grid gap-4 text-sm sm:grid-cols-2">
                <ReviewItem label="Se entrega en">
                    {form.address}
                    {form.reference && <span className="block text-zinc-500">Ref.: {form.reference}</span>}
                    <span className="block text-zinc-500">
                        {[form.district, form.province, form.department].filter(Boolean).join(', ')}
                    </span>
                </ReviewItem>
                <ReviewItem label="Fecha y horario">
                    <span>{form.date ? format_day(form.date) : '—'}</span>
                    <span className="block text-zinc-500">{slot ? `${slot.start} – ${slot.end}` : 'Sin horario'}</span>
                </ReviewItem>
                <ReviewItem label="Recibe">{recipient}</ReviewItem>
                <ReviewItem label="Comprobante">
                    {form.receipt_type === 'factura'
                        ? `Factura · RUC ${form.ruc} · ${form.business_name}`
                        : `Boleta · ${document_labels[form.document_type]} ${form.document_number}`}
                </ReviewItem>
                <ReviewItem label="Contacto">
                    {form.email}
                    <span className="block text-zinc-500">{form.phone}</span>
                </ReviewItem>
                {(form.latitude || form.maps_url) && (
                    <ReviewItem label="Ubicación en mapa">
                        {form.latitude ? `${form.latitude}, ${form.longitude}` : 'Enlace de Google Maps'}
                    </ReviewItem>
                )}
            </dl>
            <p className="rounded-lg bg-amber-50 p-3 text-sm text-amber-800">
                {pays_online
                    ? `Al confirmar, separamos tus productos por ${reservation_minutes} minutos para que pagues con tarjeta o Yape.`
                    : 'Al confirmar, tu pedido queda registrado como pendiente de pago. Te contactaremos para coordinar el pago.'}
            </p>
            <div className="flex flex-col-reverse gap-3 sm:flex-row sm:justify-end">
                <Button variant="secondary" onClick={on_back} disabled={is_saving}>
                    Corregir datos
                </Button>
                <Button onClick={on_confirm} disabled={is_saving} className="px-6 py-2.5">
                    {is_saving ? 'Registrando pedido…' : 'Confirmar pedido'}
                </Button>
            </div>
        </section>
    );
}

function ReviewItem({ label, children }: { label: string; children: ReactNode }) {
    return (
        <div>
            <dt className="text-xs font-medium tracking-wide text-zinc-500 uppercase">{label}</dt>
            <dd className="mt-1 text-zinc-900">{children}</dd>
        </div>
    );
}

/** Time windows already full on the chosen day. Unknown counts as open: the server has the last word. */
function useFullSlots(store_slug: string, date: string): DeliverySlot[] {
    const [full, set_full] = useState<DeliverySlot[]>([]);

    useEffect(() => {
        if (!date) return;
        const controller = new AbortController();
        request_json<{ value: DeliverySlot; available: boolean }[]>(
            'GET',
            `/tienda/${store_slug}/api/horarios-de-entrega`,
            { params: { date }, signal: controller.signal },
        )
            .then((slots) => set_full(slots.filter((slot) => !slot.available).map((slot) => slot.value)))
            .catch(() => set_full([]));

        return () => controller.abort();
    }, [store_slug, date]);

    return full;
}

function OrderSummary({ cart, shipping }: { cart: CartView; shipping: ShippingRules }) {
    const shipping_total = shipping_for(cart.subtotal, shipping);

    return (
        <aside className="flex h-fit flex-col gap-4 rounded-xl border border-zinc-200 p-5">
            <h2 className="text-base font-semibold">Resumen</h2>
            <ul className="flex flex-col gap-3">
                {cart.items.map((line) => (
                    <li key={line.id} className="flex justify-between gap-3 text-sm">
                        <span>
                            {line.quantity} × {line.product_name}
                            <span className="block text-xs text-zinc-500">{line.variant_name}</span>
                        </span>
                        <span className="shrink-0">{format_money(line.line_total)}</span>
                    </li>
                ))}
            </ul>
            <div className="flex flex-col gap-1 border-t border-zinc-100 pt-3 text-sm">
                <div className="flex justify-between">
                    <span className="text-zinc-600">Subtotal</span>
                    <span className="text-zinc-600">{format_money(cart.subtotal)}</span>
                </div>
                <div className="flex justify-between">
                    <span className="text-zinc-600">Envío</span>
                    <span className="text-zinc-600">
                        {shipping_total === '0.00' ? 'Gratis' : format_money(shipping_total)}
                    </span>
                </div>
                {shipping.free_from !== null && shipping_total !== '0.00' && (
                    <p className="text-xs text-zinc-500">Envío gratis desde {format_money(shipping.free_from)}.</p>
                )}
                <div className="flex justify-between text-base font-semibold">
                    <span>Total</span>
                    <span>{format_money(total_with(cart.subtotal, shipping_total))}</span>
                </div>
            </div>
        </aside>
    );
}

interface OrderPlacedProps {
    order: PlacedOrder;
    store: StoreSummary;
    email: string;
    public_key: string | null;
}

function OrderPlaced({ order, store, email, public_key }: OrderPlacedProps) {
    const [copied, set_copied] = useState(false);
    const [payment, set_payment] = useState<'unpaid' | 'paid' | 'processing'>('unpaid');
    const tracking_url = `/pedido/${order.tracking_code}`;
    const can_pay = public_key !== null && order.pay_before !== null;

    const copy = async () => {
        await navigator.clipboard.writeText(order.tracking_code).catch(() => undefined);
        set_copied(true);
    };

    return (
        <section className="mx-auto flex max-w-lg flex-col items-center gap-5 py-10 text-center">
            <h1 className="text-2xl font-semibold tracking-tight">
                {payment === 'paid' ? '¡Pago recibido!' : '¡Pedido registrado!'}
            </h1>
            <PaymentMessage order={order} payment={payment} can_pay={can_pay} />

            {can_pay && payment === 'unpaid' && (
                <PayOnline order={order} store={store} email={email} public_key={public_key} on_result={set_payment} />
            )}

            <div className="w-full rounded-xl border border-zinc-200 bg-zinc-50 p-5">
                <p className="text-xs font-medium tracking-wide text-zinc-500 uppercase">Código de seguimiento</p>
                <p className="mt-2 font-mono text-2xl tracking-widest">
                    {order.tracking_code.replace(/(\d{4})(?=\d)/g, '$1 ')}
                </p>
                <Button variant="secondary" size="sm" className="mt-3" onClick={copy}>
                    {copied ? 'Copiado' : 'Copiar código'}
                </Button>
            </div>
            <p className="text-sm text-amber-700">
                Guárdalo: es la única vez que lo mostramos y lo necesitarás para consultar tu pedido.
            </p>
            <Link href={tracking_url} className="text-sm font-medium underline">
                Ver el estado de mi pedido
            </Link>
        </section>
    );
}

function PaymentMessage({
    order,
    payment,
    can_pay,
}: {
    order: PlacedOrder;
    payment: 'unpaid' | 'paid' | 'processing';
    can_pay: boolean;
}) {
    const summary = (
        <>
            Tu pedido <strong>{order.order_number}</strong> por {format_money(order.grand_total)}
        </>
    );

    if (payment === 'paid') {
        return <p className="text-sm text-zinc-600">{summary} está pagado. Te enviamos la confirmación por correo.</p>;
    }
    if (payment === 'processing') {
        return (
            <p className="text-sm text-zinc-600">
                {summary}: estamos confirmando tu pago con el banco. Revisa el estado en unos minutos.
            </p>
        );
    }
    if (can_pay && order.pay_before) {
        return (
            <p className="text-sm text-zinc-600">
                {summary} te espera. Paga antes de las {format_date_time(order.pay_before)}; después liberamos los
                productos.
            </p>
        );
    }

    return (
        <p className="text-sm text-zinc-600">{summary} quedó pendiente de pago. Te contactaremos para coordinarlo.</p>
    );
}

interface PayOnlineProps {
    order: PlacedOrder;
    store: StoreSummary;
    email: string;
    public_key: string;
    on_result: (result: 'paid' | 'processing') => void;
}

function PayOnline({ order, store, email, public_key, on_result }: PayOnlineProps) {
    const [is_opening, set_is_opening] = useState(false);
    const [window_error, set_window_error] = useState<string | null>(null);
    const { errors, form_error, is_saving, submit, reset } = useSubmit();

    const charge = (token_id: string, close: () => void) =>
        submit(async () => {
            try {
                const result = await request_json<{ status: 'paid' | 'processing' }>(
                    'POST',
                    `/tienda/${store.slug}/api/pedidos/${order.id}/pagos`,
                    { body: { token_id } },
                );
                on_result(result.status);
            } finally {
                close();
            }
        }, 'No se pudo completar el pago. Revisa tu conexión e inténtalo de nuevo.');

    const pay = async () => {
        reset();
        set_window_error(null);
        set_is_opening(true);
        try {
            await open_payment_window(
                { public_key, title: store.name, amount_in_cents: to_cents(order.grand_total), email },
                { on_token: (token_id, close) => void charge(token_id, close), on_error: set_window_error },
            );
        } catch (error) {
            set_window_error(error instanceof Error ? error.message : 'No se pudo abrir la pasarela de pago.');
        } finally {
            set_is_opening(false);
        }
    };

    const message = window_error ?? first_error(errors, 'token_id') ?? form_error;

    return (
        <div className="flex w-full flex-col items-center gap-2">
            <Button onClick={pay} disabled={is_opening || is_saving} className="w-full px-6 py-3 text-base">
                {is_saving
                    ? 'Procesando pago…'
                    : is_opening
                      ? 'Abriendo pasarela…'
                      : `Pagar ${format_money(order.grand_total)} con tarjeta o Yape`}
            </Button>
            {message && (
                <p role="alert" className="text-sm text-red-600">
                    {message}
                </p>
            )}
            <p className="text-xs text-zinc-500">
                Pago seguro procesado por Culqi. No guardamos los datos de tu tarjeta.
            </p>
        </div>
    );
}

function CheckoutSkeleton() {
    return (
        <div aria-busy="true" aria-label="Cargando" className="grid gap-8 lg:grid-cols-[1fr_340px]">
            <div className="flex flex-col gap-4">
                {Array.from({ length: 6 }, (_, index) => (
                    <Skeleton key={index} className="h-10 w-full" />
                ))}
            </div>
            <Skeleton className="h-56 rounded-xl" />
        </div>
    );
}
