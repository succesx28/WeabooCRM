import type { Paginated } from '@/types';

interface PaginationProps {
    page: Paginated<unknown>;
    is_loading: boolean;
    on_change: (page: number) => void;
}

export function Pagination({ page, is_loading, on_change }: PaginationProps) {
    const is_first = page.current_page <= 1;
    const is_last = page.current_page >= page.last_page;

    return (
        <nav
            aria-label="Paginación"
            className="flex items-center justify-between gap-4 border-t border-zinc-100 px-4 py-3 text-sm text-zinc-600"
        >
            <p>{page.total === 0 ? 'Sin resultados' : `${page.from ?? 0}–${page.to ?? 0} de ${page.total}`}</p>
            <div className="flex items-center gap-2">
                <PageButton
                    label="Anterior"
                    disabled={is_first || is_loading}
                    on_click={() => on_change(page.current_page - 1)}
                />
                <span className="tabular-nums">
                    {page.current_page} / {Math.max(page.last_page, 1)}
                </span>
                <PageButton
                    label="Siguiente"
                    disabled={is_last || is_loading}
                    on_click={() => on_change(page.current_page + 1)}
                />
            </div>
        </nav>
    );
}

interface PageButtonProps {
    label: string;
    disabled: boolean;
    on_click: () => void;
}

function PageButton({ label, disabled, on_click }: PageButtonProps) {
    return (
        <button
            type="button"
            onClick={on_click}
            disabled={disabled}
            className="rounded-md border border-zinc-300 bg-white px-3 py-1.5 font-medium text-zinc-700 hover:bg-zinc-50 disabled:cursor-not-allowed disabled:opacity-40"
        >
            {label}
        </button>
    );
}
