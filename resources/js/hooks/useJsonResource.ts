import { useCallback, useEffect, useState } from 'react';

import { HttpError, is_abort, request_json } from '@/lib/http';

interface JsonResource<T> {
    data: T | null;
    is_loading: boolean;
    error: string | null;
    reload: () => void;
    /** Replaces the loaded value with a fresher one the server already returned, without refetching. */
    replace: (data: T) => void;
}

export function useJsonResource<T>(url: string): JsonResource<T> {
    const [data, set_data] = useState<T | null>(null);
    const [is_loading, set_is_loading] = useState(true);
    const [error, set_error] = useState<string | null>(null);
    const [reload_count, set_reload_count] = useState(0);

    useEffect(() => {
        const controller = new AbortController();
        set_is_loading(true);
        set_error(null);

        request_json<T>('GET', url, { signal: controller.signal })
            .then((result) => set_data(result))
            .catch((caught: unknown) => {
                if (is_abort(caught)) return;
                set_error(caught instanceof HttpError ? caught.message : 'No se pudo cargar la información.');
            })
            .finally(() => {
                if (!controller.signal.aborted) set_is_loading(false);
            });

        return () => controller.abort();
    }, [url, reload_count]);

    const reload = useCallback(() => set_reload_count((count) => count + 1), []);

    return { data, is_loading, error, reload, replace: set_data };
}
