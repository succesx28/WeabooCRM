import { Link } from '@inertiajs/react';
import { type FormEvent, type ReactNode, useState } from 'react';

import { ActivityFeed } from '@/components/crm/ActivityFeed';
import { AssigneeSelect, assignee_value } from '@/components/crm/AssigneeSelect';
import { NewOpportunityForm, OpportunityList } from '@/components/crm/Opportunities';
import { RelatedTasks } from '@/components/tasks/Tasks';
import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { EmptyState } from '@/components/ui/EmptyState';
import { ErrorState } from '@/components/ui/ErrorState';
import { Field, TextField, input_class } from '@/components/ui/Field';
import { Pagination } from '@/components/ui/Pagination';
import { Skeleton } from '@/components/ui/Skeleton';
import { useJsonResource } from '@/hooks/useJsonResource';
import { usePaginatedResource } from '@/hooks/usePaginatedResource';
import { useSubmit } from '@/hooks/useSubmit';
import PanelLayout from '@/layouts/PanelLayout';
import { document_labels, lead_status_labels, lead_status_tones, source_labels } from '@/lib/crm';
import { format_date_time, format_money } from '@/lib/format';
import { first_error, form_text, request_json } from '@/lib/http';
import { order_status_labels, order_status_tones, payment_status_labels, payment_status_tones } from '@/lib/labels';
import { conversation_status_labels, conversation_status_tones, format_message_time, format_wa_id } from '@/lib/inbox';
import type { CustomerDetail, Lead } from '@/types/crm';
import type { Conversation } from '@/types/inbox';
import type { OrderStatus, PaymentStatus } from '@/types/store';

interface Props {
    customer_id: number;
    customer_name: string;
    can_manage: boolean;
    can_view_orders: boolean;
}

type Tab = 'data' | 'pipeline' | 'orders' | 'whatsapp' | 'tasks' | 'activities';

export default function CustomerShow({ customer_id, customer_name, can_manage, can_view_orders }: Props) {
    const [tab, set_tab] = useState<Tab>('data');
    const base_url = `/panel/api/customers/${customer_id}`;
    const tabs: [Tab, string][] = [
        ['data', 'Datos'],
        ['pipeline', 'Prospectos y oportunidades'],
        ...(can_view_orders ? ([['orders', 'Pedidos']] as [Tab, string][]) : []),
        ['whatsapp', 'WhatsApp'],
        ['tasks', 'Tareas'],
        ['activities', 'Actividades'],
    ];

    return (
        <PanelLayout
            title={customer_name || 'Cliente'}
            actions={
                <Link href="/panel/clientes" className="text-sm text-zinc-600 hover:text-zinc-900">
                    ← Clientes
                </Link>
            }
        >
            <nav
                role="tablist"
                aria-label="Secciones del cliente"
                className="mb-4 flex gap-1 overflow-x-auto border-b border-zinc-200"
            >
                {tabs.map(([value, label]) => (
                    <button
                        key={value}
                        type="button"
                        role="tab"
                        aria-selected={tab === value}
                        onClick={() => set_tab(value)}
                        className={`-mb-px border-b-2 px-3 py-2 text-sm font-medium whitespace-nowrap ${
                            tab === value
                                ? 'border-zinc-900 text-zinc-900'
                                : 'border-transparent text-zinc-500 hover:text-zinc-800'
                        }`}
                    >
                        {label}
                    </button>
                ))}
            </nav>

            {tab === 'data' && <CustomerData url={base_url} can_manage={can_manage} />}
            {tab === 'pipeline' && <CustomerPipeline customer_id={customer_id} />}
            {tab === 'orders' && <CustomerOrders url={`${base_url}/orders`} />}
            {tab === 'whatsapp' && <CustomerConversations customer_id={customer_id} />}
            {tab === 'tasks' && <CustomerTasks customer_id={customer_id} />}
            {tab === 'activities' && (
                <Card>
                    <ActivityFeed url={`${base_url}/activities`} />
                </Card>
            )}
        </PanelLayout>
    );
}

function Card({ title, children }: { title?: string; children: ReactNode }) {
    return (
        <section className="rounded-xl border border-zinc-200 bg-white p-5">
            {title && <h2 className="mb-3 text-sm font-semibold text-zinc-900">{title}</h2>}
            {children}
        </section>
    );
}

function CustomerData({ url, can_manage }: { url: string; can_manage: boolean }) {
    const { data: customer, error, reload, replace } = useJsonResource<CustomerDetail>(url);

    if (error) return <ErrorState message={error} on_retry={reload} />;
    if (!customer) {
        return (
            <div aria-busy="true" aria-label="Cargando" className="grid gap-6 lg:grid-cols-[1fr_300px]">
                <Skeleton className="h-80 rounded-xl" />
                <Skeleton className="h-48 rounded-xl" />
            </div>
        );
    }

    return (
        <div className="grid gap-6 lg:grid-cols-[1fr_300px]">
            <CustomerForm key={customer.id} customer={customer} url={url} can_manage={can_manage} on_saved={replace} />
            <Card title="Resumen">
                <dl className="flex flex-col gap-3 text-sm">
                    <Summary label="Compras pagadas">
                        {format_money(customer.total_purchased)} · {customer.paid_orders_count}{' '}
                        {customer.paid_orders_count === 1 ? 'pedido' : 'pedidos'}
                    </Summary>
                    <Summary label="Última actividad">
                        {customer.last_activity_at ? format_date_time(customer.last_activity_at) : 'Sin actividades'}
                    </Summary>
                    <Summary label="Origen">{source_labels[customer.source]}</Summary>
                    <Summary label="Vendedor">{customer.assignee?.name ?? 'Sin asignar'}</Summary>
                    <Summary label="Cliente desde">{format_date_time(customer.created_at)}</Summary>
                </dl>
            </Card>
        </div>
    );
}

function Summary({ label, children }: { label: string; children: ReactNode }) {
    return (
        <div>
            <dt className="text-xs text-zinc-500">{label}</dt>
            <dd className="mt-0.5 text-zinc-900">{children}</dd>
        </div>
    );
}

interface CustomerFormProps {
    customer: CustomerDetail;
    url: string;
    can_manage: boolean;
    on_saved: (customer: CustomerDetail) => void;
}

function CustomerForm({ customer, url, can_manage, on_saved }: CustomerFormProps) {
    const { errors, form_error, is_saving, submit } = useSubmit();
    const [saved, set_saved] = useState(false);
    const is_company = customer.document_type === 'ruc';

    const save = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const data = new FormData(event.currentTarget);
        const text = (name: string) => form_text(data, name);
        set_saved(false);

        void submit(async () => {
            on_saved(
                await request_json<CustomerDetail>('PATCH', url, {
                    body: {
                        ...(is_company
                            ? { business_name: text('business_name') }
                            : { first_name: text('first_name'), last_name: text('last_name') }),
                        email: text('email'),
                        phone: text('phone'),
                        whatsapp_phone: text('whatsapp_phone'),
                        notes: text('notes'),
                        ...(can_manage ? { assigned_user_id: assignee_value(data) } : {}),
                    },
                }),
            );
            set_saved(true);
        }, 'No se pudieron guardar los cambios.');
    };

    return (
        <form onSubmit={save} className="grid gap-4 rounded-xl border border-zinc-200 bg-white p-5 sm:grid-cols-2">
            <p className="text-sm text-zinc-600 sm:col-span-2">
                {document_labels[customer.document_type]} <strong>{customer.document_number}</strong>
                <span className="block text-xs text-zinc-500">El documento identifica al cliente y no se edita.</span>
            </p>
            {is_company ? (
                <TextField
                    name="business_name"
                    label="Razón social"
                    default_value={customer.business_name}
                    error={first_error(errors, 'business_name')}
                    className="sm:col-span-2"
                />
            ) : (
                <>
                    <TextField
                        name="first_name"
                        label="Nombres"
                        default_value={customer.first_name}
                        error={first_error(errors, 'first_name')}
                    />
                    <TextField
                        name="last_name"
                        label="Apellidos"
                        default_value={customer.last_name}
                        error={first_error(errors, 'last_name')}
                    />
                </>
            )}
            <TextField
                name="phone"
                label="Teléfono"
                type="tel"
                default_value={customer.phone}
                error={first_error(errors, 'phone')}
            />
            <TextField
                name="whatsapp_phone"
                label="WhatsApp"
                type="tel"
                default_value={customer.whatsapp_phone}
                error={first_error(errors, 'whatsapp_phone')}
            />
            <TextField
                name="email"
                label="Correo"
                type="email"
                default_value={customer.email}
                error={first_error(errors, 'email')}
            />
            {can_manage && (
                <AssigneeSelect default_value={customer.assignee?.id} error={first_error(errors, 'assigned_user_id')} />
            )}
            <Field label="Notas" error={first_error(errors, 'notes')} className="sm:col-span-2">
                <textarea
                    name="notes"
                    rows={3}
                    maxLength={2000}
                    defaultValue={customer.notes ?? ''}
                    className={input_class}
                />
            </Field>
            <div className="flex items-center justify-end gap-3 sm:col-span-2">
                {form_error && <p className="mr-auto text-sm text-red-600">{form_error}</p>}
                {saved && !form_error && <p className="mr-auto text-sm text-emerald-700">Cambios guardados.</p>}
                <Button type="submit" disabled={is_saving}>
                    {is_saving ? 'Guardando…' : 'Guardar cambios'}
                </Button>
            </div>
        </form>
    );
}

function CustomerPipeline({ customer_id }: { customer_id: number }) {
    const [is_creating, set_is_creating] = useState(false);
    const [reload_key, set_reload_key] = useState(0);
    const leads = usePaginatedResource<Lead>('/panel/api/leads', { customer_id, per_page: 50 });

    return (
        <div className="flex flex-col gap-6">
            <Card title="Oportunidades">
                {is_creating ? (
                    <NewOpportunityForm
                        customer_id={customer_id}
                        on_cancel={() => set_is_creating(false)}
                        on_created={() => {
                            set_is_creating(false);
                            set_reload_key((key) => key + 1);
                        }}
                    />
                ) : (
                    <Button variant="secondary" size="sm" className="mb-3" onClick={() => set_is_creating(true)}>
                        Nueva oportunidad
                    </Button>
                )}
                <OpportunityList key={reload_key} filters={{ customer_id }} />
            </Card>
            <Card title="Prospectos de origen">
                {leads.error ? (
                    <ErrorState message={leads.error} on_retry={leads.reload} />
                ) : !leads.page ? (
                    <Skeleton className="h-12 w-full" />
                ) : leads.page.data.length === 0 ? (
                    <p className="text-sm text-zinc-500">Este cliente no vino de un prospecto.</p>
                ) : (
                    <ul className="divide-y divide-zinc-100 text-sm">
                        {leads.page.data.map((lead) => (
                            <li key={lead.id} className="flex items-center justify-between gap-3 py-2.5">
                                <Link href={`/panel/prospectos/${lead.id}`} className="font-medium hover:underline">
                                    {lead.title}
                                </Link>
                                <Badge label={lead_status_labels[lead.status]} tone={lead_status_tones[lead.status]} />
                            </li>
                        ))}
                    </ul>
                )}
            </Card>
        </div>
    );
}

interface CustomerOrder {
    id: number;
    order_number: string;
    status: OrderStatus;
    payment_status: PaymentStatus;
    grand_total: string;
    created_at: string;
}

function CustomerOrders({ url }: { url: string }) {
    const [page_number, set_page_number] = useState(1);
    const { page, is_loading, error, reload } = usePaginatedResource<CustomerOrder>(url, { page: page_number });

    if (error) return <ErrorState message={error} on_retry={reload} />;

    return (
        <section className="overflow-hidden rounded-xl border border-zinc-200 bg-white">
            {!page ? (
                <div aria-busy="true" aria-label="Cargando" className="flex flex-col gap-3 p-5">
                    {Array.from({ length: 3 }, (_, index) => (
                        <Skeleton key={index} className="h-10 w-full" />
                    ))}
                </div>
            ) : page.data.length === 0 ? (
                <EmptyState title="Sin pedidos" description="Los pedidos que haga en la tienda aparecerán aquí." />
            ) : (
                <ul className={`divide-y divide-zinc-100 text-sm ${is_loading ? 'opacity-60' : ''}`}>
                    {page.data.map((order) => (
                        <li key={order.id} className="flex flex-wrap items-center justify-between gap-3 px-5 py-3">
                            <span>
                                <Link href={`/panel/pedidos/${order.id}`} className="font-medium hover:underline">
                                    {order.order_number}
                                </Link>
                                <span className="block text-xs text-zinc-500">
                                    {format_date_time(order.created_at)}
                                </span>
                            </span>
                            <span className="flex items-center gap-2">
                                <span className="tabular-nums">{format_money(order.grand_total)}</span>
                                <Badge
                                    label={order_status_labels[order.status]}
                                    tone={order_status_tones[order.status]}
                                />
                                <Badge
                                    label={payment_status_labels[order.payment_status]}
                                    tone={payment_status_tones[order.payment_status]}
                                />
                            </span>
                        </li>
                    ))}
                </ul>
            )}
            {page && page.last_page > 1 && (
                <Pagination page={page} is_loading={is_loading} on_change={set_page_number} />
            )}
        </section>
    );
}

function CustomerConversations({ customer_id }: { customer_id: number }) {
    const [page_number, set_page_number] = useState(1);
    const { page, is_loading, error, reload } = usePaginatedResource<Conversation>('/panel/api/conversations', {
        customer_id,
        page: page_number,
        per_page: 10,
    });

    if (error) return <ErrorState message={error} on_retry={reload} />;

    return (
        <section className="overflow-hidden rounded-xl border border-zinc-200 bg-white">
            {!page ? (
                <div aria-busy="true" aria-label="Cargando" className="flex flex-col gap-3 p-5">
                    {Array.from({ length: 2 }, (_, index) => (
                        <Skeleton key={index} className="h-12 w-full" />
                    ))}
                </div>
            ) : page.data.length === 0 ? (
                <EmptyState
                    title="Sin conversaciones"
                    description="Las conversaciones de WhatsApp vinculadas a este cliente aparecerán aquí."
                />
            ) : (
                <ul className={`divide-y divide-zinc-100 text-sm ${is_loading ? 'opacity-60' : ''}`}>
                    {page.data.map((conversation) => (
                        <li
                            key={conversation.id}
                            className="flex flex-wrap items-center justify-between gap-3 px-5 py-3"
                        >
                            <span className="min-w-0 flex-1">
                                <Link
                                    href={`/panel/whatsapp?conversation=${conversation.id}`}
                                    className="font-medium hover:underline"
                                >
                                    {format_wa_id(conversation.contact_wa_id)}
                                </Link>
                                <span className="block truncate text-zinc-600">
                                    {conversation.last_message_preview ?? 'Sin mensajes'}
                                </span>
                            </span>
                            <span className="flex items-center gap-2 text-xs text-zinc-500">
                                {conversation.last_message_at && format_message_time(conversation.last_message_at)}
                                <span>{conversation.assignee?.name ?? 'Sin asignar'}</span>
                                <Badge
                                    label={conversation_status_labels[conversation.status]}
                                    tone={conversation_status_tones[conversation.status]}
                                />
                            </span>
                        </li>
                    ))}
                </ul>
            )}
            {page && page.last_page > 1 && (
                <Pagination page={page} is_loading={is_loading} on_change={set_page_number} />
            )}
        </section>
    );
}

function CustomerTasks({ customer_id }: { customer_id: number }) {
    return (
        <Card title="Tareas sobre este cliente">
            <RelatedTasks
                related={{ type: 'customer', id: customer_id }}
                empty_text="No hay tareas sobre este cliente."
            />
        </Card>
    );
}
