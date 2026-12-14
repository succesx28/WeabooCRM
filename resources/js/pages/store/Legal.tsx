import StoreLayout, { type StoreSummary } from '@/layouts/StoreLayout';

interface Props {
    store: StoreSummary;
    title: string;
    text: string;
}

export default function Legal({ store, title, text }: Props) {
    return (
        <StoreLayout store={store} title={title}>
            <article className="mx-auto max-w-3xl">
                <h1 className="mb-6 text-2xl font-semibold tracking-tight">{title}</h1>
                <div className="text-sm leading-relaxed whitespace-pre-line text-zinc-700">{text}</div>
            </article>
        </StoreLayout>
    );
}
