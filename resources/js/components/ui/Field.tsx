import type { ReactNode } from 'react';

interface FieldProps {
    label: string;
    error?: string;
    hint?: string;
    className?: string;
    children: ReactNode;
}

export function Field({ label, error, hint, className = '', children }: FieldProps) {
    return (
        <label className={`flex flex-col gap-1.5 text-sm ${className}`}>
            <span className="font-medium text-zinc-700">{label}</span>
            {children}
            {hint && !error && <span className="text-xs text-zinc-500">{hint}</span>}
            {error && <span className="text-red-600">{error}</span>}
        </label>
    );
}

export const input_class = 'rounded-md border border-zinc-300 bg-white px-3 py-2 text-sm';

interface TextFieldProps {
    name: string;
    label: string;
    type?: string;
    error?: string;
    hint?: string;
    default_value?: string | number | null;
    placeholder?: string;
    step?: string;
    min?: string;
    className?: string;
}

export function TextField({
    name,
    label,
    type = 'text',
    error,
    hint,
    default_value,
    placeholder,
    step,
    min,
    className,
}: TextFieldProps) {
    return (
        <Field label={label} error={error} hint={hint} className={className}>
            <input
                name={name}
                type={type}
                defaultValue={default_value ?? undefined}
                placeholder={placeholder}
                step={step}
                min={min}
                aria-invalid={error ? true : undefined}
                className={input_class}
            />
        </Field>
    );
}
