import { Link, usePage } from '@inertiajs/react';
import { type FormEvent, useEffect, useRef, useState } from 'react';

import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { ErrorState } from '@/components/ui/ErrorState';
import { Field, TextField, input_class } from '@/components/ui/Field';
import { Skeleton } from '@/components/ui/Skeleton';
import { useJsonResource } from '@/hooks/useJsonResource';
import { usePaginatedResource } from '@/hooks/usePaginatedResource';
import { useSubmit } from '@/hooks/useSubmit';
import { lima_local_to_iso } from '@/lib/crm';
import { format_date_time } from '@/lib/format';
import { HttpError, first_error, form_text, request_json } from '@/lib/http';
import {
    priority_labels,
    priority_tones,
    related_href,
    related_labels,
    task_status_labels,
    task_statuses,
} from '@/lib/tasks';
import type { SharedProps } from '@/types';
import type { UserSummary } from '@/types/crm';
import type { RelatedType, Task, TaskPriority, TaskStatus } from '@/types/tasks';

export const TASKS_URL = '/panel/api/tasks';

interface TaskListProps {
    filters: Record<string, string | number | undefined>;
    /** Changing it reloads the list in place. */
    refresh_token?: number;
    on_change?: () => void;
    empty_text?: string;
}

export function TaskList({ filters, refresh_token = 0, on_change, empty_text = 'Sin tareas' }: TaskListProps) {
    const { page, is_loading, error, reload } = usePaginatedResource<Task>(TASKS_URL, { ...filters, per_page: 50 });
    const first_token = useRef(refresh_token);

    useEffect(() => {
        if (refresh_token !== first_token.current) reload();
    }, [refresh_token, reload]);

    if (error) return <ErrorState message={error} on_retry={reload} />;
    if (!page) {
        return (
            <div aria-busy="true" aria-label="Cargando" className="flex flex-col gap-2">
                <Skeleton className="h-20 w-full" />
                <Skeleton className="h-20 w-full" />
            </div>
        );
    }
    if (page.data.length === 0) return <p className="py-3 text-center text-xs text-zinc-400">{empty_text}</p>;

    return (
        <ul className={`flex flex-col gap-2 ${is_loading ? 'opacity-60 transition-opacity' : ''}`}>
            {page.data.map((task) => (
                <TaskCard key={task.id} task={task} on_change={on_change ?? reload} />
            ))}
            {page.total > page.data.length && (
                <li className="text-center text-xs text-zinc-500">
                    Mostrando {page.data.length} de {page.total}. Usa los filtros para ver el resto.
                </li>
            )}
        </ul>
    );
}

function TaskCard({ task, on_change }: { task: Task; on_change: () => void }) {
    const [is_saving, set_is_saving] = useState(false);
    const [message, set_message] = useState<string | null>(null);

    const move = async (status: TaskStatus) => {
        set_is_saving(true);
        set_message(null);
        try {
            await request_json('PATCH', `${TASKS_URL}/${task.id}`, { body: { status } });
            on_change();
        } catch (caught) {
            set_message(caught instanceof HttpError ? caught.message : 'No se pudo actualizar la tarea.');
        } finally {
            set_is_saving(false);
        }
    };

    return (
        <li className="rounded-lg border border-zinc-200 bg-white p-3 text-sm shadow-xs">
            <div className="flex items-start justify-between gap-2">
                <Link href={`/panel/tareas/${task.id}`} className="font-medium text-zinc-900 hover:underline">
                    {task.title}
                </Link>
                <Badge label={priority_labels[task.priority]} tone={priority_tones[task.priority]} />
            </div>
            <p className="mt-1 text-xs text-zinc-500">
                {task.assignee.name}
                {task.due_at && (
                    <span className={task.is_overdue ? 'font-medium text-red-600' : ''}>
                        {' · '}
                        {task.is_overdue ? 'Venció' : 'Vence'} {format_date_time(task.due_at)}
                    </span>
                )}
            </p>
            {task.related && (
                <p className="mt-1 text-xs">
                    <Link
                        href={related_href(task.related.type, task.related.id)}
                        className="text-sky-700 hover:underline"
                    >
                        {related_labels[task.related.type]}: {task.related.label}
                    </Link>
                </p>
            )}
            <select
                value={task.status}
                disabled={is_saving}
                onChange={(event) => void move(event.target.value as TaskStatus)}
                aria-label={`Estado de ${task.title}`}
                className="mt-2 w-full rounded-md border border-zinc-300 bg-white px-2 py-1 text-xs"
            >
                {task_statuses.map((status) => (
                    <option key={status} value={status}>
                        {task_status_labels[status]}
                    </option>
                ))}
            </select>
            {message && (
                <p role="alert" className="mt-1 text-xs text-red-600">
                    {message}
                </p>
            )}
        </li>
    );
}

interface TaskAssigneeSelectProps {
    default_value?: number;
    error?: string;
}

/** Members a manager may give tasks to; others only ever give tasks to themselves. */
export function TaskAssigneeSelect({ default_value, error }: TaskAssigneeSelectProps) {
    const { data: members } = useJsonResource<UserSummary[]>(`${TASKS_URL}/assignees`);

    return (
        <Field label="Responsable" error={error}>
            <select
                name="assigned_to"
                key={members ? 'loaded' : 'loading'}
                defaultValue={default_value ?? ''}
                disabled={!members}
                className={input_class}
            >
                <option value="">Yo</option>
                {members?.map((member) => (
                    <option key={member.id} value={member.id}>
                        {member.name}
                    </option>
                ))}
            </select>
        </Field>
    );
}

interface NewTaskFormProps {
    can_manage: boolean;
    /** Set when the task is created from the record it is about. */
    related?: { type: RelatedType; id: number };
    on_created: (task: Task) => void;
    on_cancel: () => void;
}

export function NewTaskForm({ can_manage, related, on_created, on_cancel }: NewTaskFormProps) {
    const { errors, form_error, is_saving, submit } = useSubmit();

    const save = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const form = event.currentTarget;
        const data = new FormData(form);
        const due_at = form_text(data, 'due_at');
        const assigned_to = form_text(data, 'assigned_to');

        void submit(async () => {
            const task = await request_json<Task>('POST', TASKS_URL, {
                body: {
                    title: form_text(data, 'title'),
                    description: form_text(data, 'description'),
                    priority: data.get('priority') as TaskPriority,
                    due_at: due_at ? lima_local_to_iso(due_at) : null,
                    assigned_to: assigned_to ? Number(assigned_to) : null,
                    related_type: related?.type ?? null,
                    related_id: related?.id ?? null,
                },
            });
            form.reset();
            on_created(task);
        }, 'No se pudo crear la tarea.');
    };

    return (
        <form onSubmit={save} className="grid gap-3 rounded-lg bg-zinc-50 p-4 sm:grid-cols-2">
            <TextField
                name="title"
                label="Tarea"
                placeholder="Ej.: Llamar para confirmar la entrega"
                error={first_error(errors, 'title')}
                className="sm:col-span-2"
            />
            <Field label="Prioridad" error={first_error(errors, 'priority')}>
                <select name="priority" defaultValue="medium" className={input_class}>
                    {Object.entries(priority_labels).map(([value, label]) => (
                        <option key={value} value={value}>
                            {label}
                        </option>
                    ))}
                </select>
            </Field>
            <Field label="Vence" error={first_error(errors, 'due_at')}>
                <input type="datetime-local" name="due_at" className={input_class} />
            </Field>
            {can_manage && <TaskAssigneeSelect error={first_error(errors, 'assigned_to')} />}
            <Field label="Detalle (opcional)" error={first_error(errors, 'description')} className="sm:col-span-2">
                <textarea name="description" rows={2} maxLength={5000} className={input_class} />
            </Field>
            {first_error(errors, 'related_id') && (
                <p className="text-sm text-red-600 sm:col-span-2">{first_error(errors, 'related_id')}</p>
            )}
            <div className="flex items-center justify-end gap-2 sm:col-span-2">
                {form_error && <p className="mr-auto text-sm text-red-600">{form_error}</p>}
                <Button variant="ghost" onClick={on_cancel}>
                    Cancelar
                </Button>
                <Button type="submit" disabled={is_saving}>
                    {is_saving ? 'Guardando…' : 'Crear tarea'}
                </Button>
            </div>
        </form>
    );
}

interface RelatedTasksProps {
    related: { type: RelatedType; id: number };
    empty_text: string;
}

/** The tasks about one record, with a form to add another one about it. */
export function RelatedTasks({ related, empty_text }: RelatedTasksProps) {
    const { auth } = usePage<SharedProps>().props;
    const [is_creating, set_is_creating] = useState(false);
    const [refresh_token, set_refresh_token] = useState(0);

    return (
        <>
            {is_creating ? (
                <div className="mb-4">
                    <NewTaskForm
                        can_manage={auth?.permissions.includes('manage_tasks') ?? false}
                        related={related}
                        on_cancel={() => set_is_creating(false)}
                        on_created={() => {
                            set_is_creating(false);
                            set_refresh_token((token) => token + 1);
                        }}
                    />
                </div>
            ) : (
                <Button variant="secondary" size="sm" className="mb-3" onClick={() => set_is_creating(true)}>
                    Nueva tarea
                </Button>
            )}
            <TaskList
                filters={{ related_type: related.type, related_id: related.id }}
                refresh_token={refresh_token}
                empty_text={empty_text}
            />
        </>
    );
}
