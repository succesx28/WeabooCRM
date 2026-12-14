import type { FormEvent } from 'react';

import { Button } from '@/components/ui/Button';
import { ErrorState } from '@/components/ui/ErrorState';
import { TextField } from '@/components/ui/Field';
import { Skeleton } from '@/components/ui/Skeleton';
import { useJsonResource } from '@/hooks/useJsonResource';
import { useSubmit } from '@/hooks/useSubmit';
import { first_error, form_text, request_json } from '@/lib/http';

const RULES_URL = '/panel/api/delivery-settings';

const weekdays: [number, string][] = [
    [1, 'Lun'],
    [2, 'Mar'],
    [3, 'Mié'],
    [4, 'Jue'],
    [5, 'Vie'],
    [6, 'Sáb'],
    [7, 'Dom'],
];

interface DeliveryRules {
    min_days_ahead: number;
    max_days_ahead: number;
    closed_weekdays: number[];
    slot_capacity: number | null;
    shipping_cost: string;
    free_shipping_from: string | null;
}

/** Which days the store delivers, how many orders fit each time window, and what shipping costs. */
export function DeliveryRulesForm({ on_close }: { on_close: () => void }) {
    const { data: rules, error, reload, replace } = useJsonResource<DeliveryRules>(RULES_URL);
    const { errors, form_error, is_saving, submit } = useSubmit();

    const save = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const data = new FormData(event.currentTarget);
        const number = (name: string) => {
            const value = form_text(data, name);
            return value === null ? null : Number(value);
        };

        void submit(async () => {
            replace(
                await request_json<DeliveryRules>('PUT', RULES_URL, {
                    body: {
                        min_days_ahead: number('min_days_ahead'),
                        max_days_ahead: number('max_days_ahead'),
                        closed_weekdays: data.getAll('closed_weekdays').map(Number),
                        slot_capacity: number('slot_capacity'),
                        shipping_cost: form_text(data, 'shipping_cost'),
                        free_shipping_from: form_text(data, 'free_shipping_from'),
                    },
                }),
            );
            on_close();
        }, 'No se pudieron guardar las reglas.');
    };

    if (error) return <ErrorState message={error} on_retry={reload} />;
    if (!rules) return <Skeleton className="h-48 w-full rounded-xl" />;

    return (
        <form onSubmit={save} className="grid gap-4 rounded-xl border border-zinc-200 bg-white p-5 sm:grid-cols-3">
            <h2 className="text-sm font-semibold text-zinc-900 sm:col-span-3">Reglas de entrega de la tienda</h2>
            <TextField
                name="min_days_ahead"
                label="Anticipación mínima (días)"
                type="number"
                min="0"
                default_value={rules.min_days_ahead}
                error={first_error(errors, 'min_days_ahead')}
            />
            <TextField
                name="max_days_ahead"
                label="Se puede elegir hasta (días)"
                type="number"
                min="1"
                default_value={rules.max_days_ahead}
                error={first_error(errors, 'max_days_ahead')}
            />
            <TextField
                name="slot_capacity"
                label="Pedidos por horario (vacío = sin límite)"
                type="number"
                min="1"
                default_value={rules.slot_capacity}
                error={first_error(errors, 'slot_capacity')}
            />
            <fieldset className="flex flex-col gap-1.5 text-sm sm:col-span-3">
                <legend className="mb-1.5 font-medium text-zinc-700">Días sin entregas</legend>
                <div className="flex flex-wrap gap-3">
                    {weekdays.map(([value, label]) => (
                        <label key={value} className="flex items-center gap-1.5">
                            <input
                                type="checkbox"
                                name="closed_weekdays"
                                value={value}
                                defaultChecked={rules.closed_weekdays.includes(value)}
                            />
                            {label}
                        </label>
                    ))}
                </div>
                {first_error(errors, 'closed_weekdays') && (
                    <span className="text-red-600">{first_error(errors, 'closed_weekdays')}</span>
                )}
            </fieldset>
            <TextField
                name="shipping_cost"
                label="Costo de envío (S/)"
                type="number"
                step="0.01"
                min="0"
                default_value={rules.shipping_cost}
                error={first_error(errors, 'shipping_cost')}
            />
            <TextField
                name="free_shipping_from"
                label="Envío gratis desde (S/, opcional)"
                type="number"
                step="0.01"
                min="0"
                default_value={rules.free_shipping_from}
                error={first_error(errors, 'free_shipping_from')}
            />
            <div className="flex items-end justify-end gap-2">
                {form_error && <p className="mr-auto text-sm text-red-600">{form_error}</p>}
                <Button variant="ghost" onClick={on_close}>
                    Cancelar
                </Button>
                <Button type="submit" disabled={is_saving}>
                    {is_saving ? 'Guardando…' : 'Guardar'}
                </Button>
            </div>
        </form>
    );
}
