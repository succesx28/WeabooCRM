import { Link, router } from '@inertiajs/react';
import { type FormEvent, type ReactNode, useState } from 'react';

import { ActivityFeed } from '@/components/crm/ActivityFeed';
import { AssigneeSelect, assignee_value } from '@/components/crm/AssigneeSelect';
import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { ErrorState } from '@/components/ui/ErrorState';
import { Field, TextField, input_class } from '@/components/ui/Field';
import { Skeleton } from '@/components/ui/Skeleton';
import { useJsonResource } from '@/hooks/useJsonResource';
import { useSubmit } from '@/hooks/useSubmit';
import { RelatedTasks } from '@/components/tasks/Tasks';
import PanelLayout from '@/layouts/PanelLayout';
import { document_labels, lead_status_labels, lead_status_tones, source_labels } from '@/lib/crm';
import { format_date_time } from '@/lib/format';
import { first_error, form_text, request_json } from '@/lib/http';
import type { DocumentType, Lead, LeadStatus } from '@/types/crm';

interface Props {
    lead_id: number;
    lead_title: string;
    can_manage: boolean;
}

const editable_statuses: LeadStatus[] = ['new', 'contacted', 'qualified', 'discarded'];

export default function LeadShow({ lead_id, lead_title, can_manage }: Props) {
    const url = `/panel/api/leads/${lead_id}`;
    const { data: lead, error, reload, replace } = useJsonResource<Lead>(url);

    return (
        <PanelLayout
            title={lead?.title ?? lead_title}
            actions={
                <Link href="/panel/prospectos" className="text-sm text-zinc-600 hover:text-zinc-900">
                    ← Prospectos
                </Link>
            }
        >
            {error ? (
                <ErrorState message={error} on_retry={reload} />
            ) : !lead ? (
                <div aria-busy="true" aria-label="Cargando" className="grid gap-6 lg:grid-cols-[1fr_340px]">
                    <Skeleton className="h-96 rounded-xl" />
                    <Skeleton className="h-64 rounded-xl" />
                </div>
            ) : (
                <div className="grid gap-6 lg:grid-cols-[1fr_340px]">
                    <div className="flex flex-col gap-6">
                        <LeadForm key={lead.id} lead={lead} url={url} can_manage={can_manage} on_saved={replace} />
                        <Card title="Tareas">
                            <RelatedTasks
                                related={{ type: 'lead', id: lead.id }}
                                empty_text="No hay tareas sobre este prospecto."
                            />
                        </Card>
                        <Card title="Actividades">
                            <ActivityFeed url={`${url}/activities`} />
                        </Card>
                    </div>
                    <div className="flex flex-col gap-6">
                        <Card title="Estado">
                            <div className="flex flex-wrap gap-2">
                                <Badge label={lead_status_labels[lead.status]} tone={lead_status_tones[lead.status]} />
                                <Badge label={source_labels[lead.source]} tone="bg-zinc-100 text-zinc-600" />
                            </div>
                            <p className="mt-3 text-xs text-zinc-500">
                                Registrado: {format_date_time(lead.created_at)}
                            </p>
                        </Card>
                        {lead.status === 'converted' && lead.customer_id ? (
                            <Card title="Cliente">
                                <p className="text-sm text-zinc-600">
                                    Convertido: {lead.converted_at ? format_date_time(lead.converted_at) : '—'}
                                </p>
                                <Link
                                    href={`/panel/clientes/${lead.customer_id}`}
                                    className="mt-3 inline-block text-sm font-medium underline"
                                >
                                    Ver ficha del cliente
                                </Link>
                            </Card>
                        ) : lead.status !== 'discarded' ? (
                            <ConvertForm lead={lead} url={`${url}/conversion`} />
                        ) : null}
                    </div>
                </div>
            )}
        </PanelLayout>
    );
}

function Card({ title, children }: { title: string; children: ReactNode }) {
    return (
        <section className="rounded-xl border border-zinc-200 bg-white p-5">
            <h2 className="mb-3 text-sm font-semibold text-zinc-900">{title}</h2>
            {children}
        </section>
    );
}

interface LeadFormProps {
    lead: Lead;
    url: string;
    can_manage: boolean;
    on_saved: (lead: Lead) => void;
}

function LeadForm({ lead, url, can_manage, on_saved }: LeadFormProps) {
    const { errors, form_error, is_saving, submit } = useSubmit();
    const [saved, set_saved] = useState(false);
    const is_converted = lead.status === 'converted';

    const save = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const data = new FormData(event.currentTarget);
        const text = (name: string) => form_text(data, name);
        set_saved(false);

        void submit(async () => {
            on_saved(
                await request_json<Lead>('PATCH', url, {
                    body: {
                        title: text('title'),
                        ...(is_converted
                            ? {}
                            : {
                                  contact_name: text('contact_name'),
                                  status: data.get('status'),
                              }),
                        company_name: text('company_name'),
                        phone: text('phone'),
                        email: text('email'),
                        estimated_value: text('estimated_value'),
                        next_follow_up_on: text('next_follow_up_on'),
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
            <TextField
                name="title"
                label="¿Qué busca?"
                default_value={lead.title}
                error={first_error(errors, 'title')}
                className="sm:col-span-2"
            />
            {!is_converted && (
                <>
                    <TextField
                        name="contact_name"
                        label="Nombre del contacto"
                        default_value={lead.contact_name}
                        error={first_error(errors, 'contact_name')}
                    />
                    <Field label="Estado" error={first_error(errors, 'status')}>
                        <select name="status" defaultValue={lead.status} className={input_class}>
                            {editable_statuses.map((status) => (
                                <option key={status} value={status}>
                                    {lead_status_labels[status]}
                                </option>
                            ))}
                        </select>
                    </Field>
                </>
            )}
            <TextField
                name="phone"
                label="Teléfono / WhatsApp"
                type="tel"
                default_value={lead.phone}
                error={first_error(errors, 'phone')}
            />
            <TextField
                name="email"
                label="Correo"
                type="email"
                default_value={lead.email}
                error={first_error(errors, 'email')}
            />
            <TextField
                name="company_name"
                label="Empresa"
                default_value={lead.company_name}
                error={first_error(errors, 'company_name')}
            />
            <TextField
                name="estimated_value"
                label="Valor estimado (S/)"
                type="number"
                step="0.01"
                min="0"
                default_value={lead.estimated_value}
                error={first_error(errors, 'estimated_value')}
            />
            <TextField
                name="next_follow_up_on"
                label="Próximo seguimiento"
                type="date"
                default_value={lead.next_follow_up_on}
                error={first_error(errors, 'next_follow_up_on')}
            />
            {can_manage && (
                <AssigneeSelect default_value={lead.assignee?.id} error={first_error(errors, 'assigned_user_id')} />
            )}
            <Field label="Notas" error={first_error(errors, 'notes')} className="sm:col-span-2">
                <textarea
                    name="notes"
                    rows={3}
                    maxLength={2000}
                    defaultValue={lead.notes ?? ''}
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

function ConvertForm({ lead, url }: { lead: Lead; url: string }) {
    const [document_type, set_document_type] = useState<DocumentType>(lead.document_type ?? 'dni');
    const [create_opportunity, set_create_opportunity] = useState(true);
    const { errors, form_error, is_saving, submit } = useSubmit();
    const is_company = document_type === 'ruc';
    const [first_name, ...rest] = lead.contact_name.split(' ');

    const convert = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const data = new FormData(event.currentTarget);
        const text = (name: string) => form_text(data, name);

        void submit(async () => {
            const result = await request_json<{ customer_id: number }>('POST', url, {
                body: {
                    document_type,
                    document_number: text('document_number'),
                    first_name: is_company ? null : text('first_name'),
                    last_name: is_company ? null : text('last_name'),
                    business_name: is_company ? text('business_name') : null,
                    create_opportunity,
                    opportunity_title: create_opportunity ? text('opportunity_title') : null,
                    opportunity_amount: create_opportunity ? text('opportunity_amount') : null,
                },
            });
            router.visit(`/panel/clientes/${result.customer_id}`);
        }, 'No se pudo convertir el prospecto.');
    };

    return (
        <form onSubmit={convert} className="flex flex-col gap-3 rounded-xl border border-emerald-200 bg-white p-5">
            <h2 className="text-sm font-semibold text-zinc-900">Convertir en cliente</h2>
            <p className="text-xs text-zinc-500">
                Si el documento ya es de un cliente, se vincula a él sin cambiar sus datos.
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
            <TextField
                name="document_number"
                label="Número"
                default_value={lead.document_number}
                error={first_error(errors, 'document_number')}
            />
            {is_company ? (
                <TextField
                    name="business_name"
                    label="Razón social"
                    default_value={lead.company_name}
                    error={first_error(errors, 'business_name')}
                />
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
                        default_value={rest.join(' ')}
                        error={first_error(errors, 'last_name')}
                    />
                </>
            )}
            <label className="flex items-center gap-2 text-sm text-zinc-700">
                <input
                    type="checkbox"
                    checked={create_opportunity}
                    onChange={(event) => set_create_opportunity(event.target.checked)}
                    className="rounded border-zinc-300"
                />
                Crear una oportunidad de venta
            </label>
            {create_opportunity && (
                <>
                    <TextField
                        name="opportunity_title"
                        label="Oportunidad"
                        default_value={lead.title}
                        error={first_error(errors, 'opportunity_title')}
                    />
                    <TextField
                        name="opportunity_amount"
                        label="Monto estimado (S/)"
                        type="number"
                        step="0.01"
                        min="0"
                        default_value={lead.estimated_value}
                        error={first_error(errors, 'opportunity_amount')}
                    />
                </>
            )}
            {(first_error(errors, 'status') ?? form_error) && (
                <p role="alert" className="text-sm text-red-600">
                    {first_error(errors, 'status') ?? form_error}
                </p>
            )}
            <Button type="submit" disabled={is_saving}>
                {is_saving ? 'Convirtiendo…' : 'Convertir en cliente'}
            </Button>
        </form>
    );
}
