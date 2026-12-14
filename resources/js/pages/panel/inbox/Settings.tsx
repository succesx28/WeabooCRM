import { Link } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

import { Button } from '@/components/ui/Button';
import { ErrorState } from '@/components/ui/ErrorState';
import { TextField } from '@/components/ui/Field';
import { Skeleton } from '@/components/ui/Skeleton';
import { useJsonResource } from '@/hooks/useJsonResource';
import { useSubmit } from '@/hooks/useSubmit';
import PanelLayout from '@/layouts/PanelLayout';
import { first_error, form_text, request_json } from '@/lib/http';
import type { WhatsappAccount } from '@/types/inbox';

const URL = '/panel/api/whatsapp-account';

export default function WhatsappSettings() {
    const { data: account, error, reload, replace } = useJsonResource<WhatsappAccount>(URL);
    const { errors, form_error, is_saving, submit } = useSubmit();
    const [saved, set_saved] = useState(false);

    const save = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const form = event.currentTarget;
        const data = new FormData(form);
        const token = form_text(data, 'access_token');
        set_saved(false);

        void submit(async () => {
            replace(
                await request_json<WhatsappAccount>('PUT', URL, {
                    body: {
                        phone_number_id: form_text(data, 'phone_number_id'),
                        business_account_id: form_text(data, 'business_account_id'),
                        display_phone_number: form_text(data, 'display_phone_number'),
                        is_active: data.get('is_active') === 'on',
                        ...(token ? { access_token: token } : {}),
                    },
                }),
            );
            const token_input = form.elements.namedItem('access_token');
            if (token_input instanceof HTMLInputElement) token_input.value = '';
            set_saved(true);
        }, 'No se pudo guardar la conexión.');
    };

    return (
        <PanelLayout
            title="WhatsApp Business"
            actions={
                <Link href="/panel/whatsapp" className="text-sm font-medium text-zinc-600 hover:text-zinc-900">
                    Ir a las conversaciones
                </Link>
            }
        >
            <div className="grid gap-6 lg:grid-cols-[1fr_380px]">
                <section className="rounded-xl border border-zinc-200 bg-white p-5">
                    <h2 className="text-sm font-semibold text-zinc-900">Número de la tienda</h2>
                    <p className="mt-1 mb-4 text-xs text-zinc-500">
                        Copia los datos de la sección WhatsApp → Configuración de la API de tu app en Meta for
                        Developers. El token se guarda cifrado y no se vuelve a mostrar.
                    </p>
                    {error ? (
                        <ErrorState message={error} on_retry={reload} />
                    ) : !account ? (
                        <Skeleton className="h-40 w-full" />
                    ) : (
                        <form
                            key={account.phone_number_id ?? 'new'}
                            onSubmit={save}
                            className="grid gap-4 sm:grid-cols-2"
                        >
                            <TextField
                                name="phone_number_id"
                                label="Identificador del número (Phone number ID)"
                                default_value={account.phone_number_id}
                                error={first_error(errors, 'phone_number_id')}
                            />
                            <TextField
                                name="business_account_id"
                                label="WhatsApp Business Account ID (opcional)"
                                default_value={account.business_account_id}
                                error={first_error(errors, 'business_account_id')}
                            />
                            <TextField
                                name="display_phone_number"
                                label="Número visible (opcional)"
                                placeholder="+51 987 654 321"
                                default_value={account.display_phone_number}
                                error={first_error(errors, 'display_phone_number')}
                            />
                            <TextField
                                name="access_token"
                                label={
                                    account.has_token
                                        ? 'Token de acceso (déjalo vacío para conservar el actual)'
                                        : 'Token de acceso'
                                }
                                type="password"
                                error={first_error(errors, 'access_token')}
                            />
                            <label className="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-2">
                                <input
                                    type="checkbox"
                                    name="is_active"
                                    defaultChecked={account.has_token ? account.is_active : true}
                                />
                                Recibir y enviar mensajes con este número
                            </label>
                            <div className="flex items-center justify-end gap-3 sm:col-span-2">
                                {form_error && <p className="mr-auto text-sm text-red-600">{form_error}</p>}
                                {saved && !form_error && (
                                    <p className="mr-auto text-sm text-emerald-700">Conexión guardada.</p>
                                )}
                                <Button type="submit" disabled={is_saving}>
                                    {is_saving ? 'Guardando…' : 'Guardar conexión'}
                                </Button>
                            </div>
                        </form>
                    )}
                </section>

                <section className="rounded-xl border border-zinc-200 bg-white p-5 text-sm">
                    <h2 className="text-sm font-semibold text-zinc-900">Webhook en Meta</h2>
                    {account && !account.webhook_ready && (
                        <p className="mt-3 rounded-md bg-amber-50 px-3 py-2 text-xs text-amber-800">
                            Falta configurar en el servidor WHATSAPP_APP_SECRET y WHATSAPP_VERIFY_TOKEN. Sin ellos no se
                            aceptan avisos de Meta.
                        </p>
                    )}
                    <ol className="mt-3 flex list-decimal flex-col gap-2 pl-4 text-zinc-600">
                        <li>
                            En tu app de Meta, abre WhatsApp → Configuración y usa como URL de devolución de llamada:
                            <code className="mt-1 block rounded bg-zinc-100 px-2 py-1 text-xs break-all text-zinc-800">
                                {typeof window === 'undefined' ? '' : window.location.origin}
                                {account?.webhook_path ?? '/api/whatsapp/webhook'}
                            </code>
                        </li>
                        <li>Como token de verificación, el mismo valor de WHATSAPP_VERIFY_TOKEN del servidor.</li>
                        <li>Suscribe el campo «messages».</li>
                    </ol>
                    <p className="mt-3 text-xs text-zinc-500">
                        Meta exige HTTPS con un certificado válido. Las respuestas libres solo se pueden enviar dentro
                        de las 24 horas desde el último mensaje del cliente.
                    </p>
                </section>
            </div>
        </PanelLayout>
    );
}
