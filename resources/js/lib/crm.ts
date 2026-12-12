import type { ActivityType, ContactSource, DocumentType, LeadStatus, OpportunityStage } from '@/types/crm';

export const source_labels: Record<ContactSource, string> = {
    tienda_online: 'Tienda en línea',
    web: 'Web',
    whatsapp: 'WhatsApp',
    referral: 'Referido',
    social: 'Redes sociales',
    campaign: 'Campaña',
    manual: 'Registro manual',
};

/** Sources a person can pick; the online store sets its own. */
export const selectable_sources = Object.entries(source_labels).filter(([value]) => value !== 'tienda_online') as [
    ContactSource,
    string,
][];

export const document_labels: Record<DocumentType, string> = {
    dni: 'DNI',
    ce: 'Carné de extranjería',
    passport: 'Pasaporte',
    ruc: 'RUC',
};

export const lead_status_labels: Record<LeadStatus, string> = {
    new: 'Nuevo',
    contacted: 'Contactado',
    qualified: 'Calificado',
    converted: 'Convertido',
    discarded: 'Descartado',
};

export const lead_status_tones: Record<LeadStatus, string> = {
    new: 'bg-sky-50 text-sky-700',
    contacted: 'bg-indigo-50 text-indigo-700',
    qualified: 'bg-amber-50 text-amber-700',
    converted: 'bg-emerald-50 text-emerald-700',
    discarded: 'bg-zinc-100 text-zinc-500',
};

export const stage_labels: Record<OpportunityStage, string> = {
    new: 'Nuevo',
    contacted: 'Contactado',
    qualified: 'Calificado',
    proposal: 'Propuesta',
    won: 'Ganado',
    lost: 'Perdido',
};

export const stage_tones: Record<OpportunityStage, string> = {
    new: 'bg-sky-50 text-sky-700',
    contacted: 'bg-indigo-50 text-indigo-700',
    qualified: 'bg-amber-50 text-amber-700',
    proposal: 'bg-violet-50 text-violet-700',
    won: 'bg-emerald-50 text-emerald-700',
    lost: 'bg-zinc-100 text-zinc-500',
};

export const stages = Object.keys(stage_labels) as OpportunityStage[];

export const activity_labels: Record<ActivityType, string> = {
    call: 'Llamada',
    whatsapp: 'WhatsApp',
    email: 'Correo',
    meeting: 'Reunión',
    visit: 'Visita',
    note: 'Nota',
};

/** Today in Lima as `YYYY-MM-DD`, for comparing follow-up dates. */
export function lima_today(): string {
    return new Intl.DateTimeFormat('en-CA', { timeZone: 'America/Lima' }).format(new Date());
}

/** A `datetime-local` value typed in Lima time, as an instant the server understands. */
export function lima_local_to_iso(value: string): string {
    return new Date(`${value}:00-05:00`).toISOString();
}

export const stage_dots: Record<OpportunityStage, string> = {
    new: 'bg-sky-500',
    contacted: 'bg-indigo-500',
    qualified: 'bg-amber-500',
    proposal: 'bg-violet-500',
    won: 'bg-emerald-500',
    lost: 'bg-zinc-400',
};
