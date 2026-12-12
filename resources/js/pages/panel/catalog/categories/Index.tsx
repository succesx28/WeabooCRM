import { type FormEvent, useState } from 'react';

import { Button } from '@/components/ui/Button';
import { EmptyState } from '@/components/ui/EmptyState';
import { ErrorState } from '@/components/ui/ErrorState';
import { TextField } from '@/components/ui/Field';
import { Pagination } from '@/components/ui/Pagination';
import { TableSkeleton } from '@/components/ui/Skeleton';
import { StatusBadge } from '@/components/ui/StatusBadge';
import { useDebouncedValue } from '@/hooks/useDebouncedValue';
import { usePaginatedResource } from '@/hooks/usePaginatedResource';
import { useSubmit } from '@/hooks/useSubmit';
import PanelLayout from '@/layouts/PanelLayout';
import { first_error, request_json } from '@/lib/http';
import type { Category, StatusFilter } from '@/types/catalog';

const CATEGORIES_URL = '/panel/api/categories';
const COLUMNS = 4;

interface Props {
    can_manage: boolean;
}

export default function CategoriesIndex({ can_manage }: Props) {
    const [search, set_search] = useState('');
    const [status, set_status] = useState<StatusFilter | ''>('');
    const [page_number, set_page_number] = useState(1);
    const [is_creating, set_is_creating] = useState(false);
    const [editing_id, set_editing_id] = useState<number | null>(null);
    const debounced_search = useDebouncedValue(search);

    const { page, is_loading, error, reload } = usePaginatedResource<Category>(CATEGORIES_URL, {
        search: debounced_search,
        status,
        page: page_number,
        per_page: 15,
    });

    return (
        <PanelLayout
            title="Categorías"
            actions={can_manage && <Button onClick={() => set_is_creating(true)}>Nueva categoría</Button>}
        >
            {is_creating && (
                <CategoryForm
                    on_cancel={() => set_is_creating(false)}
                    on_saved={() => {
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
                        onChange={(event) => {
                            set_search(event.target.value);
                            set_page_number(1);
                        }}
                        placeholder="Buscar categoría"
                        aria-label="Buscar"
                        className="w-full max-w-xs rounded-md border border-zinc-300 px-3 py-1.5 text-sm"
                    />
                    <select
                        value={status}
                        onChange={(event) => {
                            set_status(event.target.value as StatusFilter | '');
                            set_page_number(1);
                        }}
                        aria-label="Filtrar por estado"
                        className="rounded-md border border-zinc-300 bg-white px-2 py-1.5 text-sm"
                    >
                        <option value="">Todas</option>
                        <option value="active">Activas</option>
                        <option value="inactive">Inactivas</option>
                    </select>
                </div>

                {error ? (
                    <ErrorState message={error} on_retry={reload} />
                ) : (
                    <table className="w-full text-left text-sm">
                        <thead className="bg-zinc-50 text-xs text-zinc-500 uppercase">
                            <tr>
                                <th className="px-4 py-2.5 font-medium">Categoría</th>
                                <th className="px-4 py-2.5 font-medium">Productos</th>
                                <th className="px-4 py-2.5 font-medium">Estado</th>
                                <th className="px-4 py-2.5" />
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
                                                title="No hay categorías"
                                                description="Las categorías ordenan tu catálogo y la tienda pública."
                                            />
                                        </td>
                                    </tr>
                                )}
                                {page?.data.map((category) =>
                                    editing_id === category.id ? (
                                        <tr key={category.id} className="border-t border-zinc-100">
                                            <td colSpan={COLUMNS} className="p-3">
                                                <CategoryForm
                                                    category={category}
                                                    on_cancel={() => set_editing_id(null)}
                                                    on_saved={() => {
                                                        set_editing_id(null);
                                                        reload();
                                                    }}
                                                />
                                            </td>
                                        </tr>
                                    ) : (
                                        <CategoryRow
                                            key={category.id}
                                            category={category}
                                            can_manage={can_manage}
                                            on_edit={() => set_editing_id(category.id)}
                                            on_changed={reload}
                                        />
                                    ),
                                )}
                            </tbody>
                        )}
                    </table>
                )}

                {page && !error && <Pagination page={page} is_loading={is_loading} on_change={set_page_number} />}
            </section>
        </PanelLayout>
    );
}

interface CategoryRowProps {
    category: Category;
    can_manage: boolean;
    on_edit: () => void;
    on_changed: () => void;
}

function CategoryRow({ category, can_manage, on_edit, on_changed }: CategoryRowProps) {
    const { form_error, is_saving, submit } = useSubmit();

    const toggle = () =>
        submit(async () => {
            await request_json('PATCH', `${CATEGORIES_URL}/${category.id}`, {
                body: { is_active: !category.is_active },
            });
            on_changed();
        });

    return (
        <tr className="border-t border-zinc-100 align-top">
            <td className="px-4 py-3">
                <p className="font-medium text-zinc-900">{category.name}</p>
                {category.description && <p className="line-clamp-1 text-zinc-500">{category.description}</p>}
                {form_error && <p className="mt-1 text-xs text-red-600">{form_error}</p>}
            </td>
            <td className="px-4 py-3 text-zinc-600 tabular-nums">{category.products_count}</td>
            <td className="px-4 py-3">
                <StatusBadge is_active={category.is_active} active_label="Activa" inactive_label="Inactiva" />
            </td>
            <td className="px-4 py-3 text-right">
                {can_manage && (
                    <div className="flex justify-end gap-2">
                        <Button variant="secondary" size="sm" onClick={on_edit}>
                            Editar
                        </Button>
                        <Button variant="secondary" size="sm" disabled={is_saving} onClick={() => void toggle()}>
                            {category.is_active ? 'Desactivar' : 'Activar'}
                        </Button>
                    </div>
                )}
            </td>
        </tr>
    );
}

interface CategoryFormProps {
    category?: Category;
    on_cancel: () => void;
    on_saved: () => void;
}

function CategoryForm({ category, on_cancel, on_saved }: CategoryFormProps) {
    const { errors, form_error, is_saving, submit } = useSubmit();

    const save = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const data = new FormData(event.currentTarget);
        const body = { name: data.get('name'), description: data.get('description') || null };

        void submit(async () => {
            await request_json(
                category ? 'PATCH' : 'POST',
                category ? `${CATEGORIES_URL}/${category.id}` : CATEGORIES_URL,
                {
                    body,
                },
            );
            on_saved();
        });
    };

    return (
        <form
            onSubmit={save}
            className={`grid gap-4 sm:grid-cols-2 ${category ? '' : 'mb-6 rounded-xl border border-zinc-200 bg-white p-5'}`}
        >
            <TextField name="name" label="Nombre" default_value={category?.name} error={first_error(errors, 'name')} />
            <TextField
                name="description"
                label="Descripción (opcional)"
                default_value={category?.description}
                error={first_error(errors, 'description')}
            />
            <div className="flex items-center justify-end gap-2 sm:col-span-2">
                {form_error && <p className="mr-auto text-sm text-red-600">{form_error}</p>}
                <Button variant="ghost" onClick={on_cancel}>
                    Cancelar
                </Button>
                <Button type="submit" disabled={is_saving}>
                    {is_saving ? 'Guardando…' : category ? 'Guardar cambios' : 'Crear categoría'}
                </Button>
            </div>
        </form>
    );
}
