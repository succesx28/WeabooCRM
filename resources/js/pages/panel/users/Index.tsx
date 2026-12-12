import { usePage } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

import { EmptyState } from '@/components/ui/EmptyState';
import { ErrorState } from '@/components/ui/ErrorState';
import { TextField } from '@/components/ui/Field';
import { Pagination } from '@/components/ui/Pagination';
import { TableSkeleton } from '@/components/ui/Skeleton';
import { StatusBadge } from '@/components/ui/StatusBadge';
import { useDebouncedValue } from '@/hooks/useDebouncedValue';
import { usePaginatedResource } from '@/hooks/usePaginatedResource';
import PanelLayout from '@/layouts/PanelLayout';
import { type FieldErrors, HttpError, first_error, request_json } from '@/lib/http';
import { role_labels } from '@/lib/labels';
import type { Role, SharedProps } from '@/types';

interface Member {
    id: number;
    user_id: number;
    name: string;
    email: string;
    phone: string | null;
    role: Role;
    is_active: boolean;
    created_at: string;
}

interface Props {
    assignable_roles: Role[];
    can_manage: boolean;
}

const MEMBERS_URL = '/panel/api/members';
const COLUMNS = 4;

export default function UsersIndex({ assignable_roles, can_manage }: Props) {
    const [search, set_search] = useState('');
    const [role, set_role] = useState<Role | ''>('');
    const [page_number, set_page_number] = useState(1);
    const [is_creating, set_is_creating] = useState(false);
    const debounced_search = useDebouncedValue(search);

    const { page, is_loading, error, reload } = usePaginatedResource<Member>(MEMBERS_URL, {
        search: debounced_search,
        role,
        page: page_number,
        per_page: 15,
    });

    const update_search = (value: string) => {
        set_search(value);
        set_page_number(1);
    };

    const update_role = (value: Role | '') => {
        set_role(value);
        set_page_number(1);
    };

    return (
        <PanelLayout
            title="Usuarios"
            actions={
                can_manage && (
                    <button
                        type="button"
                        onClick={() => set_is_creating(true)}
                        className="rounded-md bg-zinc-900 px-3 py-2 text-sm font-medium text-white hover:bg-zinc-800"
                    >
                        Agregar usuario
                    </button>
                )
            }
        >
            {is_creating && (
                <NewMemberForm
                    roles={assignable_roles}
                    on_cancel={() => set_is_creating(false)}
                    on_created={() => {
                        set_is_creating(false);
                        reload();
                    }}
                />
            )}

            <section className="overflow-hidden rounded-xl border border-zinc-200 bg-white">
                <div className="flex flex-wrap items-center gap-3 border-b border-zinc-100 p-4">
                    <input
                        type="search"
                        value={search}
                        onChange={(event) => update_search(event.target.value)}
                        placeholder="Buscar por nombre o correo"
                        aria-label="Buscar"
                        className="w-full max-w-xs rounded-md border border-zinc-300 px-3 py-1.5 text-sm"
                    />
                    <select
                        value={role}
                        onChange={(event) => update_role(event.target.value as Role | '')}
                        aria-label="Filtrar por rol"
                        className="rounded-md border border-zinc-300 bg-white px-2 py-1.5 text-sm"
                    >
                        <option value="">Todos los roles</option>
                        {(Object.keys(role_labels) as Role[]).map((value) => (
                            <option key={value} value={value}>
                                {role_labels[value]}
                            </option>
                        ))}
                    </select>
                </div>

                {error ? (
                    <ErrorState message={error} on_retry={reload} />
                ) : (
                    <table className="w-full text-left text-sm">
                        <thead className="bg-zinc-50 text-xs text-zinc-500 uppercase">
                            <tr>
                                <th className="px-4 py-2.5 font-medium">Usuario</th>
                                <th className="px-4 py-2.5 font-medium">Teléfono</th>
                                <th className="px-4 py-2.5 font-medium">Rol</th>
                                <th className="px-4 py-2.5 font-medium">Estado</th>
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
                                                title="No hay usuarios que coincidan"
                                                description="Prueba con otra búsqueda o quita el filtro de rol."
                                            />
                                        </td>
                                    </tr>
                                )}
                                {page?.data.map((member) => (
                                    <MemberRow
                                        key={member.id}
                                        member={member}
                                        roles={assignable_roles}
                                        can_manage={can_manage}
                                        on_changed={reload}
                                    />
                                ))}
                            </tbody>
                        )}
                    </table>
                )}

                {page && !error && <Pagination page={page} is_loading={is_loading} on_change={set_page_number} />}
            </section>
        </PanelLayout>
    );
}

interface MemberRowProps {
    member: Member;
    roles: Role[];
    can_manage: boolean;
    on_changed: () => void;
}

function MemberRow({ member, roles, can_manage, on_changed }: MemberRowProps) {
    const { auth } = usePage<SharedProps>().props;
    const [is_saving, set_is_saving] = useState(false);
    const [row_error, set_row_error] = useState<string | null>(null);
    const is_self = member.user_id === auth?.user.id;
    const is_editable = can_manage && !is_self && roles.includes(member.role);

    const save = async (changes: Partial<Pick<Member, 'role' | 'is_active'>>) => {
        set_is_saving(true);
        set_row_error(null);

        try {
            await request_json('PATCH', `${MEMBERS_URL}/${member.id}`, { body: changes });
            on_changed();
        } catch (caught) {
            const errors = caught instanceof HttpError ? caught.errors : {};
            set_row_error(
                first_error(errors, 'role') ?? (caught instanceof HttpError ? caught.message : 'No se pudo guardar.'),
            );
        } finally {
            set_is_saving(false);
        }
    };

    return (
        <tr className="border-t border-zinc-100 align-top">
            <td className="px-4 py-3">
                <p className="font-medium text-zinc-900">{member.name}</p>
                <p className="text-zinc-500">{member.email}</p>
                {row_error && <p className="mt-1 text-xs text-red-600">{row_error}</p>}
            </td>
            <td className="px-4 py-3 text-zinc-600">{member.phone ?? '—'}</td>
            <td className="px-4 py-3">
                {is_editable ? (
                    <select
                        value={member.role}
                        disabled={is_saving}
                        onChange={(event) => void save({ role: event.target.value as Role })}
                        aria-label={`Rol de ${member.name}`}
                        className="rounded-md border border-zinc-300 bg-white px-2 py-1 text-sm"
                    >
                        {roles.map((value) => (
                            <option key={value} value={value}>
                                {role_labels[value]}
                            </option>
                        ))}
                    </select>
                ) : (
                    <span className="text-zinc-700">{role_labels[member.role]}</span>
                )}
            </td>
            <td className="px-4 py-3">
                {is_editable ? (
                    <button
                        type="button"
                        disabled={is_saving}
                        onClick={() => void save({ is_active: !member.is_active })}
                        className="rounded-md border border-zinc-300 px-2 py-1 text-xs font-medium text-zinc-700 hover:bg-zinc-50 disabled:opacity-50"
                    >
                        {member.is_active ? 'Activo · desactivar' : 'Inactivo · activar'}
                    </button>
                ) : (
                    <StatusBadge is_active={member.is_active} />
                )}
            </td>
        </tr>
    );
}

interface NewMemberFormProps {
    roles: Role[];
    on_cancel: () => void;
    on_created: () => void;
}

function NewMemberForm({ roles, on_cancel, on_created }: NewMemberFormProps) {
    const [errors, set_errors] = useState<FieldErrors>({});
    const [form_error, set_form_error] = useState<string | null>(null);
    const [is_saving, set_is_saving] = useState(false);

    const submit = async (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;

        const data = new FormData(event.currentTarget);
        set_is_saving(true);
        set_errors({});
        set_form_error(null);

        try {
            await request_json('POST', MEMBERS_URL, {
                body: {
                    name: data.get('name'),
                    email: data.get('email'),
                    phone: data.get('phone') || null,
                    password: data.get('password'),
                    role: data.get('role'),
                },
            });
            on_created();
        } catch (caught) {
            if (caught instanceof HttpError && caught.status === 422) {
                set_errors(caught.errors);
            } else {
                set_form_error(caught instanceof HttpError ? caught.message : 'No se pudo crear el usuario.');
            }
        } finally {
            set_is_saving(false);
        }
    };

    return (
        <form
            onSubmit={(event) => void submit(event)}
            className="mb-6 grid gap-4 rounded-xl border border-zinc-200 bg-white p-5 sm:grid-cols-2"
        >
            <TextField name="name" label="Nombre" error={first_error(errors, 'name')} />
            <TextField name="email" label="Correo" type="email" error={first_error(errors, 'email')} />
            <TextField name="phone" label="Teléfono (opcional)" error={first_error(errors, 'phone')} />
            <TextField name="password" label="Contraseña" type="password" error={first_error(errors, 'password')} />

            <label className="flex flex-col gap-1.5 text-sm">
                <span className="font-medium text-zinc-700">Rol</span>
                <select
                    name="role"
                    defaultValue="seller"
                    className="rounded-md border border-zinc-300 bg-white px-2 py-2"
                >
                    {roles.map((value) => (
                        <option key={value} value={value}>
                            {role_labels[value]}
                        </option>
                    ))}
                </select>
                {first_error(errors, 'role') && <span className="text-red-600">{first_error(errors, 'role')}</span>}
            </label>

            <div className="flex items-end justify-end gap-2 sm:col-span-2">
                {form_error && <p className="mr-auto text-sm text-red-600">{form_error}</p>}
                <button
                    type="button"
                    onClick={on_cancel}
                    className="rounded-md px-3 py-2 text-sm font-medium text-zinc-600 hover:text-zinc-900"
                >
                    Cancelar
                </button>
                <button
                    type="submit"
                    disabled={is_saving}
                    className="rounded-md bg-zinc-900 px-3 py-2 text-sm font-medium text-white hover:bg-zinc-800 disabled:opacity-60"
                >
                    {is_saving ? 'Guardando…' : 'Crear usuario'}
                </button>
            </div>
        </form>
    );
}
