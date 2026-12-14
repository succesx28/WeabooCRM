import { type FormEvent, useState } from 'react';

import { StoreProfileCard } from '@/components/billing/StoreProfileCard';
import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { ErrorState } from '@/components/ui/ErrorState';
import { Field, TextField, input_class } from '@/components/ui/Field';
import { Skeleton } from '@/components/ui/Skeleton';
import { useJsonResource } from '@/hooks/useJsonResource';
import { useSubmit } from '@/hooks/useSubmit';
import PanelLayout from '@/layouts/PanelLayout';
import { sales_document_labels, tax_regime_labels } from '@/lib/billing';
import { first_error, form_text, request_json } from '@/lib/http';
import type { CompanySettings, DocumentSeries, ProviderSettings, SalesDocumentType } from '@/types/billing';

const SETTINGS_URL = '/panel/api/company-settings';
const SERIES_URL = '/panel/api/document-series';

const series_placeholders: Record<SalesDocumentType, string> = {
    invoice: 'F001',
    receipt: 'B001',
    delivery_guide: 'T001',
    internal_dispatch_note: 'D001',
    credit_note: 'BC01 o FC01',
};

export default function Company() {
    return (
        <PanelLayout title="Empresa y documentos">
            <div className="grid gap-6 lg:grid-cols-[1fr_420px]">
                <div className="flex flex-col gap-6">
                    <SettingsCard />
                    <ProviderCard />
                    <StoreProfileCard />
                </div>
                <SeriesCard />
            </div>
        </PanelLayout>
    );
}

function SettingsCard() {
    const {
        data: settings,
        is_loading,
        error,
        reload,
        replace,
    } = useJsonResource<CompanySettings | null>(SETTINGS_URL);
    const { errors, form_error, is_saving, submit } = useSubmit();
    const [saved, set_saved] = useState(false);

    const save = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const data = new FormData(event.currentTarget);
        set_saved(false);

        void submit(async () => {
            replace(
                await request_json<CompanySettings>('PUT', SETTINGS_URL, {
                    body: {
                        legal_name: form_text(data, 'legal_name'),
                        trade_name: form_text(data, 'trade_name'),
                        ruc: form_text(data, 'ruc'),
                        fiscal_address: form_text(data, 'fiscal_address'),
                        ubigeo: form_text(data, 'ubigeo') || null,
                        tax_regime: form_text(data, 'tax_regime') || null,
                        igv_rate: form_text(data, 'igv_rate'),
                    },
                }),
            );
            set_saved(true);
        }, 'No se pudieron guardar los datos.');
    };

    return (
        <section className="rounded-xl border border-zinc-200 bg-white p-5">
            <h2 className="text-sm font-semibold text-zinc-900">Datos tributarios</h2>
            <p className="mt-1 mb-4 text-xs text-zinc-500">
                Se copian en cada documento que emitas. Confirma el régimen y la tasa de IGV con tu contador.
            </p>
            {error ? (
                <ErrorState message={error} on_retry={reload} />
            ) : is_loading && !settings ? (
                <div aria-busy="true" aria-label="Cargando" className="flex flex-col gap-3">
                    <Skeleton className="h-10 w-full" />
                    <Skeleton className="h-10 w-full" />
                    <Skeleton className="h-10 w-2/3" />
                </div>
            ) : (
                <form key={settings ? 'saved' : 'new'} onSubmit={save} className="grid gap-4 sm:grid-cols-2">
                    <TextField
                        name="legal_name"
                        label="Razón social"
                        default_value={settings?.legal_name}
                        error={first_error(errors, 'legal_name')}
                        className="sm:col-span-2"
                    />
                    <TextField
                        name="trade_name"
                        label="Nombre comercial (opcional)"
                        default_value={settings?.trade_name}
                        error={first_error(errors, 'trade_name')}
                    />
                    <TextField
                        name="ruc"
                        label="RUC"
                        default_value={settings?.ruc}
                        error={first_error(errors, 'ruc')}
                    />
                    <TextField
                        name="fiscal_address"
                        label="Domicilio fiscal"
                        default_value={settings?.fiscal_address}
                        error={first_error(errors, 'fiscal_address')}
                        className="sm:col-span-2"
                    />
                    <TextField
                        name="ubigeo"
                        label="Ubigeo (opcional)"
                        placeholder="150116"
                        default_value={settings?.ubigeo}
                        error={first_error(errors, 'ubigeo')}
                    />
                    <Field label="Régimen tributario" error={first_error(errors, 'tax_regime')}>
                        <select name="tax_regime" defaultValue={settings?.tax_regime ?? ''} className={input_class}>
                            <option value="">Sin indicar</option>
                            {Object.entries(tax_regime_labels).map(([value, label]) => (
                                <option key={value} value={value}>
                                    {label}
                                </option>
                            ))}
                        </select>
                    </Field>
                    <TextField
                        name="igv_rate"
                        label="Tasa de IGV (%)"
                        type="number"
                        step="0.01"
                        min="0"
                        default_value={settings?.igv_rate ?? '18'}
                        error={first_error(errors, 'igv_rate')}
                    />
                    <Field label="Proveedor de facturación electrónica">
                        <p className="py-2 text-sm text-zinc-500">
                            {settings?.invoice_provider ?? 'Pendiente de elegir'}
                        </p>
                    </Field>
                    <div className="flex items-center justify-end gap-3 sm:col-span-2">
                        {form_error && <p className="mr-auto text-sm text-red-600">{form_error}</p>}
                        {saved && !form_error && <p className="mr-auto text-sm text-emerald-700">Datos guardados.</p>}
                        <Button type="submit" disabled={is_saving}>
                            {is_saving ? 'Guardando…' : 'Guardar'}
                        </Button>
                    </div>
                </form>
            )}
        </section>
    );
}

function SeriesCard() {
    const { data: series, error, reload } = useJsonResource<DocumentSeries[]>(SERIES_URL);
    const { errors, form_error, is_saving, submit } = useSubmit();
    const [document_type, set_document_type] = useState<SalesDocumentType>('internal_dispatch_note');

    const add = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const form = event.currentTarget;
        const data = new FormData(form);
        const start = form_text(data, 'next_correlative');

        void submit(async () => {
            await request_json('POST', SERIES_URL, {
                body: {
                    document_type,
                    series: form_text(data, 'series'),
                    next_correlative: start ? Number(start) : null,
                },
            });
            form.reset();
            reload();
        }, 'No se pudo registrar la serie.');
    };

    return (
        <section className="rounded-xl border border-zinc-200 bg-white p-5">
            <h2 className="text-sm font-semibold text-zinc-900">Series</h2>
            <p className="mt-1 mb-4 text-xs text-zinc-500">
                Cada documento toma el siguiente número de la serie activa de su tipo. Los números nunca se reutilizan.
            </p>
            {error ? (
                <ErrorState message={error} on_retry={reload} />
            ) : !series ? (
                <Skeleton className="h-16 w-full" />
            ) : series.length === 0 ? (
                <p className="text-sm text-zinc-500">Aún no hay series.</p>
            ) : (
                <ul className="flex flex-col divide-y divide-zinc-100">
                    {series.map((item) => (
                        <SeriesRow key={item.id} series={item} on_change={reload} />
                    ))}
                </ul>
            )}

            <form onSubmit={add} className="mt-4 grid gap-3 rounded-lg bg-zinc-50 p-4 sm:grid-cols-2">
                <Field label="Tipo" error={first_error(errors, 'document_type')} className="sm:col-span-2">
                    <select
                        value={document_type}
                        onChange={(event) => set_document_type(event.target.value as SalesDocumentType)}
                        className={input_class}
                    >
                        {Object.entries(sales_document_labels).map(([value, label]) => (
                            <option key={value} value={value}>
                                {label}
                            </option>
                        ))}
                    </select>
                </Field>
                <TextField
                    name="series"
                    label="Serie"
                    placeholder={series_placeholders[document_type]}
                    error={first_error(errors, 'series')}
                />
                <TextField
                    name="next_correlative"
                    label="Primer número (opcional)"
                    type="number"
                    min="1"
                    placeholder="1"
                    error={first_error(errors, 'next_correlative')}
                />
                <div className="flex items-center justify-end gap-3 sm:col-span-2">
                    {form_error && <p className="mr-auto text-sm text-red-600">{form_error}</p>}
                    <Button type="submit" disabled={is_saving}>
                        {is_saving ? 'Guardando…' : 'Agregar serie'}
                    </Button>
                </div>
            </form>
        </section>
    );
}

function SeriesRow({ series, on_change }: { series: DocumentSeries; on_change: () => void }) {
    const { form_error, is_saving, submit } = useSubmit();

    const toggle = () =>
        submit(async () => {
            await request_json('PATCH', `${SERIES_URL}/${series.id}`, { body: { is_active: !series.is_active } });
            on_change();
        }, 'No se pudo cambiar la serie.');

    return (
        <li className="flex items-center justify-between gap-3 py-2.5 text-sm">
            <div>
                <span className="font-medium tabular-nums">{series.series}</span>
                <span className="block text-xs text-zinc-500">
                    {sales_document_labels[series.document_type]} · próximo n.º {series.next_correlative}
                </span>
                {form_error && <span className="block text-xs text-red-600">{form_error}</span>}
            </div>
            <div className="flex items-center gap-2">
                {!series.is_active && <Badge label="Inactiva" tone="bg-zinc-100 text-zinc-600" />}
                <Button variant="ghost" size="sm" onClick={() => void toggle()} disabled={is_saving}>
                    {series.is_active ? 'Desactivar' : 'Activar'}
                </Button>
            </div>
        </li>
    );
}

function ProviderCard() {
    const url = `${SETTINGS_URL}/provider`;
    const { data: provider, error, reload, replace } = useJsonResource<ProviderSettings>(url);
    const { errors, form_error, is_saving, submit } = useSubmit();
    const [saved, set_saved] = useState(false);

    const save = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const form = event.currentTarget;
        const data = new FormData(form);
        const token = form_text(data, 'provider_token');
        set_saved(false);

        void submit(async () => {
            replace(
                await request_json<ProviderSettings>('PUT', url, {
                    body: {
                        provider_url: form_text(data, 'provider_url'),
                        ...(token ? { provider_token: token } : {}),
                    },
                }),
            );
            const token_input = form.elements.namedItem('provider_token');
            if (token_input instanceof HTMLInputElement) token_input.value = '';
            set_saved(true);
        }, 'No se pudo guardar la conexión.');
    };

    return (
        <section className="rounded-xl border border-zinc-200 bg-white p-5">
            <h2 className="text-sm font-semibold text-zinc-900">Facturación electrónica: Nubefact</h2>
            <p className="mt-1 mb-4 text-xs text-zinc-500">
                Copia la RUTA y el TOKEN de la opción API (Integración) de tu cuenta Nubefact. El TOKEN se guarda
                cifrado y no se vuelve a mostrar.
            </p>
            {error ? (
                <ErrorState message={error} on_retry={reload} />
            ) : !provider ? (
                <Skeleton className="h-24 w-full" />
            ) : (
                <form key={provider.provider_url ?? 'new'} onSubmit={save} className="flex flex-col gap-4">
                    {!provider.production_enabled && (
                        <p className="rounded-md bg-amber-50 px-3 py-2 text-xs text-amber-800">
                            Modo de prueba: solo se acepta la RUTA de demostración (demo.nubefact.com). Los documentos
                            no tienen validez ante SUNAT.
                        </p>
                    )}
                    <TextField
                        name="provider_url"
                        label="RUTA"
                        placeholder="https://demo.nubefact.com/api/v1/…"
                        default_value={provider.provider_url}
                        error={first_error(errors, 'provider_url')}
                    />
                    <TextField
                        name="provider_token"
                        label={provider.has_token ? 'TOKEN (déjalo vacío para conservar el actual)' : 'TOKEN'}
                        type="password"
                        error={first_error(errors, 'provider_token')}
                    />
                    <div className="flex items-center justify-end gap-3">
                        {form_error && <p className="mr-auto text-sm text-red-600">{form_error}</p>}
                        {saved && !form_error && <p className="mr-auto text-sm text-emerald-700">Conexión guardada.</p>}
                        {!saved && provider.has_token && (
                            <p className="mr-auto text-sm text-zinc-500">Conectado con Nubefact.</p>
                        )}
                        <Button type="submit" disabled={is_saving}>
                            {is_saving ? 'Guardando…' : 'Guardar conexión'}
                        </Button>
                    </div>
                </form>
            )}
        </section>
    );
}
