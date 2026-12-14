import { type FormEvent, useState } from 'react';

import { Button } from '@/components/ui/Button';
import { Field, input_class } from '@/components/ui/Field';
import { useSubmit } from '@/hooks/useSubmit';
import { first_error, form_text, request_json } from '@/lib/http';
import type { StoreSummary } from '@/layouts/StoreLayout';

/** "Contact us": the visitor's request reaches the store's CRM as a new lead. */
export function ContactForm({ store }: { store: StoreSummary }) {
    const { errors, form_error, is_saving, submit } = useSubmit();
    const [is_sent, set_is_sent] = useState(false);

    const send = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const form = event.currentTarget;
        const data = new FormData(form);

        void submit(async () => {
            await request_json('POST', `/tienda/${store.slug}/api/contacto`, {
                body: {
                    name: form_text(data, 'name'),
                    phone: form_text(data, 'phone'),
                    email: form_text(data, 'email'),
                    message: form_text(data, 'message'),
                    accepts_privacy: data.get('accepts_privacy') === 'on',
                    website: form_text(data, 'website'),
                },
            });
            form.reset();
            set_is_sent(true);
        }, 'No pudimos enviar tu mensaje. Inténtalo de nuevo.');
    };

    return (
        <section aria-labelledby="contact-title" className="mt-16 rounded-2xl border border-zinc-200 bg-zinc-50 p-6">
            <h2 id="contact-title" className="text-lg font-semibold tracking-tight">
                ¿Buscas algo que no ves aquí?
            </h2>
            <p className="mt-1 text-sm text-zinc-600">Déjanos tus datos y te contactamos.</p>

            {is_sent ? (
                <p role="status" className="mt-4 text-sm font-medium text-emerald-700">
                    ¡Gracias! Recibimos tu mensaje y te contactaremos pronto.
                </p>
            ) : (
                <form onSubmit={send} className="mt-4 grid gap-3 sm:grid-cols-3">
                    <Field label="Nombre" error={first_error(errors, 'name')}>
                        <input name="name" maxLength={160} autoComplete="name" className={input_class} />
                    </Field>
                    <Field label="Teléfono" error={first_error(errors, 'phone')}>
                        <input name="phone" type="tel" autoComplete="tel" className={input_class} />
                    </Field>
                    <Field label="Correo (opcional)" error={first_error(errors, 'email')}>
                        <input name="email" type="email" autoComplete="email" className={input_class} />
                    </Field>
                    <Field label="¿Qué buscas?" error={first_error(errors, 'message')} className="sm:col-span-3">
                        <textarea name="message" rows={3} maxLength={2000} className={input_class} />
                    </Field>
                    <input
                        name="website"
                        tabIndex={-1}
                        autoComplete="off"
                        aria-hidden="true"
                        className="absolute -left-[9999px] h-0 w-0 opacity-0"
                    />
                    <label className="flex items-start gap-2 text-sm text-zinc-600 sm:col-span-3">
                        <input type="checkbox" name="accepts_privacy" className="mt-0.5" />
                        <span>
                            Acepto que usen mis datos para responder mi consulta
                            {store.has_privacy_policy && (
                                <>
                                    {' '}
                                    según la{' '}
                                    <a
                                        href={`/tienda/${store.slug}/privacidad`}
                                        target="_blank"
                                        rel="noreferrer"
                                        className="underline"
                                    >
                                        política de privacidad
                                    </a>
                                </>
                            )}
                        </span>
                    </label>
                    {first_error(errors, 'accepts_privacy') && (
                        <p className="text-sm text-red-600 sm:col-span-3">{first_error(errors, 'accepts_privacy')}</p>
                    )}
                    <div className="flex items-center gap-3 sm:col-span-3">
                        <Button type="submit" disabled={is_saving}>
                            {is_saving ? 'Enviando…' : 'Enviar'}
                        </Button>
                        {form_error && <p className="text-sm text-red-600">{form_error}</p>}
                    </div>
                </form>
            )}
        </section>
    );
}
