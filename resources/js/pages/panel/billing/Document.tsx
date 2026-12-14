import { Link } from '@inertiajs/react';

import { Button } from '@/components/ui/Button';
import { ErrorState } from '@/components/ui/ErrorState';
import { Skeleton } from '@/components/ui/Skeleton';
import { useJsonResource } from '@/hooks/useJsonResource';
import PanelLayout from '@/layouts/PanelLayout';
import {
    credit_note_reason_labels,
    identity_document_labels,
    sales_document_labels,
    sunat_status_labels,
} from '@/lib/billing';
import { format_day, format_money } from '@/lib/format';
import type { SalesDocument } from '@/types/billing';

interface Props {
    document_id: number;
    full_number: string;
}

export default function DocumentShow({ document_id, full_number }: Props) {
    const {
        data: document,
        error,
        reload,
    } = useJsonResource<SalesDocument>(`/panel/api/sales-documents/${document_id}`);

    return (
        <PanelLayout
            title={full_number}
            actions={
                document && (
                    <div className="flex items-center gap-3 print:hidden">
                        <Link
                            href={`/panel/pedidos/${document.order_id}`}
                            className="text-sm text-zinc-600 hover:text-zinc-900"
                        >
                            ← Pedido
                        </Link>
                        <Button onClick={() => window.print()}>Imprimir</Button>
                    </div>
                )
            }
        >
            {error ? (
                <ErrorState message={error} on_retry={reload} />
            ) : !document?.snapshot ? (
                <Skeleton className="mx-auto h-[480px] max-w-3xl rounded-xl" />
            ) : (
                <article className="mx-auto max-w-3xl rounded-xl border border-zinc-200 bg-white p-8 text-sm print:border-0 print:p-0">
                    {document.voided_at && (
                        <p className="mb-6 rounded-md bg-red-50 px-3 py-2 text-center font-semibold text-red-700">
                            ANULADO — {document.void_reason}
                        </p>
                    )}
                    <header className="flex flex-wrap items-start justify-between gap-6 border-b border-zinc-200 pb-6">
                        <div>
                            <p className="text-lg font-semibold">{document.snapshot.issuer.name}</p>
                            {document.snapshot.issuer.ruc && (
                                <p className="text-zinc-600">RUC {document.snapshot.issuer.ruc}</p>
                            )}
                            {document.snapshot.issuer.address && (
                                <p className="text-zinc-600">{document.snapshot.issuer.address}</p>
                            )}
                        </div>
                        <div className="rounded-lg border border-zinc-300 px-4 py-3 text-center">
                            <p className="text-xs font-semibold tracking-wide text-zinc-500 uppercase">
                                {sales_document_labels[document.document_type]}
                            </p>
                            <p className="mt-1 text-lg font-semibold tabular-nums">{document.full_number}</p>
                            <p className="text-xs text-zinc-500">Emitida el {format_day(document.issue_date)}</p>
                        </div>
                    </header>

                    {document.credits && (
                        <section className="border-b border-zinc-200 py-4 text-sm">
                            <p>
                                Modifica: {sales_document_labels[document.credits.document_type]}{' '}
                                <strong>{document.credits.full_number}</strong>
                            </p>
                            <p className="text-zinc-600">
                                Motivo: {credit_note_reason_labels[document.credits.reason]} —{' '}
                                {document.credits.description}
                            </p>
                        </section>
                    )}

                    <section className="grid gap-4 border-b border-zinc-200 py-6 sm:grid-cols-2">
                        <div>
                            <p className="text-xs text-zinc-500">Destinatario</p>
                            <p className="font-medium">{document.snapshot.receiver.name}</p>
                            <p className="text-zinc-600">
                                {identity_document_labels[document.snapshot.receiver.document_type] ??
                                    document.snapshot.receiver.document_type}{' '}
                                {document.snapshot.receiver.document_number} · {document.snapshot.receiver.phone}
                            </p>
                        </div>
                        <div>
                            <p className="text-xs text-zinc-500">Pedido</p>
                            <p className="font-medium">{document.snapshot.order_number}</p>
                        </div>
                        {document.snapshot.receiver.address && (
                            <div className="sm:col-span-2">
                                <p className="text-xs text-zinc-500">Dirección de entrega</p>
                                <p>
                                    {document.snapshot.receiver.address}
                                    {document.snapshot.receiver.district && `, ${document.snapshot.receiver.district}`}
                                </p>
                                {document.snapshot.receiver.reference && (
                                    <p className="text-zinc-600">Referencia: {document.snapshot.receiver.reference}</p>
                                )}
                                {document.snapshot.receiver.delivery_date && (
                                    <p className="text-zinc-600">
                                        Entrega: {format_day(document.snapshot.receiver.delivery_date)}
                                        {document.snapshot.receiver.delivery_window &&
                                            `, ${document.snapshot.receiver.delivery_window}`}
                                    </p>
                                )}
                            </div>
                        )}
                    </section>

                    <table className="mt-6 w-full text-left">
                        <thead className="border-b border-zinc-200 text-xs text-zinc-500 uppercase">
                            <tr>
                                <th className="py-2 font-medium">Cant.</th>
                                <th className="py-2 font-medium">Descripción</th>
                                <th className="py-2 text-right font-medium">P. unit.</th>
                                <th className="py-2 text-right font-medium">Importe</th>
                            </tr>
                        </thead>
                        <tbody>
                            {document.snapshot.lines.map((line, index) => (
                                <tr key={index} className="border-b border-zinc-100">
                                    <td className="py-2 tabular-nums">{line.quantity}</td>
                                    <td className="py-2">
                                        {line.description}
                                        {line.sku && (
                                            <span className="block text-xs text-zinc-500">SKU {line.sku}</span>
                                        )}
                                    </td>
                                    <td className="py-2 text-right tabular-nums">{format_money(line.unit_price)}</td>
                                    <td className="py-2 text-right tabular-nums">{format_money(line.line_total)}</td>
                                </tr>
                            ))}
                        </tbody>
                        <tfoot>
                            <tr>
                                <td colSpan={3} className="pt-3 text-right font-semibold">
                                    Total
                                </td>
                                <td className="pt-3 text-right font-semibold tabular-nums">
                                    {format_money(document.total)}
                                </td>
                            </tr>
                        </tfoot>
                    </table>

                    {document.sunat_status && (
                        <p className="mt-6 text-xs text-zinc-600">
                            Estado SUNAT: {sunat_status_labels[document.sunat_status]}
                            {document.provider_message && ` — ${document.provider_message}`}
                            {document.provider_link && (
                                <>
                                    {' · '}
                                    <a
                                        href={document.provider_link}
                                        target="_blank"
                                        rel="noreferrer"
                                        className="text-sky-700 hover:underline print:hidden"
                                    >
                                        Representación impresa oficial en Nubefact
                                    </a>
                                </>
                            )}
                        </p>
                    )}
                    <footer className="mt-10 grid gap-8 text-xs text-zinc-500 sm:grid-cols-2">
                        <p className="border-t border-zinc-300 pt-2">Despachado por</p>
                        <p className="border-t border-zinc-300 pt-2">Recibí conforme</p>
                        {document.document_type === 'internal_dispatch_note' && (
                            <p className="sm:col-span-2">
                                Documento interno de despacho. No es comprobante de pago ni guía de remisión
                                electrónica.
                            </p>
                        )}
                    </footer>
                </article>
            )}
        </PanelLayout>
    );
}
