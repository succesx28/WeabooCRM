import { Link, router } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

import { AssigneeSelect, SellerFilter, assignee_value } from '@/components/crm/AssigneeSelect';
import { Badge } from '@/components/ui/Badge';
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
import { lead_status_labels, lead_status_tones, lima_today, selectable_sources, source_labels } from '@/lib/crm';
import { format_day, format_money } from '@/lib/format';
import { first_error, form_text, request_json } from '@/lib/http';
import type { ContactSource, Lead, LeadStatus } from '@/types/crm';

const COLUMNS = 6;

interface Props {
    can_manage: boolean;
}

export default function LeadsIndex({ can_manage }: Props) {
    const [search, set_search] = useState('');
    const [status, set_status] = useState<LeadStatus | ''>('');
    const [source, set_source] = useState<ContactSource | ''>('');
    const [assigned_user_id, set_assigned_user_id] = useState('');
    const [follow_up_due, set_follow_up_due] = useState(false);
    const [page_number, set_page_number] = useState(1);
    const [is_creating, set_is_creating] = useState(false);
    const debounced_search = useDebouncedValue(search);

    const { page, is_loading, error, reload } = usePaginatedResource<Lead>('/panel/api/leads', {
        search: debounced_search,
        status,
        source,
        assigned_user_id,
        follow_up_due: follow_up_due || undefined,
        page: page_number,
        per_page: 20,
    });

    const change_filter = (apply: () => void) => {
        apply();
        set_page_number(1);
    };

    return (
        <PanelLayout
            title="Prospectos"
            actions={!is_creating && <Button onClick={() => set_is_creating(true)}>Nuevo prospecto</Button>}
        >
            {is_creating && <NewLeadForm can_manage={can_manage} on_cancel={() => set_is_creating(false)} />}

            <section className="overflow-hidden rounded-xl border border-zinc-200 bg-white">
                <div className="flex flex-wrap items-center gap-3 border-b border-zinc-100 p-4">
                    <input
                        type="search"
                        value={search}
                        onChange={(event) => change_filter(() => set_search(event.target.value))}
                        placeholder="Título, contacto, teléfono o correo"
                        aria-label="Buscar prospectos"
                        className="w-full max-w-xs rounded-md border border-zinc-300 px-3 py-1.5 text-sm"
                    />
                    <select
                        value={status}
                        onChange={(event) => change_filter(() => set_status(event.target.value as LeadStatus | ''))}
                        aria-label="Filtrar por estado"
                        className="rounded-md border border-zinc-300 bg-white px-2 py-1.5 text-sm"
                    >
                        <option value="">Todos los estados</option>
                        {Object.entries(lead_status_labels).map(([value, label]) => (
                            <option key={value} value={value}>
                                {label}
                            </option>
                        ))}
                    </select>
                    <select
                        value={source}
                        onChange={(event) => change_filter(() => set_source(event.target.value as ContactSource | ''))}
                        aria-label="Filtrar por origen"
                        className="rounded-md border border-zinc-300 bg-white px-2 py-1.5 text-sm"
                    >
                        <option value="">Todos los orígenes</option>
                        {selectable_sources.map(([value, label]) => (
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
                    <label className="flex items-center gap-2 text-sm text-zinc-700">
                        <input
                            type="checkbox"
                            checked={follow_up_due}
                            onChange={(event) => change_filter(() => set_follow_up_due(event.target.checked))}
                            className="rounded border-zinc-300"
                        />
                        Seguimientos pendientes
                    </label>
                </div>

                {error ? (
                    <ErrorState message={error} on_retry={reload} />
                ) : (
                    <div className="overflow-x-auto">
                        <table className="w-full text-left text-sm">
                            <thead className="bg-zinc-50 text-xs text-zinc-500 uppercase">
                                <tr>
                                    <th className="px-4 py-2.5 font-medium">Prospecto</th>
                                    <th className="px-4 py-2.5 font-medium">Contacto</th>
                                    <th className="px-4 py-2.5 font-medium">Origen</th>
                                    <th className="px-4 py-2.5 font-medium">Seguimiento</th>
                                    <th className="px-4 py-2.5 font-medium">Valor</th>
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
                                                    title="No hay prospectos que coincidan"
                                                    description="Registra a quien pregunte por WhatsApp, redes o en persona para darle seguimiento."
                                                />
                                            </td>
                                        </tr>
                                    )}
                                    {page?.data.map((lead) => (
                                        <LeadRow key={lead.id} lead={lead} />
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

function LeadRow({ lead }: { lead: Lead }) {
    const is_open = ['new', 'contacted', 'qualified'].includes(lead.status);
    const is_due = is_open && lead.next_follow_up_on !== null && lead.next_follow_up_on <= lima_today();

    return (
        <tr className="border-t border-zinc-100 hover:bg-zinc-50/60">
            <td className="px-4 py-3">
                <Link href={`/panel/prospectos/${lead.id}`} className="font-medium text-zinc-900 hover:underline">
                    {lead.title}
                </Link>
                <span className="block text-xs text-zinc-500">{lead.assignee?.name ?? 'Sin asignar'}</span>
            </td>
            <td className="px-4 py-3 text-zinc-600">
                {lead.contact_name}
                <span className="block text-xs text-zinc-500">{lead.phone ?? lead.email}</span>
            </td>
            <td className="px-4 py-3 text-zinc-600">{source_labels[lead.source]}</td>
            <td className={`px-4 py-3 ${is_due ? 'font-medium text-red-600' : 'text-zinc-600'}`}>
                {lead.next_follow_up_on && is_open ? format_day(lead.next_follow_up_on) : '—'}
            </td>
            <td className="px-4 py-3 tabular-nums">
                {lead.estimated_value ? format_money(lead.estimated_value) : '—'}
            </td>
            <td className="px-4 py-3">
                <Badge label={lead_status_labels[lead.status]} tone={lead_status_tones[lead.status]} />
            </td>
        </tr>
    );
}

function NewLeadForm({ can_manage, on_cancel }: { can_manage: boolean; on_cancel: () => void }) {
    const { errors, form_error, is_saving, submit } = useSubmit();

    const save = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const data = new FormData(event.currentTarget);
        const text = (name: string) => form_text(data, name);

        void submit(async () => {
            const lead = await request_json<Lead>('POST', '/panel/api/leads', {
                body: {
                    title: text('title'),
                    contact_name: text('contact_name'),
                    company_name: text('company_name'),
                    phone: text('phone'),
                    email: text('email'),
                    source: data.get('source'),
                    estimated_value: text('estimated_value'),
                    next_follow_up_on: text('next_follow_up_on'),
                    notes: text('notes'),
                    assigned_user_id: can_manage ? assignee_value(data) : null,
                },
            });
            router.visit(`/panel/prospectos/${lead.id}`);
        }, 'No se pudo registrar el prospecto.');
    };

    return (
        <form onSubmit={save} className="mb-6 grid gap-4 rounded-xl border border-zinc-200 bg-white p-5 sm:grid-cols-3">
            <TextField
                name="title"
                label="¿Qué busca?"
                placeholder="Ej.: Figuras para regalo de cumpleaños"
                error={first_error(errors, 'title')}
                className="sm:col-span-2"
            />
            <Field label="Origen" error={first_error(errors, 'source')}>
                <select name="source" defaultValue="whatsapp" className={input_class}>
                    {selectable_sources.map(([value, label]) => (
                        <option key={value} value={value}>
                            {label}
                        </option>
                    ))}
                </select>
            </Field>
            <TextField name="contact_name" label="Nombre del contacto" error={first_error(errors, 'contact_name')} />
            <TextField name="phone" label="Teléfono / WhatsApp" type="tel" error={first_error(errors, 'phone')} />
            <TextField name="email" label="Correo" type="email" error={first_error(errors, 'email')} />
            <TextField name="company_name" label="Empresa (opcional)" error={first_error(errors, 'company_name')} />
            <TextField
                name="estimated_value"
                label="Valor estimado (S/)"
                type="number"
                step="0.01"
                min="0"
                error={first_error(errors, 'estimated_value')}
            />
            <TextField
                name="next_follow_up_on"
                label="Próximo seguimiento"
                type="date"
                error={first_error(errors, 'next_follow_up_on')}
            />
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
                    {is_saving ? 'Guardando…' : 'Registrar prospecto'}
                </Button>
            </div>
        </form>
    );
}
