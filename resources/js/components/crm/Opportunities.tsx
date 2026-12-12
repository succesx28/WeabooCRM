import { Link } from '@inertiajs/react';
import { type FormEvent, useEffect, useRef, useState } from 'react';

import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { ErrorState } from '@/components/ui/ErrorState';
import { Field, TextField, input_class } from '@/components/ui/Field';
import { Skeleton } from '@/components/ui/Skeleton';
import { useDebouncedValue } from '@/hooks/useDebouncedValue';
import { usePaginatedResource } from '@/hooks/usePaginatedResource';
import { useSubmit } from '@/hooks/useSubmit';
import { stage_labels, stage_tones, stages } from '@/lib/crm';
import { format_day, format_money } from '@/lib/format';
import { HttpError, first_error, form_text, request_json } from '@/lib/http';
import type { CustomerListItem, Opportunity, OpportunityStage } from '@/types/crm';

const OPPORTUNITIES_URL = '/panel/api/opportunities';

interface OpportunityListProps {
    filters: Record<string, string | number>;
    /** Changing it reloads the list in place, keeping what's shown until the new page arrives. */
    refresh_token?: number;
    on_change?: () => void;
    compact?: boolean;
}

export function OpportunityList({ filters, refresh_token = 0, on_change, compact = false }: OpportunityListProps) {
    const { page, is_loading, error, reload } = usePaginatedResource<Opportunity>(OPPORTUNITIES_URL, {
        ...filters,
        per_page: 50,
    });
    const first_token = useRef(refresh_token);

    useEffect(() => {
        if (refresh_token !== first_token.current) reload();
    }, [refresh_token, reload]);

    if (error) return <ErrorState message={error} on_retry={reload} />;
    if (!page) {
        return (
            <div aria-busy="true" aria-label="Cargando" className="flex flex-col gap-2">
                <Skeleton className="h-20 w-full" />
                <Skeleton className="h-20 w-full" />
            </div>
        );
    }
    if (page.data.length === 0) {
        return <p className="py-3 text-center text-xs text-zinc-400">Sin oportunidades</p>;
    }

    return (
        <ul className={`flex flex-col gap-2 ${is_loading ? 'opacity-60 transition-opacity' : ''}`}>
            {page.data.map((opportunity) => (
                <OpportunityCard
                    key={opportunity.id}
                    opportunity={opportunity}
                    compact={compact}
                    on_change={on_change ?? reload}
                />
            ))}
            {page.total > page.data.length && (
                <li className="text-center text-xs text-zinc-500">
                    Mostrando {page.data.length} de {page.total}. Usa la búsqueda para encontrar el resto.
                </li>
            )}
        </ul>
    );
}

function OpportunityCard({
    opportunity,
    compact,
    on_change,
}: {
    opportunity: Opportunity;
    compact: boolean;
    on_change: () => void;
}) {
    const [is_saving, set_is_saving] = useState(false);
    const [message, set_message] = useState<string | null>(null);

    const move = async (stage: OpportunityStage) => {
        set_is_saving(true);
        set_message(null);
        try {
            await request_json('PATCH', `${OPPORTUNITIES_URL}/${opportunity.id}`, { body: { stage } });
            on_change();
        } catch (caught) {
            set_message(caught instanceof HttpError ? caught.message : 'No se pudo mover la oportunidad.');
        } finally {
            set_is_saving(false);
        }
    };

    return (
        <li className="rounded-lg border border-zinc-200 bg-white p-3 text-sm shadow-xs">
            <div className="flex items-start justify-between gap-2">
                <p className="font-medium text-zinc-900">{opportunity.title}</p>
                {!compact && <Badge label={stage_labels[opportunity.stage]} tone={stage_tones[opportunity.stage]} />}
            </div>
            <p className="mt-0.5 text-xs text-zinc-500">
                <Link href={`/panel/clientes/${opportunity.customer.id}`} className="hover:underline">
                    {opportunity.customer.name || 'Cliente'}
                </Link>
                {opportunity.assignee && ` · ${opportunity.assignee.name}`}
            </p>
            <p className="mt-2 flex items-center justify-between gap-2">
                <span className="font-semibold tabular-nums">{format_money(opportunity.estimated_amount)}</span>
                {opportunity.expected_close_date && (
                    <span className="text-xs text-zinc-500">Cierre: {format_day(opportunity.expected_close_date)}</span>
                )}
            </p>
            <select
                value={opportunity.stage}
                disabled={is_saving}
                onChange={(event) => void move(event.target.value as OpportunityStage)}
                aria-label={`Etapa de ${opportunity.title}`}
                className="mt-2 w-full rounded-md border border-zinc-300 bg-white px-2 py-1 text-xs"
            >
                {stages.map((stage) => (
                    <option key={stage} value={stage}>
                        {stage_labels[stage]}
                    </option>
                ))}
            </select>
            {message && (
                <p role="alert" className="mt-1 text-xs text-red-600">
                    {message}
                </p>
            )}
        </li>
    );
}

interface NewOpportunityFormProps {
    /** Fixed when created from a customer's page; otherwise the seller searches for one. */
    customer_id?: number;
    on_created: () => void;
    on_cancel: () => void;
}

export function NewOpportunityForm({ customer_id, on_created, on_cancel }: NewOpportunityFormProps) {
    const [picked_customer, set_picked_customer] = useState<CustomerListItem | null>(null);
    const { errors, form_error, is_saving, submit } = useSubmit();

    const save = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const data = new FormData(event.currentTarget);
        const text = (name: string) => form_text(data, name);

        void submit(async () => {
            await request_json('POST', OPPORTUNITIES_URL, {
                body: {
                    customer_id: customer_id ?? picked_customer?.id ?? null,
                    title: text('title'),
                    estimated_amount: text('estimated_amount'),
                    stage: data.get('stage'),
                    expected_close_date: text('expected_close_date'),
                    notes: text('notes'),
                },
            });
            on_created();
        }, 'No se pudo crear la oportunidad.');
    };

    return (
        <form onSubmit={save} className="mb-4 grid gap-3 rounded-lg bg-zinc-50 p-4 sm:grid-cols-2">
            {customer_id === undefined && (
                <CustomerPicker
                    picked={picked_customer}
                    on_pick={set_picked_customer}
                    error={first_error(errors, 'customer_id')}
                />
            )}
            <TextField
                name="title"
                label="Qué se vendería"
                error={first_error(errors, 'title')}
                className="sm:col-span-2"
            />
            <TextField
                name="estimated_amount"
                label="Monto estimado (S/)"
                type="number"
                step="0.01"
                min="0"
                error={first_error(errors, 'estimated_amount')}
            />
            <Field label="Etapa" error={first_error(errors, 'stage')}>
                <select name="stage" defaultValue="new" className={input_class}>
                    {stages.map((stage) => (
                        <option key={stage} value={stage}>
                            {stage_labels[stage]}
                        </option>
                    ))}
                </select>
            </Field>
            <TextField
                name="expected_close_date"
                label="Cierre esperado"
                type="date"
                error={first_error(errors, 'expected_close_date')}
            />
            <Field label="Notas" error={first_error(errors, 'notes')}>
                <input name="notes" maxLength={2000} className={input_class} />
            </Field>
            <div className="flex items-center justify-end gap-2 sm:col-span-2">
                {form_error && <p className="mr-auto text-sm text-red-600">{form_error}</p>}
                <Button variant="ghost" onClick={on_cancel}>
                    Cancelar
                </Button>
                <Button type="submit" disabled={is_saving}>
                    {is_saving ? 'Guardando…' : 'Crear oportunidad'}
                </Button>
            </div>
        </form>
    );
}

function CustomerPicker({
    picked,
    on_pick,
    error,
}: {
    picked: CustomerListItem | null;
    on_pick: (customer: CustomerListItem | null) => void;
    error?: string;
}) {
    const [search, set_search] = useState('');
    const debounced = useDebouncedValue(search);
    const { page, is_loading } = usePaginatedResource<CustomerListItem>('/panel/api/customers', {
        search: debounced,
        per_page: 6,
    });

    if (picked) {
        return (
            <Field label="Cliente" className="sm:col-span-2">
                <span className="flex items-center justify-between rounded-md border border-zinc-300 bg-white px-3 py-2">
                    {picked.name}
                    <Button variant="ghost" size="sm" onClick={() => on_pick(null)}>
                        Cambiar
                    </Button>
                </span>
            </Field>
        );
    }

    return (
        <Field label="Cliente" error={error} className="sm:col-span-2">
            <input
                type="search"
                value={search}
                onChange={(event) => set_search(event.target.value)}
                placeholder="Busca por nombre o documento"
                className={input_class}
            />
            <ul
                className={`flex flex-col rounded-md border border-zinc-200 bg-white ${is_loading ? 'opacity-60' : ''}`}
            >
                {page?.data.length === 0 && <li className="px-3 py-2 text-xs text-zinc-500">Sin resultados.</li>}
                {page?.data.map((customer) => (
                    <li key={customer.id}>
                        <button
                            type="button"
                            onClick={() => on_pick(customer)}
                            className="w-full px-3 py-2 text-left hover:bg-zinc-50"
                        >
                            {customer.name || 'Sin nombre'}{' '}
                            <span className="text-xs text-zinc-500">{customer.masked_document}</span>
                        </button>
                    </li>
                ))}
            </ul>
        </Field>
    );
}
