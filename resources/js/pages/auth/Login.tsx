import { Form, Head, usePage } from '@inertiajs/react';

import type { SharedProps } from '@/types';

export default function Login() {
    const { name } = usePage<SharedProps>().props;

    return (
        <>
            <Head title="Iniciar sesión" />

            <div className="flex min-h-screen items-center justify-center bg-zinc-50 px-6 text-zinc-900">
                <main className="w-full max-w-sm">
                    <p className="text-center text-sm font-semibold tracking-tight">{name}</p>
                    <h1 className="mt-2 text-center text-2xl font-semibold tracking-tight">Inicia sesión</h1>

                    <Form
                        action="/login"
                        method="post"
                        resetOnError={['password']}
                        className="mt-8 flex flex-col gap-4 rounded-xl border border-zinc-200 bg-white p-6"
                    >
                        {({ errors, processing }) => (
                            <>
                                <Field label="Correo" error={errors.email}>
                                    <input
                                        id="email"
                                        name="email"
                                        type="email"
                                        autoComplete="email"
                                        required
                                        autoFocus
                                        className="w-full rounded-md border border-zinc-300 px-3 py-2 text-sm"
                                    />
                                </Field>

                                <Field label="Contraseña" error={errors.password}>
                                    <input
                                        id="password"
                                        name="password"
                                        type="password"
                                        autoComplete="current-password"
                                        required
                                        className="w-full rounded-md border border-zinc-300 px-3 py-2 text-sm"
                                    />
                                </Field>

                                <label className="flex items-center gap-2 text-sm text-zinc-600">
                                    <input
                                        type="checkbox"
                                        name="remember"
                                        value="1"
                                        className="rounded border-zinc-300"
                                    />
                                    Recordarme
                                </label>

                                <button
                                    type="submit"
                                    disabled={processing}
                                    className="rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white hover:bg-zinc-800 disabled:opacity-60"
                                >
                                    {processing ? 'Ingresando…' : 'Ingresar'}
                                </button>
                            </>
                        )}
                    </Form>
                </main>
            </div>
        </>
    );
}

interface FieldProps {
    label: string;
    error?: string;
    children: React.ReactNode;
}

function Field({ label, error, children }: FieldProps) {
    return (
        <div className="flex flex-col gap-1.5">
            <span className="text-sm font-medium text-zinc-700">{label}</span>
            {children}
            {error && <p className="text-sm text-red-600">{error}</p>}
        </div>
    );
}
