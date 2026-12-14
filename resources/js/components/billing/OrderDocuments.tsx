import { Link } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { ErrorState } from '@/components/ui/ErrorState';
import { Field, TextField, input_class } from '@/components/ui/Field';
import { Skeleton } from '@/components/ui/Skeleton';
import { useJsonResource } from '@/hooks/useJsonResource';
import { useSubmit } from '@/hooks/useSubmit';
import {
    credit_note_reason_labels,
    sales_document_labels,
    sunat_status_labels,
    sunat_status_tones,
    void_status_labels,
    void_status_tones,
} from '@/lib/billing';
import { lima_today } from '@/lib/crm';
import { format_date_time, format_money } from '@/lib/format';
import { first_error, form_text, request_json } from '@/lib/http';
import type { CreditNoteReason, SalesDocument, SalesDocumentType } from '@/types/billing';
import type { OrderStatus } from '@/types/store';

interface Props {
    order_id: number;
    order_status: OrderStatus;
    receipt_type: 'boleta' | 'factura';
    can_manage: boolean;
}

const issuable_statuses: OrderStatus[] = ['paid', 'preparing', 'ready_for_delivery', 'out_for_delivery', 'delivered'];

/** Not voided and not rejected by SUNAT: it still counts for the order. */
function is_standing(document: SalesDocument): boolean {
    return !document.voided_at && document.sunat_status !== 'rejected';
}

export function OrderDocuments({ order_id, order_status, receipt_type, can_manage }: Props) {
    const url = `/panel/api/orders/${order_id}/documents`;
    const { data: documents, error, reload } = useJsonResource<SalesDocument[]>(url);
    const { errors, form_error, is_saving, submit } = useSubmit();
    const [is_writing_guide, set_is_writing_guide] = useState(false);

    // An invoice or receipt a standing credit note undoes no longer holds the sale.
    const credit_notes = new Map(
        (documents ?? [])
            .filter((document) => document.document_type === 'credit_note' && is_standing(document))
            .map((note) => [note.related_document_id, note.full_number]),
    );
    const has = (types: SalesDocumentType[]) =>
        documents?.some(
            (document) =>
                types.includes(document.document_type) && is_standing(document) && !credit_notes.has(document.id),
        ) ?? false;
    const sale_document: SalesDocumentType = receipt_type === 'factura' ? 'invoice' : 'receipt';
    const can_issue = can_manage && !!documents && issuable_statuses.includes(order_status);

    const issue = (document_type: SalesDocumentType) =>
        submit(async () => {
            await request_json('POST', url, { body: { document_type } });
            reload();
        }, 'No se pudo emitir el documento.');

    return (
        <section className="rounded-xl border border-zinc-200 bg-white p-5">
            <h2 className="mb-3 text-sm font-semibold text-zinc-900">Documentos</h2>
            {error ? (
                <ErrorState message={error} on_retry={reload} />
            ) : !documents ? (
                <Skeleton className="h-12 w-full" />
            ) : (
                <>
                    {documents.length === 0 && <p className="text-sm text-zinc-500">Aún no hay documentos.</p>}
                    <ul className="flex flex-col divide-y divide-zinc-100">
                        {documents.map((document) => (
                            <DocumentRow
                                key={document.id}
                                document={document}
                                credited_by={credit_notes.get(document.id) ?? null}
                                can_manage={can_manage}
                                on_change={reload}
                            />
                        ))}
                    </ul>
                </>
            )}

            {can_issue && (
                <div className="mt-3 flex flex-col gap-2">
                    {!has(['receipt', 'invoice']) && (
                        <Button size="sm" onClick={() => void issue(sale_document)} disabled={is_saving}>
                            {is_saving
                                ? 'Emitiendo…'
                                : `Emitir ${receipt_type === 'factura' ? 'factura' : 'boleta'} electrónica`}
                        </Button>
                    )}
                    {!has(['delivery_guide']) && !is_writing_guide && (
                        <Button variant="secondary" size="sm" onClick={() => set_is_writing_guide(true)}>
                            Emitir guía de remisión
                        </Button>
                    )}
                    {!has(['internal_dispatch_note']) && (
                        <Button
                            variant="secondary"
                            size="sm"
                            onClick={() => void issue('internal_dispatch_note')}
                            disabled={is_saving}
                        >
                            Emitir nota interna de despacho
                        </Button>
                    )}
                    {(first_error(errors, 'document_type') ?? form_error) && (
                        <p role="alert" className="text-xs text-red-600">
                            {first_error(errors, 'document_type') ?? form_error}
                        </p>
                    )}
                </div>
            )}

            {is_writing_guide && (
                <GuideForm
                    order_id={order_id}
                    on_cancel={() => set_is_writing_guide(false)}
                    on_issued={() => {
                        set_is_writing_guide(false);
                        reload();
                    }}
                />
            )}

            <p className="mt-3 text-xs text-zinc-500">
                Boletas, facturas, notas de crédito y guías se envían a SUNAT por Nubefact. La nota interna solo sirve
                para el despacho.
            </p>
        </section>
    );
}

function DocumentRow({
    document,
    credited_by,
    can_manage,
    on_change,
}: {
    document: SalesDocument;
    credited_by: string | null;
    can_manage: boolean;
    on_change: () => void;
}) {
    const [is_voiding, set_is_voiding] = useState(false);
    const [correction, set_correction] = useState<'low_notice' | 'credit_note' | null>(null);
    const { errors, form_error, is_saving, submit } = useSubmit();
    const awaits_void = document.void_status === 'pending' || document.void_status === 'error';
    const awaits_provider =
        awaits_void || document.sunat_status === 'pending_submission' || document.sunat_status === 'error';
    const can_correct = can_manage && document.is_correctable && !credited_by;

    const void_document = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const reason = form_text(new FormData(event.currentTarget), 'reason');

        void submit(async () => {
            await request_json('POST', `/panel/api/sales-documents/${document.id}/void`, { body: { reason } });
            set_is_voiding(false);
            on_change();
        }, 'No se pudo anular el documento.');
    };

    const send_low_notice = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const reason = form_text(new FormData(event.currentTarget), 'reason');

        void submit(async () => {
            await request_json('POST', `/panel/api/sales-documents/${document.id}/void`, { body: { reason } });
            set_correction(null);
            on_change();
        }, 'No se pudo enviar la baja.');
    };

    const issue_credit_note = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const data = new FormData(event.currentTarget);

        void submit(async () => {
            await request_json('POST', `/panel/api/sales-documents/${document.id}/credit-notes`, {
                body: { reason: form_text(data, 'reason'), description: form_text(data, 'description') },
            });
            set_correction(null);
            on_change();
        }, 'No se pudo emitir la nota de crédito.');
    };

    const resubmit = () =>
        submit(async () => {
            await request_json('POST', `/panel/api/sales-documents/${document.id}/submission`);
            on_change();
        }, 'No se pudo consultar a Nubefact.');

    const file_url = (kind: string) => `/panel/api/sales-documents/${document.id}/file?kind=${kind}`;

    return (
        <li className="py-2.5 text-sm">
            <div className="flex items-start justify-between gap-2">
                <div>
                    <Link
                        href={`/panel/documentos/${document.id}`}
                        className="font-medium text-zinc-900 hover:underline"
                    >
                        {document.full_number}
                    </Link>
                    <span className="block text-xs text-zinc-500">
                        {sales_document_labels[document.document_type]} · {format_money(document.total)}
                    </span>
                    <span className="block text-xs text-zinc-500">
                        {format_date_time(document.created_at)} · {document.creator_name ?? 'Sistema'}
                    </span>
                </div>
                <div className="flex flex-col items-end gap-1">
                    {document.voided_at && <Badge label="Anulado" tone="bg-red-50 text-red-700" />}
                    {document.void_status && document.void_status !== 'accepted' && (
                        <Badge
                            label={void_status_labels[document.void_status]}
                            tone={void_status_tones[document.void_status]}
                        />
                    )}
                    {document.sunat_status && (
                        <Badge
                            label={sunat_status_labels[document.sunat_status]}
                            tone={sunat_status_tones[document.sunat_status]}
                        />
                    )}
                </div>
            </div>
            {document.credits && (
                <p className="mt-1 text-xs text-zinc-600">
                    Corrige {document.credits.full_number} · {credit_note_reason_labels[document.credits.reason]}:{' '}
                    {document.credits.description}
                </p>
            )}
            {credited_by && (
                <p className="mt-1 text-xs text-zinc-600">Corregido con la nota de crédito {credited_by}.</p>
            )}
            {document.provider_message && <p className="mt-1 text-xs text-zinc-600">{document.provider_message}</p>}
            {document.void_message && <p className="mt-1 text-xs text-zinc-600">Baja: {document.void_message}</p>}
            {(document.provider_link || document.has_pdf || document.has_xml || document.has_cdr) && (
                <p className="mt-1 flex flex-wrap gap-3 text-xs">
                    {document.provider_link && (
                        <a
                            href={document.provider_link}
                            target="_blank"
                            rel="noreferrer"
                            className="text-sky-700 hover:underline"
                        >
                            Ver en Nubefact
                        </a>
                    )}
                    {document.has_pdf && (
                        <a href={file_url('pdf')} className="text-sky-700 hover:underline">
                            PDF
                        </a>
                    )}
                    {document.has_xml && (
                        <a href={file_url('xml')} className="text-sky-700 hover:underline">
                            XML
                        </a>
                    )}
                    {document.has_cdr && (
                        <a href={file_url('cdr')} className="text-sky-700 hover:underline">
                            CDR
                        </a>
                    )}
                </p>
            )}
            {document.voided_at && (
                <p className="mt-1 text-xs text-zinc-500">
                    Anulado por {document.voider_name ?? 'alguien'}: {document.void_reason}
                </p>
            )}
            {can_manage && awaits_provider && (
                <Button
                    variant="secondary"
                    size="sm"
                    className="mt-2"
                    onClick={() => void resubmit()}
                    disabled={is_saving}
                >
                    {is_saving
                        ? 'Consultando…'
                        : document.sunat_status === 'error' || document.void_status === 'error'
                          ? 'Reintentar envío'
                          : 'Consultar estado'}
                </Button>
            )}
            {can_correct && correction === null && (
                <div className="mt-1 -ml-2 flex gap-1">
                    <Button variant="ghost" size="sm" onClick={() => set_correction('low_notice')}>
                        Dar de baja
                    </Button>
                    <Button variant="ghost" size="sm" onClick={() => set_correction('credit_note')}>
                        Nota de crédito
                    </Button>
                </div>
            )}
            {can_correct && correction === 'low_notice' && (
                <form onSubmit={send_low_notice} className="mt-2 flex flex-col gap-2 rounded-lg bg-zinc-50 p-3">
                    <Field
                        label="Motivo de la baja"
                        hint="SUNAT solo acepta la baja dentro de su plazo; si ya pasó, emite una nota de crédito."
                        error={first_error(errors, 'reason')}
                    >
                        <input name="reason" maxLength={100} className={input_class} />
                    </Field>
                    <div className="flex justify-end gap-2">
                        <Button variant="ghost" size="sm" onClick={() => set_correction(null)}>
                            Cancelar
                        </Button>
                        <Button type="submit" variant="danger" size="sm" disabled={is_saving}>
                            {is_saving ? 'Enviando…' : 'Enviar baja a SUNAT'}
                        </Button>
                    </div>
                </form>
            )}
            {can_correct && correction === 'credit_note' && (
                <form onSubmit={issue_credit_note} className="mt-2 flex flex-col gap-2 rounded-lg bg-zinc-50 p-3">
                    <Field label="Motivo" error={first_error(errors, 'reason')}>
                        <select name="reason" defaultValue="operation_cancelled" className={input_class}>
                            {(Object.entries(credit_note_reason_labels) as [CreditNoteReason, string][])
                                .filter(([value]) => value !== 'ruc_error' || document.document_type === 'invoice')
                                .map(([value, label]) => (
                                    <option key={value} value={value}>
                                        {label}
                                    </option>
                                ))}
                        </select>
                    </Field>
                    <Field label="Descripción" error={first_error(errors, 'description')}>
                        <input name="description" maxLength={250} className={input_class} />
                    </Field>
                    {first_error(errors, 'document_type') && (
                        <p className="text-xs text-red-600">{first_error(errors, 'document_type')}</p>
                    )}
                    <p className="text-xs text-zinc-500">
                        La nota de crédito anula el comprobante completo por {format_money(document.total)} y deja el
                        pedido listo para emitir uno nuevo.
                    </p>
                    <div className="flex justify-end gap-2">
                        <Button variant="ghost" size="sm" onClick={() => set_correction(null)}>
                            Cancelar
                        </Button>
                        <Button type="submit" size="sm" disabled={is_saving}>
                            {is_saving ? 'Emitiendo…' : 'Emitir nota de crédito'}
                        </Button>
                    </div>
                </form>
            )}
            {can_manage && !document.voided_at && document.document_type === 'internal_dispatch_note' && (
                <>
                    {is_voiding ? (
                        <form onSubmit={void_document} className="mt-2 flex flex-col gap-2">
                            <Field label="Motivo de la anulación" error={first_error(errors, 'reason')}>
                                <input name="reason" maxLength={300} className={input_class} />
                            </Field>
                            <div className="flex justify-end gap-2">
                                <Button variant="ghost" size="sm" onClick={() => set_is_voiding(false)}>
                                    No anular
                                </Button>
                                <Button type="submit" variant="danger" size="sm" disabled={is_saving}>
                                    Anular
                                </Button>
                            </div>
                        </form>
                    ) : (
                        <Button variant="ghost" size="sm" className="mt-1 -ml-2" onClick={() => set_is_voiding(true)}>
                            Anular
                        </Button>
                    )}
                </>
            )}
            {form_error && <p className="mt-1 text-xs text-red-600">{form_error}</p>}
        </li>
    );
}

function GuideForm({
    order_id,
    on_cancel,
    on_issued,
}: {
    order_id: number;
    on_cancel: () => void;
    on_issued: () => void;
}) {
    const { errors, form_error, is_saving, submit } = useSubmit();
    const [transport_mode, set_transport_mode] = useState<'public' | 'private'>('private');

    const save = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        if (is_saving) return;
        const data = new FormData(event.currentTarget);
        const text = (name: string) => form_text(data, name) || null;

        void submit(async () => {
            await request_json('POST', `/panel/api/orders/${order_id}/delivery-guides`, {
                body: {
                    transfer_start_date: text('transfer_start_date'),
                    gross_weight_kg: text('gross_weight_kg'),
                    packages: Number(form_text(data, 'packages') || 0),
                    transport_mode,
                    vehicle_plate: text('vehicle_plate'),
                    carrier_ruc: text('carrier_ruc'),
                    carrier_name: text('carrier_name'),
                    driver_dni: text('driver_dni'),
                    driver_first_name: text('driver_first_name'),
                    driver_last_name: text('driver_last_name'),
                    driver_license: text('driver_license'),
                    arrival_ubigeo: text('arrival_ubigeo'),
                    arrival_address: text('arrival_address'),
                },
            });
            on_issued();
        }, 'No se pudo emitir la guía.');
    };

    return (
        <form onSubmit={save} className="mt-4 grid gap-3 rounded-lg bg-zinc-50 p-4">
            <p className="text-sm font-medium text-zinc-900">Guía de remisión (remitente) · motivo: venta</p>
            <div className="grid gap-3 sm:grid-cols-3">
                <TextField
                    name="transfer_start_date"
                    label="Inicio del traslado"
                    type="date"
                    min={lima_today()}
                    default_value={lima_today()}
                    error={first_error(errors, 'transfer_start_date')}
                />
                <TextField
                    name="gross_weight_kg"
                    label="Peso bruto (kg)"
                    type="number"
                    step="0.001"
                    min="0"
                    error={first_error(errors, 'gross_weight_kg')}
                />
                <TextField
                    name="packages"
                    label="Bultos"
                    type="number"
                    min="1"
                    default_value={1}
                    error={first_error(errors, 'packages')}
                />
            </div>
            <Field label="Transporte" error={first_error(errors, 'transport_mode')}>
                <select
                    value={transport_mode}
                    onChange={(event) => set_transport_mode(event.target.value as 'public' | 'private')}
                    className={input_class}
                >
                    <option value="private">Privado (vehículo propio)</option>
                    <option value="public">Público (empresa de transporte)</option>
                </select>
            </Field>
            <TextField
                name="vehicle_plate"
                label="Placa del vehículo"
                placeholder="ABC-123"
                error={first_error(errors, 'vehicle_plate')}
            />
            {transport_mode === 'public' ? (
                <div className="grid gap-3 sm:grid-cols-2">
                    <TextField
                        name="carrier_ruc"
                        label="RUC del transportista"
                        error={first_error(errors, 'carrier_ruc')}
                    />
                    <TextField
                        name="carrier_name"
                        label="Razón social del transportista"
                        error={first_error(errors, 'carrier_name')}
                    />
                </div>
            ) : (
                <div className="grid gap-3 sm:grid-cols-2">
                    <TextField name="driver_dni" label="DNI del conductor" error={first_error(errors, 'driver_dni')} />
                    <TextField name="driver_license" label="Licencia" error={first_error(errors, 'driver_license')} />
                    <TextField
                        name="driver_first_name"
                        label="Nombres"
                        error={first_error(errors, 'driver_first_name')}
                    />
                    <TextField
                        name="driver_last_name"
                        label="Apellidos"
                        error={first_error(errors, 'driver_last_name')}
                    />
                </div>
            )}
            <div className="grid gap-3 sm:grid-cols-[140px_1fr]">
                <TextField
                    name="arrival_ubigeo"
                    label="Ubigeo de llegada"
                    placeholder="150122"
                    error={first_error(errors, 'arrival_ubigeo')}
                />
                <TextField
                    name="arrival_address"
                    label="Dirección de llegada"
                    placeholder="Vacío: la dirección de entrega del pedido"
                    error={first_error(errors, 'arrival_address')}
                />
            </div>
            <div className="flex items-center justify-end gap-2">
                {form_error && <p className="mr-auto text-sm text-red-600">{form_error}</p>}
                <Button variant="ghost" size="sm" onClick={on_cancel}>
                    Cancelar
                </Button>
                <Button type="submit" size="sm" disabled={is_saving}>
                    {is_saving ? 'Emitiendo…' : 'Emitir guía'}
                </Button>
            </div>
        </form>
    );
}
