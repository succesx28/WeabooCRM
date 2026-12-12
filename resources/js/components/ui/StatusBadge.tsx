interface StatusBadgeProps {
    is_active: boolean;
    active_label?: string;
    inactive_label?: string;
}

export function StatusBadge({ is_active, active_label = 'Activo', inactive_label = 'Inactivo' }: StatusBadgeProps) {
    return (
        <span
            className={`rounded-full px-2 py-0.5 text-xs font-medium whitespace-nowrap ${
                is_active ? 'bg-emerald-50 text-emerald-700' : 'bg-zinc-100 text-zinc-500'
            }`}
        >
            {is_active ? active_label : inactive_label}
        </span>
    );
}
