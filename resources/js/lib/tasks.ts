import type { RelatedType, TaskPriority, TaskStatus } from '@/types/tasks';

export const task_status_labels: Record<TaskStatus, string> = {
    todo: 'Por hacer',
    in_progress: 'En progreso',
    done: 'Hecha',
    cancelled: 'Cancelada',
};

export const task_statuses = Object.keys(task_status_labels) as TaskStatus[];

export const priority_labels: Record<TaskPriority, string> = {
    low: 'Baja',
    medium: 'Media',
    high: 'Alta',
    urgent: 'Urgente',
};

export const priority_tones: Record<TaskPriority, string> = {
    low: 'bg-zinc-100 text-zinc-600',
    medium: 'bg-sky-50 text-sky-700',
    high: 'bg-amber-50 text-amber-700',
    urgent: 'bg-red-50 text-red-700',
};

export const related_labels: Record<RelatedType, string> = {
    customer: 'Cliente',
    lead: 'Prospecto',
    opportunity: 'Oportunidad',
    order: 'Pedido',
};

/** Where a linked record opens in the panel; opportunities live on the pipeline board. */
export function related_href(type: RelatedType, id: number): string {
    switch (type) {
        case 'customer':
            return `/panel/clientes/${id}`;
        case 'lead':
            return `/panel/prospectos/${id}`;
        case 'opportunity':
            return '/panel/oportunidades';
        case 'order':
            return `/panel/pedidos/${id}`;
    }
}

/** An instant as the `datetime-local` value a person in Lima would type. */
export function iso_to_lima_local(value: string): string {
    const parts = new Intl.DateTimeFormat('en-CA', {
        timeZone: 'America/Lima',
        year: 'numeric',
        month: '2-digit',
        day: '2-digit',
        hour: '2-digit',
        minute: '2-digit',
        hourCycle: 'h23',
    }).formatToParts(new Date(value));
    const part = (type: string) => parts.find((item) => item.type === type)?.value ?? '';

    return `${part('year')}-${part('month')}-${part('day')}T${part('hour')}:${part('minute')}`;
}
