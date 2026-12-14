import type { ConversationStatus, MessageStatus } from '@/types/inbox';

export const conversation_status_labels: Record<ConversationStatus, string> = {
    open: 'Abierta',
    pending: 'Pendiente',
    closed: 'Cerrada',
};

export const conversation_status_tones: Record<ConversationStatus, string> = {
    open: 'bg-emerald-50 text-emerald-700',
    pending: 'bg-amber-50 text-amber-700',
    closed: 'bg-zinc-100 text-zinc-600',
};

export const message_status_labels: Record<MessageStatus, string> = {
    received: 'Recibido',
    accepted: 'Enviando',
    sent: 'Enviado',
    delivered: 'Entregado',
    read: 'Leído',
    failed: 'No enviado',
};

/** A WhatsApp id (`51987654321`) as people write it: `+51 987 654 321`. */
export function format_wa_id(wa_id: string): string {
    if (wa_id.length === 11 && wa_id.startsWith('51')) {
        return `+51 ${wa_id.slice(2, 5)} ${wa_id.slice(5, 8)} ${wa_id.slice(8)}`;
    }
    return `+${wa_id}`;
}

const time = new Intl.DateTimeFormat('es-PE', { timeStyle: 'short', timeZone: 'America/Lima' });
const day = new Intl.DateTimeFormat('es-PE', { day: 'numeric', month: 'short', timeZone: 'America/Lima' });
const lima_day = new Intl.DateTimeFormat('en-CA', { timeZone: 'America/Lima' });

/** Today's messages by hour, older ones by date. */
export function format_message_time(value: string): string {
    const date = new Date(value);
    return lima_day.format(date) === lima_day.format(new Date()) ? time.format(date) : day.format(date);
}
