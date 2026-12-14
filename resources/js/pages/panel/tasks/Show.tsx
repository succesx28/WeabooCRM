import { Link, router } from '@inertiajs/react';
import { type FormEvent, type ReactNode, useState } from 'react';

import { TASKS_URL, TaskAssigneeSelect } from '@/components/tasks/Tasks';
import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { ErrorState } from '@/components/ui/ErrorState';
import { Field, TextField, input_class } from '@/components/ui/Field';
import { Skeleton } from '@/components/ui/Skeleton';
import { useJsonResource } from '@/hooks/useJsonResource';
import { useSubmit } from '@/hooks/useSubmit';
import { lima_local_to_iso } from '@/lib/crm';
import { format_date_time } from '@/lib/format';
import { HttpError, first_error, form_text, request_json } from '@/lib/http';
import {
    iso_to_lima_local,
    priority_labels,
    priority_tones,
    related_href,
    related_labels,
    task_status_labels,
    task_statuses,
} from '@/lib/tasks';
import PanelLayout from '@/layouts/PanelLayout';
import type { Task, TaskComment, TaskLogEntry, TaskPriority, TaskStatus } from '@/types/tasks';

interface Props {
    task_id: number;
    task_title: string;
    can_manage: boolean;
}

export default function TaskShow({ task_id, task_title, can_manage }: Props) {
    const url = `${TASKS_URL}/${task_id}`;
    const { data: task, error, reload, replace } = useJsonResource<Task>(url);
    // Bumped after every change so the history shows it.
    const [history_version, set_history_version] = useState(0);
    const saved = (next: Task) => {
        replace(next);
        set_history_version((version) => version + 1);
    };

    return (
        <PanelLayout
            title={task?.title ?? task_title}
            actions={
                <Link href="/panel/tareas" className="text-sm text-zinc-600 hover:text-zinc-900">
                    ← Tareas
                </Link>
            }
        >
            {error ? (
                <ErrorState message={error} on_retry={reload} />
            ) : !task ? (
                <div aria-busy="true" aria-label="Cargando" className="grid gap-6 lg:grid-cols-[1fr_320px]">
                    <Skeleton className="h-80 rounded-xl" />
                    <Skeleton className="h-60 rounded-xl" />
                </div>
            ) : (
                <div className="grid gap-6 lg:grid-cols-[1fr_320px]">
                    <div className="flex flex-col gap-6">
                        {task.can_edit ? (
                            <TaskForm key={task.id} task={task} url={url} can_manage={can_manage} on_saved={saved} />
                        ) : (
                            <Card title="Detalle">
                                <p className="text-sm whitespace-pre-line text-zinc-700">
                                    {task.description ?? 'Sin detalle.'}
                                </p>
                            </Card>
                        )}
                        <Comments
                            url={`${url}/comments`}
                            on_added={() => set_history_version((version) => version + 1)}
                        />
                    </div>
                    <div className="flex flex-col gap-6">
                        <Card title="Estado">
                            <StatusPicker task={task} url={url} on_saved={saved} />
                            <dl className="mt-4 flex flex-col gap-3 text-sm">
                                <Item label="Prioridad">
                                    <Badge
                                        label={priority_labels[task.priority]}
                                        tone={priority_tones[task.priority]}
                                    />
                                </Item>
                                <Item label="Responsable">{task.assignee.name}</Item>
                                <Item label="Creada por">
                                    {task.creator?.name ?? '—'} · {format_date_time(task.created_at)}
                                </Item>
                                <Item label="Vence">
                                    <span className={task.is_overdue ? 'font-medium text-red-600' : ''}>
                                        {task.due_at ? format_date_time(task.due_at) : 'Sin fecha'}
                                        {task.is_overdue && ' (vencida)'}
                                    </span>
                                </Item>
                                {task.completed_at && (
                                    <Item label="Completada">{format_date_time(task.completed_at)}</Item>
                                )}
                                {task.related && (
                                    <Item label={related_labels[task.related.type]}>
                                        <Link
                                            href={related_href(task.related.type, task.related.id)}
                                            className="text-sky-700 hover:underline"
                                        >
                                            {task.related.label}
                                        </Link>
                                    </Item>
                                )}
                            </dl>
                        </Card>
                        <History key={history_version} url={`${url}/history`} />
                    </div>
                </div>
            )}
        </PanelLayout>
    );
}

function Card({ title, children }: { title: string; children: ReactNode }) {
    return (
        <section className="rounded-xl border border-zinc-200 bg-white p-5">
            <h2 className="mb-3 text-sm font-semibold text-zinc-900">{title}</h2>
            {children}
        </section>
    );
}

function Item({ label, children }: { label: string; children: ReactNode }) {
    return (
        <div>
            <dt className="text-xs text-zinc-500">{label}</dt>
            <dd className="mt-0.5 text-zinc-900">{children}</dd>
        </div>
    );
}

function StatusPicker({ task, url, on_saved }: { task: Task; url: string; on_saved: (task: Task) => void }) {
    const [is_saving, set_is_saving] = useState(false);
    const [message, set_message] = useState<string | null>(null);

    const change = async (status: TaskStatus) => {
        set_is_saving(true);
        set_message(null);
        try {
            on_saved(await request_json<Task>('PATCH', url, { body: { status } }));
        } catch (caught) {
            set_message(caught instanceof HttpError ? caught.message : 'No se pudo cambiar el estado.');
        } finally {
            set_is_saving(false);
        }
    };

    return (
        <div className="flex flex-wrap gap-2">
            {task_statuses.map((status) => (
                <Button
                    key={status}
                    size="sm"
                    variant={task.status === status ? 'primary' : 'secondary'}
                    disabled={is_saving || task.status === status}
                    aria-pressed={task.status === status}
                    onClick={() => void change(status)}
                >
                    {task_status_labels[status]}
                </Button>
            ))}
            {message && (
                <p role="alert" className="w-full text-xs text-red-600">
                    {message}
                </p>
            )}
        </div>
    );
}

interface TaskFormProps {
    task: Task;
    url: string;
    can_manage: boolean;
    on_saved: (task: Task) => void;
}

function TaskForm({ task, url, can_manage, on_saved }: TaskFormProps) {
    const { errors, form_error, is_saving, submit } = useSubmit();
    const [saved, set_saved] = useState(false);

    const save = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const data = new FormData(event.currentTarget);
        const due_at = form_text(data, 'due_at');
        const assigned_to = form_text(data, 'assigned_to');
        set_saved(false);

        void submit(async () => {
            on_saved(
                await request_json<Task>('PATCH', url, {
                    body: {
                        title: form_text(data, 'title'),
                        description: form_text(data, 'description'),
                        priority: data.get('priority') as TaskPriority,
                        due_at: due_at ? lima_local_to_iso(due_at) : null,
                        ...(can_manage && assigned_to ? { assigned_to: Number(assigned_to) } : {}),
                    },
                }),
            );
            set_saved(true);
        }, 'No se pudieron guardar los cambios.');
    };

    const remove = () =>
        submit(async () => {
            await request_json('DELETE', url);
            router.visit('/panel/tareas');
        }, 'No se pudo eliminar la tarea.');

    return (
        <form onSubmit={save} className="grid gap-4 rounded-xl border border-zinc-200 bg-white p-5 sm:grid-cols-2">
            <TextField
                name="title"
                label="Tarea"
                default_value={task.title}
                error={first_error(errors, 'title')}
                className="sm:col-span-2"
            />
            <Field label="Prioridad" error={first_error(errors, 'priority')}>
                <select name="priority" defaultValue={task.priority} className={input_class}>
                    {Object.entries(priority_labels).map(([value, label]) => (
                        <option key={value} value={value}>
                            {label}
                        </option>
                    ))}
                </select>
            </Field>
            <Field label="Vence" error={first_error(errors, 'due_at')}>
                <input
                    type="datetime-local"
                    name="due_at"
                    defaultValue={task.due_at ? iso_to_lima_local(task.due_at) : ''}
                    className={input_class}
                />
            </Field>
            {can_manage && (
                <TaskAssigneeSelect default_value={task.assignee.id} error={first_error(errors, 'assigned_to')} />
            )}
            <Field label="Detalle" error={first_error(errors, 'description')} className="sm:col-span-2">
                <textarea
                    name="description"
                    rows={4}
                    maxLength={5000}
                    defaultValue={task.description ?? ''}
                    className={input_class}
                />
            </Field>
            <div className="flex flex-wrap items-center justify-end gap-3 sm:col-span-2">
                {form_error && <p className="mr-auto text-sm text-red-600">{form_error}</p>}
                {saved && !form_error && <p className="mr-auto text-sm text-emerald-700">Cambios guardados.</p>}
                <ConfirmDelete on_confirm={remove} disabled={is_saving} />
                <Button type="submit" disabled={is_saving}>
                    {is_saving ? 'Guardando…' : 'Guardar cambios'}
                </Button>
            </div>
        </form>
    );
}

/** Two-step delete, without a browser dialog. */
function ConfirmDelete({ on_confirm, disabled }: { on_confirm: () => void; disabled: boolean }) {
    const [is_asking, set_is_asking] = useState(false);

    if (!is_asking) {
        return (
            <Button variant="ghost" onClick={() => set_is_asking(true)} disabled={disabled}>
                Eliminar
            </Button>
        );
    }

    return (
        <span className="flex items-center gap-2 text-sm text-zinc-600">
            ¿Eliminar la tarea y sus comentarios?
            <Button variant="danger" size="sm" onClick={on_confirm} disabled={disabled}>
                Sí, eliminar
            </Button>
            <Button variant="ghost" size="sm" onClick={() => set_is_asking(false)}>
                No
            </Button>
        </span>
    );
}

function Comments({ url, on_added }: { url: string; on_added: () => void }) {
    const { data: comments, error, reload } = useJsonResource<TaskComment[]>(url);
    const { errors, form_error, is_saving, submit } = useSubmit();

    const add = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const form = event.currentTarget;
        const comment = form_text(new FormData(form), 'comment');

        void submit(async () => {
            await request_json('POST', url, { body: { comment } });
            form.reset();
            reload();
            on_added();
        }, 'No se pudo publicar el comentario.');
    };

    return (
        <Card title="Comentarios">
            {error ? (
                <ErrorState message={error} on_retry={reload} />
            ) : !comments ? (
                <Skeleton className="h-16 w-full" />
            ) : comments.length === 0 ? (
                <p className="text-sm text-zinc-500">Aún no hay comentarios.</p>
            ) : (
                <ol className="flex flex-col divide-y divide-zinc-100">
                    {comments.map((comment) => (
                        <li key={comment.id} className="py-3 text-sm">
                            <p className="text-xs text-zinc-500">
                                <span className="font-medium text-zinc-800">
                                    {comment.author_name ?? 'Usuario eliminado'}
                                </span>{' '}
                                · {format_date_time(comment.created_at)}
                            </p>
                            <p className="mt-1 whitespace-pre-line text-zinc-700">{comment.comment}</p>
                        </li>
                    ))}
                </ol>
            )}
            <form onSubmit={add} className="mt-4 flex flex-col gap-2">
                <Field label="Nuevo comentario" error={first_error(errors, 'comment')}>
                    <textarea name="comment" rows={2} maxLength={2000} className={input_class} />
                </Field>
                <div className="flex items-center justify-end gap-3">
                    {form_error && <p className="mr-auto text-sm text-red-600">{form_error}</p>}
                    <Button type="submit" disabled={is_saving}>
                        {is_saving ? 'Publicando…' : 'Comentar'}
                    </Button>
                </div>
            </form>
        </Card>
    );
}

function History({ url }: { url: string }) {
    const { data: entries, error, reload } = useJsonResource<TaskLogEntry[]>(url);

    return (
        <Card title="Historial">
            {error ? (
                <ErrorState message={error} on_retry={reload} />
            ) : !entries ? (
                <Skeleton className="h-24 w-full" />
            ) : (
                <ol className="flex flex-col gap-3 text-sm">
                    {entries.map((entry, index) => (
                        <li key={index}>
                            <p className="text-zinc-800">{describe(entry)}</p>
                            <p className="text-xs text-zinc-500">
                                {entry.author_name ?? 'Usuario eliminado'} · {format_date_time(entry.created_at)}
                            </p>
                        </li>
                    ))}
                </ol>
            )}
        </Card>
    );
}

function describe(entry: TaskLogEntry): string {
    const detail = (key: string) => entry.details?.[key];
    const text = (key: string) => {
        const value = detail(key);
        return typeof value === 'string' ? value : '';
    };

    switch (entry.action) {
        case 'created':
            return 'Creó la tarea';
        case 'status_changed':
            return `Estado: ${task_status_labels[text('from') as TaskStatus] ?? text('from')} → ${task_status_labels[text('to') as TaskStatus] ?? text('to')}`;
        case 'reassigned':
            return `Reasignó de ${text('from') || 'alguien'} a ${text('to') || 'alguien'}`;
        case 'priority_changed':
            return `Prioridad: ${priority_labels[text('from') as TaskPriority] ?? text('from')} → ${priority_labels[text('to') as TaskPriority] ?? text('to')}`;
        case 'due_date_changed':
            return text('to')
                ? `Cambió el vencimiento a ${format_date_time(text('to'))}`
                : 'Quitó la fecha de vencimiento';
        case 'edited':
            return 'Editó el título o el detalle';
        case 'commented':
            return 'Comentó';
    }
}
