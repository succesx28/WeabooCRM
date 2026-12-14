import { useState } from 'react';

import { NewTaskForm, TASKS_URL, TaskList } from '@/components/tasks/Tasks';
import { Button } from '@/components/ui/Button';
import { CardSkeleton } from '@/components/ui/Skeleton';
import { useDebouncedValue } from '@/hooks/useDebouncedValue';
import { useJsonResource } from '@/hooks/useJsonResource';
import PanelLayout from '@/layouts/PanelLayout';
import { priority_labels, task_status_labels } from '@/lib/tasks';
import type { UserSummary } from '@/types/crm';
import type { TaskPriority, TaskStats, TaskStatus } from '@/types/tasks';

interface Props {
    can_manage: boolean;
}

type Scope = '' | 'assigned_to_me' | 'created_by_me';
type Due = '' | 'overdue' | 'today' | 'next_seven_days' | 'without_date';

const select_class = 'rounded-md border border-zinc-300 bg-white px-2 py-1.5 text-sm';

export default function TasksIndex({ can_manage }: Props) {
    const [search, set_search] = useState('');
    const [scope, set_scope] = useState<Scope>('');
    const [priority, set_priority] = useState<TaskPriority | ''>('');
    const [due, set_due] = useState<Due>('');
    const [assigned_to, set_assigned_to] = useState('');
    const [show_cancelled, set_show_cancelled] = useState(false);
    const [is_creating, set_is_creating] = useState(false);
    // One counter for the board and the counters: moving a task changes two columns and the totals.
    const [refresh_token, set_refresh_token] = useState(0);
    const debounced_search = useDebouncedValue(search);
    const refresh = () => set_refresh_token((token) => token + 1);

    const columns: TaskStatus[] = show_cancelled
        ? ['todo', 'in_progress', 'done', 'cancelled']
        : ['todo', 'in_progress', 'done'];
    const filters = { search: debounced_search, scope, priority, due, assigned_to };

    return (
        <PanelLayout
            title="Tareas"
            actions={!is_creating && <Button onClick={() => set_is_creating(true)}>Nueva tarea</Button>}
        >
            {is_creating && (
                <div className="mb-6 rounded-xl border border-zinc-200 bg-white p-5">
                    <NewTaskForm
                        can_manage={can_manage}
                        on_cancel={() => set_is_creating(false)}
                        on_created={() => {
                            set_is_creating(false);
                            refresh();
                        }}
                    />
                </div>
            )}

            <Counters key={refresh_token} can_manage={can_manage} on_pick={set_assigned_to} />

            <div className="mb-4 flex flex-wrap items-center gap-3">
                <input
                    type="search"
                    value={search}
                    onChange={(event) => set_search(event.target.value)}
                    placeholder="Buscar tareas"
                    aria-label="Buscar tareas"
                    className="w-full max-w-xs rounded-md border border-zinc-300 bg-white px-3 py-1.5 text-sm"
                />
                <select
                    value={scope}
                    onChange={(event) => set_scope(event.target.value as Scope)}
                    aria-label="Mostrar"
                    className={select_class}
                >
                    <option value="">{can_manage ? 'Todas las tareas' : 'Todas mis tareas'}</option>
                    <option value="assigned_to_me">Asignadas a mí</option>
                    <option value="created_by_me">Creadas por mí</option>
                </select>
                <select
                    value={priority}
                    onChange={(event) => set_priority(event.target.value as TaskPriority | '')}
                    aria-label="Filtrar por prioridad"
                    className={select_class}
                >
                    <option value="">Cualquier prioridad</option>
                    {Object.entries(priority_labels).map(([value, label]) => (
                        <option key={value} value={value}>
                            {label}
                        </option>
                    ))}
                </select>
                <select
                    value={due}
                    onChange={(event) => set_due(event.target.value as Due)}
                    aria-label="Filtrar por vencimiento"
                    className={select_class}
                >
                    <option value="">Cualquier fecha</option>
                    <option value="overdue">Vencidas</option>
                    <option value="today">Vencen hoy</option>
                    <option value="next_seven_days">Próximos 7 días</option>
                    <option value="without_date">Sin fecha</option>
                </select>
                {can_manage && <MemberFilter value={assigned_to} on_change={set_assigned_to} />}
                <label className="flex items-center gap-2 text-sm text-zinc-700">
                    <input
                        type="checkbox"
                        checked={show_cancelled}
                        onChange={(event) => set_show_cancelled(event.target.checked)}
                        className="rounded border-zinc-300"
                    />
                    Ver canceladas
                </label>
            </div>

            <div className="grid auto-cols-[minmax(260px,1fr)] grid-flow-col gap-3 overflow-x-auto pb-4">
                {columns.map((status) => (
                    <section
                        key={status}
                        aria-label={task_status_labels[status]}
                        className="flex flex-col gap-2 rounded-xl bg-zinc-100/70 p-2"
                    >
                        <h2 className="px-1 pt-1 text-xs font-semibold text-zinc-700 uppercase">
                            {task_status_labels[status]}
                        </h2>
                        <TaskList filters={{ ...filters, status }} refresh_token={refresh_token} on_change={refresh} />
                    </section>
                ))}
            </div>
        </PanelLayout>
    );
}

function MemberFilter({ value, on_change }: { value: string; on_change: (value: string) => void }) {
    const { data: members } = useJsonResource<UserSummary[]>(`${TASKS_URL}/assignees`);

    return (
        <select
            value={value}
            onChange={(event) => on_change(event.target.value)}
            aria-label="Filtrar por responsable"
            className={select_class}
        >
            <option value="">Todo el equipo</option>
            {members?.map((member) => (
                <option key={member.id} value={member.id}>
                    {member.name}
                </option>
            ))}
        </select>
    );
}

function Counters({ can_manage, on_pick }: { can_manage: boolean; on_pick: (user_id: string) => void }) {
    const { data: stats, error } = useJsonResource<TaskStats>(`${TASKS_URL}/stats`);

    if (error) return <p className="mb-4 text-sm text-red-600">{error}</p>;
    if (!stats) {
        return (
            <div className="mb-6 grid gap-4 sm:grid-cols-3">
                <CardSkeleton />
                <CardSkeleton />
                <CardSkeleton />
            </div>
        );
    }

    return (
        <div className="mb-6 flex flex-col gap-4">
            <dl className="grid gap-4 sm:grid-cols-3">
                <Counter label="Pendientes" value={stats.open} />
                <Counter label="Vencidas" value={stats.overdue} tone={stats.overdue > 0 ? 'text-red-600' : undefined} />
                <Counter label="Completadas esta semana" value={stats.done_this_week} tone="text-emerald-700" />
            </dl>
            {can_manage && stats.workload && stats.workload.length > 0 && (
                <section className="overflow-hidden rounded-xl border border-zinc-200 bg-white">
                    <h2 className="border-b border-zinc-100 px-4 py-2.5 text-sm font-semibold text-zinc-900">
                        Carga de trabajo
                    </h2>
                    <table className="w-full text-left text-sm">
                        <thead className="bg-zinc-50 text-xs text-zinc-500 uppercase">
                            <tr>
                                <th className="px-4 py-2 font-medium">Responsable</th>
                                <th className="px-4 py-2 text-right font-medium">Pendientes</th>
                                <th className="px-4 py-2 text-right font-medium">Vencidas</th>
                                <th className="px-4 py-2 text-right font-medium">Hechas (semana)</th>
                            </tr>
                        </thead>
                        <tbody>
                            {stats.workload.map((member) => (
                                <tr key={member.user.id} className="border-t border-zinc-100">
                                    <td className="px-4 py-2">
                                        <button
                                            type="button"
                                            onClick={() => on_pick(String(member.user.id))}
                                            className="hover:underline"
                                        >
                                            {member.user.name}
                                        </button>
                                    </td>
                                    <td className="px-4 py-2 text-right tabular-nums">{member.open}</td>
                                    <td
                                        className={`px-4 py-2 text-right tabular-nums ${member.overdue > 0 ? 'font-medium text-red-600' : ''}`}
                                    >
                                        {member.overdue}
                                    </td>
                                    <td className="px-4 py-2 text-right tabular-nums">{member.done_this_week}</td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </section>
            )}
        </div>
    );
}

function Counter({ label, value, tone = 'text-zinc-900' }: { label: string; value: number; tone?: string }) {
    return (
        <div className="rounded-xl border border-zinc-200 bg-white p-5">
            <dt className="text-xs text-zinc-500">{label}</dt>
            <dd className={`mt-1 text-2xl font-semibold tabular-nums ${tone}`}>{value}</dd>
        </div>
    );
}
