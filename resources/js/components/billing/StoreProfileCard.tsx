import { type FormEvent, useState } from 'react';

import { Button } from '@/components/ui/Button';
import { ErrorState } from '@/components/ui/ErrorState';
import { Field, TextField, input_class } from '@/components/ui/Field';
import { Skeleton } from '@/components/ui/Skeleton';
import { useJsonResource } from '@/hooks/useJsonResource';
import { useSubmit } from '@/hooks/useSubmit';
import { first_error, form_text, request_json } from '@/lib/http';

const PROFILE_URL = '/panel/api/store-profile';

interface StoreProfile {
    contact_phone: string | null;
    contact_email: string | null;
    whatsapp_phone: string | null;
    address: string | null;
    opening_hours: string | null;
    privacy_policy: string | null;
    terms: string | null;
}

/** What the online store tells its visitors: how to reach the business and its policies. */
export function StoreProfileCard() {
    const { data: profile, is_loading, error, reload, replace } = useJsonResource<StoreProfile>(PROFILE_URL);
    const { errors, form_error, is_saving, submit } = useSubmit();
    const [saved, set_saved] = useState(false);

    const save = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const data = new FormData(event.currentTarget);
        set_saved(false);

        void submit(async () => {
            replace(
                await request_json<StoreProfile>('PUT', PROFILE_URL, {
                    body: {
                        contact_phone: form_text(data, 'contact_phone'),
                        contact_email: form_text(data, 'contact_email'),
                        whatsapp_phone: form_text(data, 'whatsapp_phone'),
                        address: form_text(data, 'address'),
                        opening_hours: form_text(data, 'opening_hours'),
                        privacy_policy: form_text(data, 'privacy_policy'),
                        terms: form_text(data, 'terms'),
                    },
                }),
            );
            set_saved(true);
        }, 'No se pudieron guardar los datos.');
    };

    return (
        <section className="rounded-xl border border-zinc-200 bg-white p-5">
            <h2 className="text-sm font-semibold text-zinc-900">Tienda en línea</h2>
            <p className="mt-1 mb-4 text-xs text-zinc-500">
                Se muestran al pie de la tienda. Las políticas son texto de tu empresa: revísalas con tu asesor legal.
            </p>
            {error ? (
                <ErrorState message={error} on_retry={reload} />
            ) : is_loading && !profile ? (
                <div aria-busy="true" aria-label="Cargando" className="flex flex-col gap-3">
                    <Skeleton className="h-10 w-full" />
                    <Skeleton className="h-24 w-full" />
                </div>
            ) : (
                <form onSubmit={save} className="grid gap-4 sm:grid-cols-2">
                    <TextField
                        name="contact_phone"
                        label="Teléfono de atención"
                        default_value={profile?.contact_phone}
                        error={first_error(errors, 'contact_phone')}
                    />
                    <TextField
                        name="whatsapp_phone"
                        label="WhatsApp (con código de país)"
                        placeholder="+51 987 654 321"
                        default_value={profile?.whatsapp_phone}
                        error={first_error(errors, 'whatsapp_phone')}
                    />
                    <TextField
                        name="contact_email"
                        label="Correo de atención"
                        type="email"
                        default_value={profile?.contact_email}
                        error={first_error(errors, 'contact_email')}
                    />
                    <TextField
                        name="opening_hours"
                        label="Horario de atención"
                        placeholder="Lun a sáb, 9:00 a 19:00"
                        default_value={profile?.opening_hours}
                        error={first_error(errors, 'opening_hours')}
                    />
                    <TextField
                        name="address"
                        label="Dirección de la tienda (opcional)"
                        default_value={profile?.address}
                        error={first_error(errors, 'address')}
                        className="sm:col-span-2"
                    />
                    <Field
                        label="Términos y condiciones"
                        error={first_error(errors, 'terms')}
                        className="sm:col-span-2"
                    >
                        <textarea
                            name="terms"
                            rows={4}
                            maxLength={20000}
                            defaultValue={profile?.terms ?? ''}
                            className={input_class}
                        />
                    </Field>
                    <Field
                        label="Política de privacidad"
                        error={first_error(errors, 'privacy_policy')}
                        className="sm:col-span-2"
                    >
                        <textarea
                            name="privacy_policy"
                            rows={4}
                            maxLength={20000}
                            defaultValue={profile?.privacy_policy ?? ''}
                            className={input_class}
                        />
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
