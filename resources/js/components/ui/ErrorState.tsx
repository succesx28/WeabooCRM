interface ErrorStateProps {
    message: string;
    on_retry?: () => void;
}

export function ErrorState({ message, on_retry }: ErrorStateProps) {
    return (
        <div role="alert" className="flex flex-col items-center gap-3 px-6 py-12 text-center">
            <p className="text-sm text-red-700">{message}</p>
            {on_retry && (
                <button
                    type="button"
                    onClick={on_retry}
                    className="rounded-md border border-zinc-300 bg-white px-3 py-1.5 text-sm font-medium text-zinc-700 hover:bg-zinc-50"
                >
                    Reintentar
                </button>
            )}
        </div>
    );
}
