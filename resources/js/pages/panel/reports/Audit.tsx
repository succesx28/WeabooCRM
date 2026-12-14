import { Link } from '@inertiajs/react';
import { useState } from 'react';

import { EmptyState } from '@/components/ui/EmptyState';
import { ErrorState } from '@/components/ui/ErrorState';
import { Pagination } from '@/components/ui/Pagination';
import { TableSkeleton } from '@/components/ui/Skeleton';
import { usePaginatedResource } from '@/hooks/usePaginatedResource';
import PanelLayout from '@/layouts/PanelLayout';
import { format_date_time } from '@/lib/format';
import { audit_action_labels, audit_entity_href, audit_entity_labels } from '@/lib/reports';
import type { AuditAction, AuditEntity, AuditEntry } from '@/types/reports';

const COLUMNS = 5;

export default function AuditIndex() {
    const [action, set_action] = useState<AuditAction | ''>('');
    const [entity_type, set_entity_type] = useState<AuditEntity | ''>('');
    const [from, set_from] = useState('');
    const [to, set_to] = useState('');
    const [page_number, set_page_number] = useState(1);

    const { page, is_loading, error, reload } = usePaginatedResource<AuditEntry>('/panel/api/audit-logs', {
        action,
        entity_type,
        from,
        to,
        page: page_number,
        per_page: 25,
    });

    const change_filter = (apply: () => void) => {
        apply();
        set_page_number(1);
    };

    return (
        <PanelLayout title="Auditoría">
            <section className="overflow-hidden rounded-xl border border-zinc-200 bg-white">
                <div className="flex flex-wrap items-center gap-3 border-b border-zinc-100 p-4">
                    <select
                        value={action}
                        onChange={(event) => change_filter(() => set_action(event.target.value as AuditAction | ''))}
                        aria-label="Filtrar por acción"
                        className="rounded-md border border-zinc-300 bg-white px-2 py-1.5 text-sm"
                    >
                        <option value="">Todas las acciones</option>
                        {Object.entries(audit_action_labels).map(([value, label]) => (
                            <option key={value} value={value}>
                                {label}
                            </option>
                        ))}
                    </select>
                    <select
                        value={entity_type}
                        onChange={(event) =>
                            change_filter(() => set_entity_type(event.target.value as AuditEntity | ''))
                        }
                        aria-label="Filtrar por registro"
                        className="rounded-md border border-zinc-300 bg-white px-2 py-1.5 text-sm"
                    >
                        <option value="">Todos los registros</option>
                        {Object.entries(audit_entity_labels).map(([value, label]) => (
                            <option key={value} value={value}>
                                {label}
                            </option>
                        ))}
                    </select>
                    <input
                        type="date"
                        value={from}
                        onChange={(event) => change_filter(() => set_from(event.target.value))}
                        aria-label="Desde"
                        className="rounded-md border border-zinc-300 px-2 py-1.5 text-sm"
                    />
                    <input
                        type="date"
                        value={to}
                        onChange={(event) => change_filter(() => set_to(event.target.value))}
                        aria-label="Hasta"
                        className="rounded-md border border-zinc-300 px-2 py-1.5 text-sm"
                    />
                </div>

                {error ? (
                    <ErrorState message={error} on_retry={reload} />
                ) : (
                    <div className="overflow-x-auto">
                        <table className="w-full text-left text-sm">
                            <thead className="bg-zinc-50 text-xs text-zinc-500 uppercase">
                                <tr>
                                    <th className="px-4 py-2.5 font-medium">Fecha</th>
                                    <th className="px-4 py-2.5 font-medium">Usuario</th>
                                    <th className="px-4 py-2.5 font-medium">Acción</th>
                                    <th className="px-4 py-2.5 font-medium">Registro</th>
                                    <th className="px-4 py-2.5 font-medium">Detalle</th>
                                </tr>
                            </thead>
                            {is_loading && !page ? (
                                <TableSkeleton columns={COLUMNS} />
                            ) : (
                                <tbody className={is_loading ? 'opacity-60 transition-opacity' : ''}>
                                    {page?.data.length === 0 && (
                                        <tr>
                                            <td colSpan={COLUMNS}>
                                                <EmptyState
                                                    title="Sin registros"
                                                    description="Las acciones sensibles del equipo aparecerán aquí."
                                                />
                                            </td>
                                        </tr>
                                    )}
                                    {page?.data.map((entry) => (
                                        <AuditRow key={entry.id} entry={entry} />
                                    ))}
                                </tbody>
                            )}
                        </table>
                    </div>
                )}

                {page && !error && <Pagination page={page} is_loading={is_loading} on_change={set_page_number} />}
            </section>
        </PanelLayout>
    );
}

function AuditRow({ entry }: { entry: AuditEntry }) {
    const href = audit_entity_href(entry.entity_type, entry.entity_id);
    const entity = `${audit_entity_labels[entry.entity_type]} #${entry.entity_id}`;

    return (
        <tr className="border-t border-zinc-100 align-top">
            <td className="px-4 py-3 whitespace-nowrap text-zinc-600">{format_date_time(entry.created_at)}</td>
            <td className="px-4 py-3">
                <p>{entry.author_name ?? 'Sistema'}</p>
                {entry.ip_address && <p className="text-xs text-zinc-400">{entry.ip_address}</p>}
            </td>
            <td className="px-4 py-3">{audit_action_labels[entry.action]}</td>
            <td className="px-4 py-3 whitespace-nowrap">
                {href ? (
                    <Link href={href} className="text-zinc-900 hover:underline">
                        {entity}
                    </Link>
                ) : (
                    entity
                )}
            </td>
            <td className="px-4 py-3">
                <Details metadata={entry.metadata} />
            </td>
        </tr>
    );
}

function Details({ metadata }: { metadata: Record<string, unknown> | null }) {
    const entries = Object.entries(metadata ?? {}).filter(([, value]) => value !== null && value !== '');
    if (entries.length === 0) return <span className="text-zinc-400">—</span>;

    return (
        <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5 text-xs">
            {entries.map(([key, value]) => (
                <div key={key} className="contents">
                    <dt className="text-zinc-500">{key}</dt>
                    <dd className="break-all text-zinc-800">
                        {typeof value === 'string' ? value : JSON.stringify(value)}
                    </dd>
                </div>
            ))}
        </dl>
    );
}
