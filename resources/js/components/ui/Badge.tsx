interface BadgeProps {
    label: string;
    tone: string;
}

export function Badge({ label, tone }: BadgeProps) {
    return <span className={`rounded-full px-2 py-0.5 text-xs font-medium whitespace-nowrap ${tone}`}>{label}</span>;
}
