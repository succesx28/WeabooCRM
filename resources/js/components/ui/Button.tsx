import type { ButtonHTMLAttributes } from 'react';

type Variant = 'primary' | 'secondary' | 'ghost' | 'danger';

const variants: Record<Variant, string> = {
    primary: 'bg-zinc-900 text-white hover:bg-zinc-800',
    secondary: 'border border-zinc-300 bg-white text-zinc-700 hover:bg-zinc-50',
    ghost: 'text-zinc-600 hover:text-zinc-900',
    danger: 'border border-red-200 bg-white text-red-700 hover:bg-red-50',
};

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
    variant?: Variant;
    size?: 'sm' | 'md';
}

export function Button({ variant = 'primary', size = 'md', className = '', type = 'button', ...props }: ButtonProps) {
    const sizing = size === 'sm' ? 'px-2 py-1 text-xs' : 'px-3 py-2 text-sm';

    return (
        <button
            type={type}
            className={`rounded-md font-medium disabled:cursor-not-allowed disabled:opacity-50 ${sizing} ${variants[variant]} ${className}`}
            {...props}
        />
    );
}
