import { useCallback, useState } from 'react';

import { type FieldErrors, HttpError } from '@/lib/http';

interface Submission {
    errors: FieldErrors;
    form_error: string | null;
    is_saving: boolean;
    /** Runs a request, keeping 422 messages per field and any other failure as one form message. */
    submit: (send: () => Promise<void>, fallback_message?: string) => Promise<boolean>;
    reset: () => void;
}

export function useSubmit(): Submission {
    const [errors, set_errors] = useState<FieldErrors>({});
    const [form_error, set_form_error] = useState<string | null>(null);
    const [is_saving, set_is_saving] = useState(false);

    const submit = useCallback(async (send: () => Promise<void>, fallback_message = 'No se pudo guardar.') => {
        set_is_saving(true);
        set_errors({});
        set_form_error(null);

        try {
            await send();
            return true;
        } catch (caught) {
            if (caught instanceof HttpError && caught.status === 422) {
                set_errors(caught.errors);
            } else {
                set_form_error(caught instanceof HttpError ? caught.message : fallback_message);
            }
            return false;
        } finally {
            set_is_saving(false);
        }
    }, []);

    const reset = useCallback(() => {
        set_errors({});
        set_form_error(null);
    }, []);

    return { errors, form_error, is_saving, submit, reset };
}
