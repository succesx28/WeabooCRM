const money = new Intl.NumberFormat('es-PE', { style: 'currency', currency: 'PEN' });

const date_time = new Intl.DateTimeFormat('es-PE', {
    dateStyle: 'medium',
    timeStyle: 'short',
    timeZone: 'America/Lima',
});

/** Prices travel as exact decimal strings ("39.90"); format them only for display. */
export function format_money(value: string | number): string {
    return money.format(Number(value));
}

export function format_date_time(value: string): string {
    return date_time.format(new Date(value));
}

const long_date = new Intl.DateTimeFormat('es-PE', {
    weekday: 'long',
    day: 'numeric',
    month: 'long',
    timeZone: 'UTC',
});

/** A calendar date ("2026-12-12") as "Sábado, 12 de diciembre". It has no time, so no zone shift. */
export function format_day(value: string): string {
    const text = long_date.format(new Date(`${value}T00:00:00Z`));
    return text.charAt(0).toUpperCase() + text.slice(1);
}
