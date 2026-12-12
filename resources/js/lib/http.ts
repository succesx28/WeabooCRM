export type FieldErrors = Record<string, string[]>;

export class HttpError extends Error {
    constructor(
        public readonly status: number,
        message: string,
        public readonly errors: FieldErrors = {},
    ) {
        super(message);
    }
}

type QueryValue = string | number | boolean | null | undefined;

interface RequestOptions {
    params?: Record<string, QueryValue>;
    body?: unknown;
    signal?: AbortSignal;
}

export async function request_json<T>(method: string, url: string, options: RequestOptions = {}): Promise<T> {
    // The browser sets the multipart boundary itself, so uploads must not carry a Content-Type.
    const is_form_data = options.body instanceof FormData;
    const response = await fetch(with_params(url, options.params), {
        method,
        signal: options.signal,
        credentials: 'same-origin',
        headers: build_headers(options.body !== undefined && !is_form_data),
        body: encode_body(options.body),
    });

    const payload: unknown = response.status === 204 ? null : await response.json().catch(() => null);

    if (!response.ok) {
        throw to_http_error(response.status, payload);
    }

    return payload as T;
}

export function is_abort(error: unknown): boolean {
    return error instanceof DOMException && error.name === 'AbortError';
}

export function first_error(errors: FieldErrors, field: string): string | undefined {
    return errors[field]?.[0];
}

function encode_body(body: unknown): BodyInit | undefined {
    if (body === undefined) return undefined;
    if (body instanceof FormData) return body;
    return JSON.stringify(body);
}

function with_params(url: string, params: RequestOptions['params']): string {
    if (!params) {
        return url;
    }

    const search = new URLSearchParams();
    for (const [key, value] of Object.entries(params)) {
        if (value !== null && value !== undefined && value !== '') {
            search.set(key, String(value));
        }
    }

    const query = search.toString();
    return query ? `${url}?${query}` : url;
}

function build_headers(has_body: boolean): HeadersInit {
    const headers: Record<string, string> = {
        Accept: 'application/json',
        'X-Requested-With': 'XMLHttpRequest',
    };

    if (has_body) {
        headers['Content-Type'] = 'application/json';
    }

    const token = xsrf_token();
    if (token) {
        headers['X-XSRF-TOKEN'] = token;
    }

    return headers;
}

// The framework refreshes this cookie on every web response, so read it per request...
function xsrf_token(): string | null {
    const match = document.cookie.match(/(?:^|; )XSRF-TOKEN=([^;]*)/);
    return match ? decodeURIComponent(match[1]) : null;
}

function to_http_error(status: number, payload: unknown): HttpError {
    const body = (payload ?? {}) as { message?: string; errors?: FieldErrors };

    return new HttpError(status, body.message ?? default_message(status), body.errors ?? {});
}

function default_message(status: number): string {
    if (status === 403) return 'No tienes permiso para realizar esta acción.';
    if (status === 404) return 'No encontramos lo que buscabas.';
    if (status === 419 || status === 401) return 'Tu sesión expiró. Vuelve a iniciar sesión.';
    if (status === 413) return 'El archivo es demasiado grande.';
    if (status === 429) return 'Demasiadas solicitudes. Espera un momento.';
    return 'Ocurrió un error inesperado. Inténtalo de nuevo.';
}

/** A text field of a submitted form, trimmed; blank counts as not filled in. */
export function form_text(data: FormData, name: string): string | null {
    const value = data.get(name);
    return typeof value === 'string' && value.trim() !== '' ? value.trim() : null;
}
