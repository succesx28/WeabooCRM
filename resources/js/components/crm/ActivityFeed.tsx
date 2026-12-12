import { type FormEvent, useState } from 'react';

import { Button } from '@/components/ui/Button';
import { EmptyState } from '@/components/ui/EmptyState';
import { ErrorState } from '@/components/ui/ErrorState';
import { Field, input_class } from '@/components/ui/Field';
import { Pagination } from '@/components/ui/Pagination';
import { Skeleton } from '@/components/ui/Skeleton';
import { usePaginatedResource } from '@/hooks/usePaginatedResource';
import { useSubmit } from '@/hooks/useSubmit';
import { activity_labels, lima_local_to_iso } from '@/lib/crm';
import { format_date_time } from '@/lib/format';
import { first_error, form_text, request_json } from '@/lib/http';
import type { Activity, ActivityType } from '@/types/crm';

/** The activity log of a lead or customer, with a form to record a new contact. */
export function ActivityFeed({ url }: { url: string }) {
    const [page_number, set_page_number] = useState(1);
    const { page, is_loading, error, reload } = usePaginatedResource<Activity>(url, { page: page_number });

    return (
        <div className="flex flex-col gap-4">
            <NewActivityForm
                url={url}
                on_saved={() => {
                    set_page_number(1);
                    reload();
                }}
            />

            {error ? (
                <ErrorState message={error} on_retry={reload} />
            ) : is_loading && !page ? (
                <div aria-busy="true" aria-label="Cargando" className="flex flex-col gap-3">
                    {Array.from({ length: 3 }, (_, index) => (
                        <Skeleton key={index} className="h-14 w-full" />
                    ))}
                </div>
            ) : page?.data.length === 0 ? (
                <EmptyState
                    title="Sin actividades"
                    description="Registra llamadas, mensajes o visitas para no perder el hilo."
                />
            ) : (
                <ol className={`flex flex-col divide-y divide-zinc-100 ${is_loading ? 'opacity-60' : ''}`}>
                    {page?.data.map((activity) => (
                        <li key={activity.id} className="py-3 text-sm">
                            <p className="flex flex-wrap items-baseline gap-x-2">
                                <span className="font-medium text-zinc-900">
                                    {activity_labels[activity.activity_type]}
                                </span>
                                <span className="text-xs text-zinc-500">
                                    {format_date_time(activity.occurred_at)} ·{' '}
                                    {activity.author_name ?? 'Usuario eliminado'}
                                </span>
                            </p>
                            <p className="mt-1 whitespace-pre-line text-zinc-700">{activity.description}</p>
                        </li>
                    ))}
                </ol>
            )}

            {page && page.last_page > 1 && (
                <Pagination page={page} is_loading={is_loading} on_change={set_page_number} />
            )}
        </div>
    );
}

function NewActivityForm({ url, on_saved }: { url: string; on_saved: () => void }) {
    const { errors, form_error, is_saving, submit } = useSubmit();

    const save = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const form = event.currentTarget;
        const data = new FormData(form);
        const occurred_at = form_text(data, 'occurred_at');

        void submit(async () => {
            await request_json('POST', url, {
                body: {
                    activity_type: data.get('activity_type') as ActivityType,
                    description: data.get('description'),
                    occurred_at: occurred_at ? lima_local_to_iso(occurred_at) : null,
                },
            });
            form.reset();
            on_saved();
        }, 'No se pudo registrar la actividad.');
    };

    return (
        <form onSubmit={save} className="grid gap-3 rounded-lg bg-zinc-50 p-4 sm:grid-cols-[160px_1fr]">
            <Field label="Tipo" error={first_error(errors, 'activity_type')}>
                <select name="activity_type" defaultValue="call" className={input_class}>
                    {Object.entries(activity_labels).map(([value, label]) => (
                        <option key={value} value={value}>
                            {label}
                        </option>
                    ))}
                </select>
            </Field>
            <Field label="¿Cuándo? (vacío = ahora)" error={first_error(errors, 'occurred_at')}>
                <input type="datetime-local" name="occurred_at" className={input_class} />
            </Field>
            <Field label="Qué pasó" error={first_error(errors, 'description')} className="sm:col-span-2">
                <textarea
                    name="description"
                    rows={2}
                    maxLength={1000}
                    placeholder="Ej.: Llamé para confirmar tallas; pidió cotización por 3 figuras."
                    className={input_class}
                />
            </Field>
            <div className="flex items-center justify-end gap-3 sm:col-span-2">
                {form_error && <p className="mr-auto text-sm text-red-600">{form_error}</p>}
                <Button type="submit" disabled={is_saving}>
                    {is_saving ? 'Guardando…' : 'Registrar actividad'}
                </Button>
            </div>
        </form>
    );
}
