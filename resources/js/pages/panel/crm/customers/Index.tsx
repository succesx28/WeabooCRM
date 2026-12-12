import { Link, router } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

import { AssigneeSelect, SellerFilter, assignee_value } from '@/components/crm/AssigneeSelect';
import { Button } from '@/components/ui/Button';
import { EmptyState } from '@/components/ui/EmptyState';
import { ErrorState } from '@/components/ui/ErrorState';
import { Field, TextField, input_class } from '@/components/ui/Field';
import { Pagination } from '@/components/ui/Pagination';
import { TableSkeleton } from '@/components/ui/Skeleton';
import { useDebouncedValue } from '@/hooks/useDebouncedValue';
import { usePaginatedResource } from '@/hooks/usePaginatedResource';
import { useSubmit } from '@/hooks/useSubmit';
import PanelLayout from '@/layouts/PanelLayout';
import { document_labels, selectable_sources, source_labels } from '@/lib/crm';
import { format_date_time, format_money } from '@/lib/format';
import { first_error, form_text, request_json } from '@/lib/http';
import type { ContactSource, CustomerDetail, CustomerListItem, DocumentType } from '@/types/crm';

const COLUMNS = 6;

interface Props {
    can_manage: boolean;
}

export default function CustomersIndex({ can_manage }: Props) {
    const [search, set_search] = useState('');
    const [source, set_source] = useState<ContactSource | ''>('');
    const [assigned_user_id, set_assigned_user_id] = useState('');
    const [page_number, set_page_number] = useState(1);
    const [is_creating, set_is_creating] = useState(false);
    const debounced_search = useDebouncedValue(search);

    const { page, is_loading, error, reload } = usePaginatedResource<CustomerListItem>('/panel/api/customers', {
        search: debounced_search,
        source,
        assigned_user_id,
        page: page_number,
        per_page: 20,
    });

    const change_filter = (apply: () => void) => {
        apply();
        set_page_number(1);
    };

    return (
        <PanelLayout
            title="Clientes"
            actions={!is_creating && <Button onClick={() => set_is_creating(true)}>Nuevo cliente</Button>}
        >
            {is_creating && <NewCustomerForm can_manage={can_manage} on_cancel={() => set_is_creating(false)} />}

            <section className="overflow-hidden rounded-xl border border-zinc-200 bg-white">
                <div className="flex flex-wrap items-center gap-3 border-b border-zinc-100 p-4">
                    <input
                        type="search"
                        value={search}
                        onChange={(event) => change_filter(() => set_search(event.target.value))}
                        placeholder="Nombre, documento, teléfono o correo"
                        aria-label="Buscar clientes"
                        className="w-full max-w-xs rounded-md border border-zinc-300 px-3 py-1.5 text-sm"
                    />
                    <select
                        value={source}
                        onChange={(event) => change_filter(() => set_source(event.target.value as ContactSource | ''))}
                        aria-label="Filtrar por origen"
                        className="rounded-md border border-zinc-300 bg-white px-2 py-1.5 text-sm"
                    >
                        <option value="">Todos los orígenes</option>
                        {Object.entries(source_labels).map(([value, label]) => (
                            <option key={value} value={value}>
                                {label}
                            </option>
                        ))}
                    </select>
                    {can_manage && (
                        <SellerFilter
                            value={assigned_user_id}
                            on_change={(value) => change_filter(() => set_assigned_user_id(value))}
                        />
                    )}
                </div>

                {error ? (
                    <ErrorState message={error} on_retry={reload} />
                ) : (
                    <div className="overflow-x-auto">
                        <table className="w-full text-left text-sm">
                            <thead className="bg-zinc-50 text-xs text-zinc-500 uppercase">
                                <tr>
                                    <th className="px-4 py-2.5 font-medium">Cliente</th>
                                    <th className="px-4 py-2.5 font-medium">Contacto</th>
                                    <th className="px-4 py-2.5 font-medium">Origen</th>
                                    <th className="px-4 py-2.5 font-medium">Vendedor</th>
                                    <th className="px-4 py-2.5 font-medium">Última actividad</th>
                                    <th className="px-4 py-2.5 text-right font-medium">Compras pagadas</th>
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
                                                    title="No hay clientes que coincidan"
                                                    description="Los compradores de la tienda y los prospectos convertidos aparecerán aquí."
                                                />
                                            </td>
                                        </tr>
                                    )}
                                    {page?.data.map((customer) => (
                                        <CustomerRow key={customer.id} customer={customer} />
                                    ))}
                                </tbody>
                            )}
                        </table>
                    </div>
                )}

                {page && !error && <Pagination page={page} is_loading={is_loading} on_change={set_page_number} />}
            </section>
        </PanelLayout>
    );
}

function CustomerRow({ customer }: { customer: CustomerListItem }) {
    return (
        <tr className="border-t border-zinc-100 hover:bg-zinc-50/60">
            <td className="px-4 py-3">
                <Link href={`/panel/clientes/${customer.id}`} className="font-medium text-zinc-900 hover:underline">
                    {customer.name || 'Sin nombre'}
                </Link>
                <span className="block text-xs text-zinc-500">
                    {document_labels[customer.document_type]} {customer.masked_document}
                </span>
            </td>
            <td className="px-4 py-3 text-zinc-600">
                {customer.phone ?? '—'}
                {customer.email && <span className="block text-xs text-zinc-500">{customer.email}</span>}
            </td>
            <td className="px-4 py-3 text-zinc-600">{source_labels[customer.source]}</td>
            <td className="px-4 py-3 text-zinc-600">{customer.assignee?.name ?? 'Sin asignar'}</td>
            <td className="px-4 py-3 text-zinc-600">
                {customer.last_activity_at ? format_date_time(customer.last_activity_at) : '—'}
            </td>
            <td className="px-4 py-3 text-right tabular-nums">
                {format_money(customer.total_purchased)}
                <span className="block text-xs text-zinc-500">
                    {customer.paid_orders_count} {customer.paid_orders_count === 1 ? 'pedido' : 'pedidos'}
                </span>
            </td>
        </tr>
    );
}

function NewCustomerForm({ can_manage, on_cancel }: { can_manage: boolean; on_cancel: () => void }) {
    const [document_type, set_document_type] = useState<DocumentType>('dni');
    const { errors, form_error, is_saving, submit } = useSubmit();
    const is_company = document_type === 'ruc';

    const save = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const data = new FormData(event.currentTarget);
        const text = (name: string) => form_text(data, name);

        void submit(async () => {
            const customer = await request_json<CustomerDetail>('POST', '/panel/api/customers', {
                body: {
                    document_type,
                    document_number: text('document_number'),
                    first_name: is_company ? null : text('first_name'),
                    last_name: is_company ? null : text('last_name'),
                    business_name: is_company ? text('business_name') : null,
                    email: text('email'),
                    phone: text('phone'),
                    whatsapp_phone: text('whatsapp_phone'),
                    source: data.get('source'),
                    notes: text('notes'),
                    assigned_user_id: can_manage ? assignee_value(data) : null,
                },
            });
            router.visit(`/panel/clientes/${customer.id}`);
        }, 'No se pudo registrar el cliente.');
    };

    return (
        <form onSubmit={save} className="mb-6 grid gap-4 rounded-xl border border-zinc-200 bg-white p-5 sm:grid-cols-3">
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
                    <TextField name="first_name" label="Nombres" error={first_error(errors, 'first_name')} />
                    <TextField name="last_name" label="Apellidos" error={first_error(errors, 'last_name')} />
                </>
            )}
            <TextField name="phone" label="Teléfono" type="tel" error={first_error(errors, 'phone')} />
            <TextField
                name="whatsapp_phone"
                label="WhatsApp (si es distinto)"
                type="tel"
                error={first_error(errors, 'whatsapp_phone')}
            />
            <TextField name="email" label="Correo" type="email" error={first_error(errors, 'email')} />
            <Field label="Origen" error={first_error(errors, 'source')}>
                <select name="source" defaultValue="manual" className={input_class}>
                    {selectable_sources.map(([value, label]) => (
                        <option key={value} value={value}>
                            {label}
                        </option>
                    ))}
                </select>
            </Field>
            {can_manage && <AssigneeSelect error={first_error(errors, 'assigned_user_id')} />}
            <Field label="Notas" error={first_error(errors, 'notes')} className="sm:col-span-3">
                <textarea name="notes" rows={2} maxLength={2000} className={input_class} />
            </Field>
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
