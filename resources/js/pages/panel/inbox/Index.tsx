import { Link } from '@inertiajs/react';
import { type FormEvent, type KeyboardEvent, useCallback, useEffect, useRef, useState } from 'react';

import { SellerFilter } from '@/components/crm/AssigneeSelect';
import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { EmptyState } from '@/components/ui/EmptyState';
import { ErrorState } from '@/components/ui/ErrorState';
import { Field, TextField, input_class } from '@/components/ui/Field';
import { Pagination } from '@/components/ui/Pagination';
import { Skeleton } from '@/components/ui/Skeleton';
import { useDebouncedValue } from '@/hooks/useDebouncedValue';
import { useJsonResource } from '@/hooks/useJsonResource';
import { usePaginatedResource } from '@/hooks/usePaginatedResource';
import { useSubmit } from '@/hooks/useSubmit';
import PanelLayout from '@/layouts/PanelLayout';
import { format_date_time } from '@/lib/format';
import { document_labels } from '@/lib/crm';
import { HttpError, first_error, form_text, request_json } from '@/lib/http';
import {
    conversation_status_labels,
    conversation_status_tones,
    format_message_time,
    format_wa_id,
    message_status_labels,
} from '@/lib/inbox';
import type { Paginated } from '@/types';
import type { CustomerListItem, DocumentType, Opportunity, UserSummary } from '@/types/crm';
import type { Conversation, ConversationStatus, Message, MessageMedia, MessagePage } from '@/types/inbox';
import type { OrderListItem } from '@/types/store';

const LIST_REFRESH_MS = 10_000;
const MESSAGES_REFRESH_MS = 5_000;

interface Props {
    can_manage: boolean;
    can_configure: boolean;
    can_view_orders: boolean;
    is_connected: boolean;
    user_id: number;
    selected_id: number | null;
}

type Scope = '' | 'mine' | 'unassigned';

export default function InboxIndex({
    can_manage,
    can_configure,
    can_view_orders,
    is_connected,
    user_id,
    selected_id: linked_id,
}: Props) {
    const [search, set_search] = useState('');
    const [status, set_status] = useState<ConversationStatus | ''>('open');
    const [scope, set_scope] = useState<Scope>('');
    const [assigned_user_id, set_assigned_user_id] = useState('');
    const [page_number, set_page_number] = useState(1);
    const [selected_id, set_selected_id] = useState<number | null>(linked_id);
    const debounced_search = useDebouncedValue(search);

    const { page, is_loading, error, reload } = usePaginatedResource<Conversation>(
        '/panel/api/conversations',
        { search: debounced_search, status, scope, assigned_user_id, page: page_number, per_page: 30 },
        { refresh_ms: LIST_REFRESH_MS },
    );

    const change_filter = (apply: () => void) => {
        apply();
        set_page_number(1);
    };

    return (
        <PanelLayout
            title="WhatsApp"
            actions={
                can_configure && (
                    <Link
                        href="/panel/configuracion/whatsapp"
                        className="text-sm font-medium text-zinc-600 hover:text-zinc-900"
                    >
                        Configurar número
                    </Link>
                )
            }
        >
            {!is_connected && (
                <p className="mb-4 rounded-lg border border-amber-200 bg-amber-50 px-4 py-3 text-sm text-amber-800">
                    El número de WhatsApp de la tienda aún no está conectado: no llegarán mensajes nuevos ni se podrá
                    responder.{' '}
                    {can_configure ? (
                        <Link href="/panel/configuracion/whatsapp" className="font-medium underline">
                            Conectarlo
                        </Link>
                    ) : (
                        'Pide a un administrador que lo conecte.'
                    )}
                </p>
            )}

            <div className="grid gap-4 lg:h-[calc(100vh-9.5rem)] lg:grid-cols-[22rem_1fr]">
                <section className="flex min-h-0 flex-col overflow-hidden rounded-xl border border-zinc-200 bg-white">
                    <div className="flex flex-col gap-2 border-b border-zinc-100 p-3">
                        <input
                            type="search"
                            value={search}
                            onChange={(event) => change_filter(() => set_search(event.target.value))}
                            placeholder="Nombre o número"
                            aria-label="Buscar conversaciones"
                            className="w-full rounded-md border border-zinc-300 px-3 py-1.5 text-sm"
                        />
                        <div className="flex flex-wrap gap-2">
                            <select
                                value={status}
                                onChange={(event) =>
                                    change_filter(() => set_status(event.target.value as ConversationStatus | ''))
                                }
                                aria-label="Filtrar por estado"
                                className="rounded-md border border-zinc-300 bg-white px-2 py-1 text-sm"
                            >
                                <option value="">Todos los estados</option>
                                {Object.entries(conversation_status_labels).map(([value, label]) => (
                                    <option key={value} value={value}>
                                        {label}
                                    </option>
                                ))}
                            </select>
                            <select
                                value={scope}
                                onChange={(event) => change_filter(() => set_scope(event.target.value as Scope))}
                                aria-label="Filtrar por responsable"
                                className="rounded-md border border-zinc-300 bg-white px-2 py-1 text-sm"
                            >
                                <option value="">{can_manage ? 'Todas' : 'Mías y sin asignar'}</option>
                                <option value="mine">Mías</option>
                                <option value="unassigned">Sin asignar</option>
                            </select>
                            {can_manage && scope === '' && (
                                <SellerFilter
                                    value={assigned_user_id}
                                    on_change={(value) => change_filter(() => set_assigned_user_id(value))}
                                />
                            )}
                        </div>
                    </div>

                    <div className="min-h-0 flex-1 overflow-y-auto">
                        {error ? (
                            <ErrorState message={error} on_retry={reload} />
                        ) : is_loading && !page ? (
                            <ListSkeleton />
                        ) : page?.data.length === 0 ? (
                            <EmptyState
                                title="No hay conversaciones"
                                description="Cuando un cliente escriba al WhatsApp de la tienda, aparecerá aquí."
                            />
                        ) : (
                            <ul className={is_loading ? 'opacity-60 transition-opacity' : ''}>
                                {page?.data.map((conversation) => (
                                    <ConversationItem
                                        key={conversation.id}
                                        conversation={conversation}
                                        is_selected={conversation.id === selected_id}
                                        on_select={() => set_selected_id(conversation.id)}
                                    />
                                ))}
                            </ul>
                        )}
                    </div>

                    {page && !error && page.last_page > 1 && (
                        <Pagination page={page} is_loading={is_loading} on_change={set_page_number} />
                    )}
                </section>

                <section className="flex min-h-[32rem] flex-col overflow-hidden rounded-xl border border-zinc-200 bg-white">
                    {selected_id ? (
                        <ConversationPanel
                            key={selected_id}
                            conversation_id={selected_id}
                            can_manage={can_manage}
                            can_view_orders={can_view_orders}
                            user_id={user_id}
                            on_changed={reload}
                        />
                    ) : (
                        <div className="m-auto">
                            <EmptyState
                                title="Elige una conversación"
                                description="Verás el historial y podrás responder desde aquí."
                            />
                        </div>
                    )}
                </section>
            </div>
        </PanelLayout>
    );
}

function contact_title(conversation: Conversation): string {
    return conversation.customer?.label ?? conversation.contact_name ?? format_wa_id(conversation.contact_wa_id);
}

function ConversationItem({
    conversation,
    is_selected,
    on_select,
}: {
    conversation: Conversation;
    is_selected: boolean;
    on_select: () => void;
}) {
    return (
        <li className="border-b border-zinc-100">
            <button
                type="button"
                onClick={on_select}
                aria-current={is_selected ? 'true' : undefined}
                className={`flex w-full flex-col gap-1 px-4 py-3 text-left ${is_selected ? 'bg-zinc-100' : 'hover:bg-zinc-50'}`}
            >
                <span className="flex items-center gap-2">
                    <span className="min-w-0 flex-1 truncate text-sm font-medium text-zinc-900">
                        {contact_title(conversation)}
                    </span>
                    {conversation.last_message_at && (
                        <span className="shrink-0 text-xs text-zinc-500">
                            {format_message_time(conversation.last_message_at)}
                        </span>
                    )}
                </span>
                <span className="flex items-center gap-2">
                    <span className="min-w-0 flex-1 truncate text-sm text-zinc-600">
                        {conversation.last_message_preview ?? 'Sin mensajes'}
                    </span>
                    {conversation.unread_count > 0 && (
                        <span
                            className="shrink-0 rounded-full bg-emerald-600 px-1.5 text-xs font-medium text-white tabular-nums"
                            aria-label={`${conversation.unread_count} sin leer`}
                        >
                            {conversation.unread_count}
                        </span>
                    )}
                </span>
                <span className="flex items-center gap-2 text-xs text-zinc-500">
                    <Badge
                        label={conversation_status_labels[conversation.status]}
                        tone={conversation_status_tones[conversation.status]}
                    />
                    <span className="truncate">{conversation.assignee?.name ?? 'Sin asignar'}</span>
                </span>
            </button>
        </li>
    );
}

function ListSkeleton() {
    return (
        <div className="flex flex-col gap-4 p-4" aria-hidden="true">
            {Array.from({ length: 6 }, (_, index) => (
                <div key={index} className="flex flex-col gap-2">
                    <Skeleton className="h-4 w-2/3" />
                    <Skeleton className="h-3 w-full" />
                </div>
            ))}
        </div>
    );
}

interface PanelProps {
    conversation_id: number;
    can_manage: boolean;
    can_view_orders: boolean;
    user_id: number;
    on_changed: () => void;
}

function ConversationPanel({ conversation_id, can_manage, can_view_orders, user_id, on_changed }: PanelProps) {
    const url = `/panel/api/conversations/${conversation_id}`;
    const { data: conversation, error, reload, replace } = useJsonResource<Conversation>(url);
    const { errors, form_error, is_saving, submit } = useSubmit();
    const update_error = form_error ?? Object.values(errors)[0]?.[0];
    const [is_registering, set_is_registering] = useState(false);

    const refresh_conversation = useCallback(() => {
        request_json<Conversation>('GET', url)
            .then(replace)
            .catch(() => undefined);
    }, [url, replace]);

    // New messages from the contact are seen as soon as they show up here.
    const mark_read = useCallback(() => {
        void request_json('POST', `${url}/read`)
            .then(() => {
                refresh_conversation();
                on_changed();
            })
            .catch(() => undefined);
    }, [url, refresh_conversation, on_changed]);

    const messages = useMessages(url, mark_read);

    const change = (changes: Record<string, unknown>) =>
        submit(async () => {
            replace(await request_json<Conversation>('PATCH', url, { body: changes }));
            on_changed();
        }, 'No se pudo actualizar la conversación.');

    if (error) {
        return <ErrorState message={error} on_retry={reload} />;
    }
    if (!conversation) {
        return (
            <div className="flex flex-col gap-3 p-5" aria-hidden="true">
                <Skeleton className="h-5 w-1/3" />
                <Skeleton className="h-4 w-1/2" />
                <Skeleton className="mt-6 h-16 w-2/3" />
                <Skeleton className="ml-auto h-12 w-1/2" />
            </div>
        );
    }

    return (
        <>
            <header className="flex flex-col gap-3 border-b border-zinc-100 px-5 py-3">
                <div className="flex flex-wrap items-start gap-3">
                    <div className="min-w-0 flex-1">
                        <p className="truncate font-medium text-zinc-900">{contact_title(conversation)}</p>
                        <p className="text-sm text-zinc-500">
                            {format_wa_id(conversation.contact_wa_id)}
                            {conversation.contact_name &&
                                conversation.customer &&
                                conversation.contact_name !== conversation.customer.label &&
                                ` · ${conversation.contact_name}`}
                        </p>
                    </div>
                    <select
                        value={conversation.status}
                        disabled={is_saving}
                        onChange={(event) => void change({ status: event.target.value })}
                        aria-label="Estado de la conversación"
                        className="rounded-md border border-zinc-300 bg-white px-2 py-1 text-sm"
                    >
                        {Object.entries(conversation_status_labels).map(([value, label]) => (
                            <option key={value} value={value}>
                                {label}
                            </option>
                        ))}
                    </select>
                    {can_manage ? (
                        <AssigneeChooser
                            value={conversation.assignee?.id ?? null}
                            disabled={is_saving}
                            on_change={(assigned_user_id) => void change({ assigned_user_id })}
                        />
                    ) : conversation.assignee ? (
                        <span className="self-center text-sm text-zinc-500">{conversation.assignee.name}</span>
                    ) : (
                        <Button
                            size="sm"
                            variant="secondary"
                            disabled={is_saving}
                            onClick={() => void change({ assigned_user_id: user_id })}
                        >
                            Tomar conversación
                        </Button>
                    )}
                </div>

                <div className="flex flex-wrap gap-x-6 gap-y-2 text-sm">
                    <LinkField
                        label="Cliente"
                        linked={conversation.customer}
                        href={(id) => `/panel/clientes/${id}`}
                        disabled={is_saving}
                        on_change={(customer_id) => void change({ customer_id })}
                        search={(term) =>
                            request_json<Paginated<CustomerListItem>>('GET', '/panel/api/customers', {
                                params: { search: term, per_page: 5 },
                            }).then((found) =>
                                found.data.map((customer) => ({
                                    id: customer.id,
                                    label: customer.name || 'Sin nombre',
                                    detail: customer.phone ?? customer.masked_document,
                                })),
                            )
                        }
                    />
                    {!conversation.customer && !is_registering && (
                        <button
                            type="button"
                            disabled={is_saving}
                            onClick={() => set_is_registering(true)}
                            className="text-zinc-500 hover:text-zinc-900"
                        >
                            + Registrar como cliente
                        </button>
                    )}
                    {can_view_orders && (
                        <LinkField
                            label="Pedido"
                            linked={conversation.order}
                            href={(id) => `/panel/pedidos/${id}`}
                            disabled={is_saving}
                            on_change={(order_id) => void change({ order_id })}
                            search={(term) =>
                                request_json<Paginated<OrderListItem>>('GET', '/panel/api/orders', {
                                    params: { search: term, per_page: 5 },
                                }).then((found) =>
                                    found.data.map((order) => ({
                                        id: order.id,
                                        label: order.order_number,
                                        detail: order.billing_name,
                                    })),
                                )
                            }
                        />
                    )}
                    <LinkField
                        label="Oportunidad"
                        linked={conversation.opportunity}
                        disabled={is_saving}
                        on_change={(opportunity_id) => void change({ opportunity_id })}
                        search={(term) =>
                            request_json<Paginated<Opportunity>>('GET', '/panel/api/opportunities', {
                                params: { search: term, customer_id: conversation.customer?.id, per_page: 5 },
                            }).then((found) =>
                                found.data.map((opportunity) => ({
                                    id: opportunity.id,
                                    label: opportunity.title,
                                    detail: opportunity.customer.name,
                                })),
                            )
                        }
                    />
                </div>
                {update_error && <p className="text-sm text-red-600">{update_error}</p>}
                {is_registering && !conversation.customer && (
                    <ContactCustomerForm
                        conversation={conversation}
                        url={`${url}/customer`}
                        on_cancel={() => set_is_registering(false)}
                        on_created={(linked) => {
                            set_is_registering(false);
                            replace(linked);
                            on_changed();
                        }}
                    />
                )}
            </header>

            <MessageList messages={messages} />

            <Composer
                conversation={conversation}
                url={url}
                on_sent={(message) => {
                    messages.append(message);
                    refresh_conversation();
                    on_changed();
                }}
            />
        </>
    );
}

interface ContactCustomerFormProps {
    conversation: Conversation;
    url: string;
    on_cancel: () => void;
    on_created: (conversation: Conversation) => void;
}

/** Registers the contact as a customer with their WhatsApp number, linked to this conversation. */
function ContactCustomerForm({ conversation, url, on_cancel, on_created }: ContactCustomerFormProps) {
    const [document_type, set_document_type] = useState<DocumentType>('dni');
    const { errors, form_error, is_saving, submit } = useSubmit();
    const is_company = document_type === 'ruc';
    const [first_name = '', ...last_names] = (conversation.contact_name ?? '').trim().split(/\s+/);

    const save = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const data = new FormData(event.currentTarget);
        const text = (name: string) => form_text(data, name);

        void submit(async () => {
            on_created(
                await request_json<Conversation>('POST', url, {
                    body: {
                        document_type,
                        document_number: text('document_number'),
                        first_name: is_company ? null : text('first_name'),
                        last_name: is_company ? null : text('last_name'),
                        business_name: is_company ? text('business_name') : null,
                        email: text('email'),
                    },
                }),
            );
        }, 'No se pudo registrar el cliente.');
    };

    return (
        <form onSubmit={save} className="grid gap-3 rounded-lg border border-zinc-200 bg-zinc-50 p-4 sm:grid-cols-3">
            <p className="text-sm text-zinc-600 sm:col-span-3">
                Se registrará con el WhatsApp {format_wa_id(conversation.contact_wa_id)} y quedará vinculado a esta
                conversación.
            </p>
            <Field label="Tipo de documento" error={first_error(errors, 'document_type')}>
                <select
                    value={document_type}
                    onChange={(event) => set_document_type(event.target.value as DocumentType)}
                    className={input_class}
                >
                    {Object.entries(document_labels).map(([value, label]) => (
                        <option key={value} value={value}>
                            {label}
                        </option>
                    ))}
                </select>
            </Field>
            <TextField name="document_number" label="Número" error={first_error(errors, 'document_number')} />
            {is_company ? (
                <TextField name="business_name" label="Razón social" error={first_error(errors, 'business_name')} />
            ) : (
                <>
                    <TextField
                        name="first_name"
                        label="Nombres"
                        default_value={first_name}
                        error={first_error(errors, 'first_name')}
                    />
                    <TextField
                        name="last_name"
                        label="Apellidos"
                        default_value={last_names.join(' ')}
                        error={first_error(errors, 'last_name')}
                    />
                </>
            )}
            <TextField name="email" label="Correo (opcional)" type="email" error={first_error(errors, 'email')} />
            <div className="flex items-center justify-end gap-2 sm:col-span-3">
                {form_error && <p className="mr-auto text-sm text-red-600">{form_error}</p>}
                <Button variant="ghost" onClick={on_cancel}>
                    Cancelar
                </Button>
                <Button type="submit" disabled={is_saving}>
                    {is_saving ? 'Guardando…' : 'Registrar cliente'}
                </Button>
            </div>
        </form>
    );
}

function AssigneeChooser({
    value,
    disabled,
    on_change,
}: {
    value: number | null;
    disabled: boolean;
    on_change: (user_id: number | null) => void;
}) {
    const { data: members } = useJsonResource<UserSummary[]>('/panel/api/crm/assignees');

    return (
        <select
            value={value ?? ''}
            disabled={disabled || !members}
            onChange={(event) => on_change(event.target.value ? Number(event.target.value) : null)}
            aria-label="Responsable"
            className="rounded-md border border-zinc-300 bg-white px-2 py-1 text-sm"
        >
            <option value="">Sin asignar</option>
            {members?.map((member) => (
                <option key={member.id} value={member.id}>
                    {member.name}
                </option>
            ))}
        </select>
    );
}

interface LinkOption {
    id: number;
    label: string;
    detail: string;
}

interface LinkFieldProps {
    label: string;
    linked: { id: number; label: string } | null;
    href?: (id: number) => string;
    disabled: boolean;
    on_change: (id: number | null) => void;
    search: (term: string) => Promise<LinkOption[]>;
}

/** A record the conversation is about: shown as a link, or picked by searching. */
function LinkField({ label, linked, href, disabled, on_change, search }: LinkFieldProps) {
    const [is_picking, set_is_picking] = useState(false);
    const [term, set_term] = useState('');
    const [options, set_options] = useState<LinkOption[] | null>(null);
    const debounced_term = useDebouncedValue(term);
    const search_ref = useRef(search);
    search_ref.current = search;

    useEffect(() => {
        if (!is_picking) return;
        let is_current = true;
        set_options(null);
        search_ref
            .current(debounced_term)
            .then((found) => is_current && set_options(found))
            .catch(() => is_current && set_options([]));
        return () => {
            is_current = false;
        };
    }, [is_picking, debounced_term]);

    if (linked) {
        return (
            <span className="flex items-center gap-2">
                <span className="text-zinc-500">{label}:</span>
                {href ? (
                    <Link href={href(linked.id)} className="font-medium text-zinc-900 hover:underline">
                        {linked.label}
                    </Link>
                ) : (
                    <span className="font-medium text-zinc-900">{linked.label}</span>
                )}
                <button
                    type="button"
                    disabled={disabled}
                    onClick={() => on_change(null)}
                    className="text-xs text-zinc-500 hover:text-zinc-900"
                >
                    Quitar
                </button>
            </span>
        );
    }

    if (!is_picking) {
        return (
            <button
                type="button"
                disabled={disabled}
                onClick={() => set_is_picking(true)}
                className="text-zinc-500 hover:text-zinc-900"
            >
                + Vincular {label.toLowerCase()}
            </button>
        );
    }

    return (
        <div className="relative">
            <input
                type="search"
                autoFocus
                value={term}
                onChange={(event) => set_term(event.target.value)}
                onKeyDown={(event) => event.key === 'Escape' && set_is_picking(false)}
                placeholder={`Buscar ${label.toLowerCase()}`}
                aria-label={`Buscar ${label.toLowerCase()}`}
                className="w-56 rounded-md border border-zinc-300 px-2 py-1 text-sm"
            />
            <div className="absolute z-10 mt-1 w-72 rounded-md border border-zinc-200 bg-white shadow-lg">
                {options === null ? (
                    <p className="px-3 py-2 text-sm text-zinc-500">Buscando…</p>
                ) : options.length === 0 ? (
                    <p className="px-3 py-2 text-sm text-zinc-500">Sin resultados.</p>
                ) : (
                    options.map((option) => (
                        <button
                            key={option.id}
                            type="button"
                            onClick={() => {
                                set_is_picking(false);
                                on_change(option.id);
                            }}
                            className="block w-full px-3 py-2 text-left text-sm hover:bg-zinc-50"
                        >
                            <span className="block font-medium text-zinc-900">{option.label}</span>
                            <span className="block text-xs text-zinc-500">{option.detail}</span>
                        </button>
                    ))
                )}
                <button
                    type="button"
                    onClick={() => set_is_picking(false)}
                    className="block w-full border-t border-zinc-100 px-3 py-1.5 text-left text-xs text-zinc-500 hover:text-zinc-900"
                >
                    Cancelar
                </button>
            </div>
        </div>
    );
}

interface Messages {
    list: Message[] | null;
    has_more: boolean;
    error: string | null;
    is_loading_older: boolean;
    load_older: () => void;
    append: (message: Message) => void;
}

/** The conversation's latest messages, refreshed while the tab is visible, plus older ones on demand. */
function useMessages(url: string, on_new_inbound: () => void): Messages {
    const [list, set_list] = useState<Message[] | null>(null);
    const [has_more, set_has_more] = useState(false);
    const [error, set_error] = useState<string | null>(null);
    const [is_loading_older, set_is_loading_older] = useState(false);
    const last_inbound_ref = useRef(0);
    const on_new_inbound_ref = useRef(on_new_inbound);
    on_new_inbound_ref.current = on_new_inbound;

    useEffect(() => {
        const controller = new AbortController();
        let is_first = true;

        const fetch_latest = () => {
            request_json<MessagePage>('GET', `${url}/messages`, { signal: controller.signal })
                .then((page) => {
                    const oldest = page.data[0]?.id ?? Number.POSITIVE_INFINITY;
                    set_list((current) => [...(current ?? []).filter((message) => message.id < oldest), ...page.data]);
                    if (is_first) set_has_more(page.has_more);
                    is_first = false;
                    set_error(null);

                    const newest_inbound = Math.max(
                        0,
                        ...page.data.filter((message) => message.direction === 'inbound').map((message) => message.id),
                    );
                    if (newest_inbound > last_inbound_ref.current) {
                        last_inbound_ref.current = newest_inbound;
                        on_new_inbound_ref.current();
                    }
                })
                .catch((caught: unknown) => {
                    if (controller.signal.aborted || !is_first) return;
                    set_error(caught instanceof HttpError ? caught.message : 'No se pudieron cargar los mensajes.');
                });
        };

        fetch_latest();
        const timer = window.setInterval(() => {
            if (document.visibilityState === 'visible') fetch_latest();
        }, MESSAGES_REFRESH_MS);

        return () => {
            window.clearInterval(timer);
            controller.abort();
        };
    }, [url]);

    const load_older = () => {
        const oldest = list?.[0]?.id;
        if (!oldest || is_loading_older) return;
        set_is_loading_older(true);
        request_json<MessagePage>('GET', `${url}/messages`, { params: { before_id: oldest } })
            .then((page) => {
                set_list((current) => [...page.data, ...(current ?? [])]);
                set_has_more(page.has_more);
            })
            .catch(() => undefined)
            .finally(() => set_is_loading_older(false));
    };

    const append = (message: Message) =>
        set_list((current) => [...(current ?? []).filter((known) => known.id !== message.id), message]);

    return { list, has_more, error, is_loading_older, load_older, append };
}

function MessageList({ messages }: { messages: Messages }) {
    const end_ref = useRef<HTMLDivElement>(null);
    const container_ref = useRef<HTMLDivElement>(null);
    const newest_id = messages.list?.at(-1)?.id;

    // Follows new messages, unless the user scrolled up to read the history.
    useEffect(() => {
        const container = container_ref.current;
        if (!container) return;
        const is_near_bottom = container.scrollHeight - container.scrollTop - container.clientHeight < 160;
        if (is_near_bottom || container.scrollTop === 0) end_ref.current?.scrollIntoView({ block: 'end' });
    }, [newest_id]);

    return (
        <div ref={container_ref} className="min-h-0 flex-1 overflow-y-auto bg-zinc-50 px-5 py-4">
            {messages.error ? (
                <p className="text-sm text-red-600">{messages.error}</p>
            ) : messages.list === null ? (
                <div className="flex flex-col gap-3" aria-hidden="true">
                    <Skeleton className="h-12 w-2/3" />
                    <Skeleton className="ml-auto h-10 w-1/2" />
                    <Skeleton className="h-12 w-3/5" />
                </div>
            ) : (
                <ol className="flex flex-col gap-2">
                    {messages.has_more && (
                        <li className="text-center">
                            <Button
                                size="sm"
                                variant="ghost"
                                disabled={messages.is_loading_older}
                                onClick={messages.load_older}
                            >
                                {messages.is_loading_older ? 'Cargando…' : 'Ver mensajes anteriores'}
                            </Button>
                        </li>
                    )}
                    {messages.list.map((message) => (
                        <MessageBubble key={message.id} message={message} />
                    ))}
                </ol>
            )}
            <div ref={end_ref} />
        </div>
    );
}

function MessageBubble({ message }: { message: Message }) {
    const is_outbound = message.direction === 'outbound';
    const is_failed = message.delivery_status === 'failed';

    return (
        <li className={`flex flex-col ${is_outbound ? 'items-end' : 'items-start'}`}>
            <div
                className={`max-w-[80%] rounded-lg px-3 py-2 text-sm whitespace-pre-wrap shadow-sm ${
                    is_outbound
                        ? is_failed
                            ? 'border border-red-200 bg-red-50 text-zinc-900'
                            : 'bg-emerald-50 text-zinc-900'
                        : 'border border-zinc-200 bg-white text-zinc-900'
                }`}
            >
                {message.media ? (
                    <MessageMediaView message={message} media={message.media} />
                ) : (
                    message.message_type !== 'text' && (
                        <span className="block text-xs font-medium text-zinc-500">
                            [{message.type_label}] · se ve en el teléfono
                        </span>
                    )
                )}
                {message.body}
            </div>
            <p className="mt-0.5 text-xs text-zinc-500">
                <time dateTime={message.sent_at} title={format_date_time(message.sent_at)}>
                    {format_message_time(message.sent_at)}
                </time>
                {is_outbound && message.author && ` · ${message.author.name}`}
                {is_outbound && ` · ${message_status_labels[message.delivery_status]}`}
            </p>
            {is_failed && message.error_message && (
                <p className="max-w-[80%] text-xs text-red-600">{message.error_message}</p>
            )}
        </li>
    );
}

/** The photo, audio, video or document of a message, once the store has its copy. */
function MessageMediaView({ message, media }: { message: Message; media: MessageMedia }) {
    if (media.status !== 'ready' || !media.url) {
        return (
            <span className="block text-xs font-medium text-zinc-500">
                [{message.type_label}] ·{' '}
                {media.status === 'pending'
                    ? 'descargando…'
                    : `no se pudo descargar${media.error ? ` (${media.error.replace(/\.+$/, '')})` : ''}. Se ve en el teléfono.`}
            </span>
        );
    }

    switch (message.message_type) {
        case 'image':
        case 'sticker':
            return (
                <a href={media.url} target="_blank" rel="noreferrer" className="mb-1 block">
                    <img
                        src={media.url}
                        alt={message.body ?? message.type_label}
                        loading="lazy"
                        className={`rounded-md object-contain ${message.message_type === 'sticker' ? 'max-h-32' : 'max-h-72'}`}
                    />
                </a>
            );
        case 'audio':
            return <audio controls preload="none" src={media.url} className="mb-1 w-64 max-w-full" />;
        case 'video':
            return <video controls preload="metadata" src={media.url} className="mb-1 max-h-72 rounded-md" />;
        default:
            return (
                <a
                    href={media.url}
                    target="_blank"
                    rel="noreferrer"
                    className="mb-1 flex items-center gap-2 rounded-md border border-zinc-200 bg-zinc-50 px-3 py-2 font-medium text-zinc-800 hover:bg-zinc-100"
                >
                    <span aria-hidden="true" className="text-xs text-zinc-500">
                        {message.type_label}
                    </span>
                    <span className="truncate">{media.filename ?? 'Abrir archivo'}</span>
                </a>
            );
    }
}

function Composer({
    conversation,
    url,
    on_sent,
}: {
    conversation: Conversation;
    url: string;
    on_sent: (message: Message) => void;
}) {
    const [body, set_body] = useState('');
    const { errors, form_error, is_saving, submit } = useSubmit();
    const error = form_error ?? errors.body?.[0];

    const send = (event?: FormEvent) => {
        event?.preventDefault();
        if (is_saving || body.trim() === '') return;

        void submit(async () => {
            on_sent(await request_json<Message>('POST', `${url}/messages`, { body: { body } }));
            set_body('');
        }, 'No se pudo enviar el mensaje.');
    };

    // Enter sends, Shift+Enter starts a new line.
    const on_key_down = (event: KeyboardEvent<HTMLTextAreaElement>) => {
        if (event.key === 'Enter' && !event.shiftKey && !event.nativeEvent.isComposing) {
            event.preventDefault();
            send();
        }
    };

    if (!conversation.can_reply) {
        return (
            <p className="border-t border-zinc-100 px-5 py-3 text-sm text-zinc-600">
                Pasaron más de 24 horas desde el último mensaje del cliente. WhatsApp solo permite responder con
                plantillas aprobadas, que aún no están disponibles: podrás escribir cuando el cliente vuelva a hacerlo.
            </p>
        );
    }

    return (
        <form onSubmit={send} className="flex flex-col gap-1 border-t border-zinc-100 px-5 py-3">
            <div className="flex items-end gap-2">
                <textarea
                    value={body}
                    onChange={(event) => set_body(event.target.value)}
                    onKeyDown={on_key_down}
                    rows={2}
                    maxLength={4096}
                    placeholder="Escribe una respuesta"
                    aria-label="Mensaje"
                    aria-invalid={error ? true : undefined}
                    className={`${input_class} min-w-0 flex-1 resize-none`}
                />
                <Button type="submit" disabled={is_saving || body.trim() === ''}>
                    {is_saving ? 'Enviando…' : 'Enviar'}
                </Button>
            </div>
            {error ? (
                <p className="text-sm text-red-600">{error}</p>
            ) : (
                conversation.reply_window_ends_at && (
                    <p className="text-xs text-zinc-500">
                        Puedes responder hasta el {format_date_time(conversation.reply_window_ends_at)}
                    </p>
                )
            )}
        </form>
    );
}
