import { useCallback, useEffect, useRef, useState } from 'react';

import { HttpError, is_abort, request_json } from '@/lib/http';
import type { Paginated } from '@/types';

type Filters = Record<string, string | number | boolean | null | undefined>;

interface PaginatedResource<T> {
    page: Paginated<T> | null;
    is_loading: boolean;
    error: string | null;
    reload: () => void;
}

interface Options {
    /** Refetches the same page quietly this often (ms) while the tab is visible, for live listings. */
    refresh_ms?: number;
}

/**
 * Loads one page of a JSON listing. Filters live in component state, never in the browser URL,
 * and a newer request aborts the previous one so a slow response can't overwrite fresh results.
 */
export function usePaginatedResource<T>(url: string, filters: Filters, options: Options = {}): PaginatedResource<T> {
    const [page, set_page] = useState<Paginated<T> | null>(null);
    const [is_loading, set_is_loading] = useState(true);
    const [error, set_error] = useState<string | null>(null);
    const [reload_count, set_reload_count] = useState(0);
    const controller_ref = useRef<AbortController | null>(null);
    const filters_key = JSON.stringify(filters);

    useEffect(() => {
        controller_ref.current?.abort();
        const controller = new AbortController();
        controller_ref.current = controller;

        set_is_loading(true);
        set_error(null);

        request_json<Paginated<T>>('GET', url, {
            params: JSON.parse(filters_key) as Filters,
            signal: controller.signal,
        })
            .then((result) => set_page(result))
            .catch((caught: unknown) => {
                if (is_abort(caught)) return;
                set_error(caught instanceof HttpError ? caught.message : 'No se pudo cargar la información.');
            })
            .finally(() => {
                if (!controller.signal.aborted) set_is_loading(false);
            });

        return () => controller.abort();
    }, [url, filters_key, reload_count]);

    const { refresh_ms } = options;
    const is_loading_ref = useRef(is_loading);
    is_loading_ref.current = is_loading;
    useEffect(() => {
        if (!refresh_ms) return;

        let controller: AbortController | null = null;
        const timer = window.setInterval(() => {
            if (document.visibilityState !== 'visible' || is_loading_ref.current) return;
            // A quiet refresh: no skeleton, and a failure keeps the page already shown.
            controller?.abort();
            controller = new AbortController();
            request_json<Paginated<T>>('GET', url, {
                params: JSON.parse(filters_key) as Filters,
                signal: controller.signal,
            })
                .then((result) => set_page(result))
                .catch(() => undefined);
        }, refresh_ms);

        // New filters drop a refresh still on its way, so it can't overwrite their results.
        return () => {
            window.clearInterval(timer);
            controller?.abort();
        };
    }, [url, filters_key, refresh_ms, reload_count]);

    const reload = useCallback(() => set_reload_count((count) => count + 1), []);

    return { page, is_loading, error, reload };
}
