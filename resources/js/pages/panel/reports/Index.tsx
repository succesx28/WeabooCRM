import { Link } from '@inertiajs/react';
import { useState } from 'react';
import type { ReactNode } from 'react';

import { CardSkeleton, Skeleton } from '@/components/ui/Skeleton';
import { useJsonResource } from '@/hooks/useJsonResource';
import PanelLayout from '@/layouts/PanelLayout';
import { format_money } from '@/lib/format';
import { order_status_labels } from '@/lib/labels';
import { lima_today } from '@/lib/reports';
import type { CustomerSales, DaySales, ProductSales, SalesSummary } from '@/types/reports';

interface Period {
    from: string;
    to: string;
}

function shift_days(day: string, days: number): string {
    const date = new Date(`${day}T00:00:00Z`);
    date.setUTCDate(date.getUTCDate() + days);
    return date.toISOString().slice(0, 10);
}

function presets(): { label: string; period: Period }[] {
    const today = lima_today();
    const month_start = `${today.slice(0, 8)}01`;
    const last_month_end = shift_days(month_start, -1);

    return [
        { label: 'Este mes', period: { from: month_start, to: today } },
        { label: 'Últimos 7 días', period: { from: shift_days(today, -6), to: today } },
        { label: 'Últimos 30 días', period: { from: shift_days(today, -29), to: today } },
        { label: 'Mes anterior', period: { from: `${last_month_end.slice(0, 8)}01`, to: last_month_end } },
    ];
}

export default function ReportsIndex() {
    const [period, set_period] = useState<Period>(() => presets()[0].period);
    const query = `from=${period.from}&to=${period.to}`;

    return (
        <PanelLayout title="Reportes">
            <div className="mb-6 flex flex-wrap items-end gap-3 rounded-xl border border-zinc-200 bg-white p-4">
                <label className="flex flex-col gap-1 text-xs text-zinc-500">
                    Desde
                    <input
                        type="date"
                        value={period.from}
                        max={period.to}
                        onChange={(event) => event.target.value && set_period({ ...period, from: event.target.value })}
                        className="rounded-md border border-zinc-300 px-2 py-1.5 text-sm text-zinc-900"
                    />
                </label>
                <label className="flex flex-col gap-1 text-xs text-zinc-500">
                    Hasta
                    <input
                        type="date"
                        value={period.to}
                        min={period.from}
                        onChange={(event) => event.target.value && set_period({ ...period, to: event.target.value })}
                        className="rounded-md border border-zinc-300 px-2 py-1.5 text-sm text-zinc-900"
                    />
                </label>
                <div className="flex flex-wrap gap-2">
                    {presets().map((preset) => {
                        const is_active = preset.period.from === period.from && preset.period.to === period.to;
                        return (
                            <button
                                key={preset.label}
                                type="button"
                                onClick={() => set_period(preset.period)}
                                className={`rounded-md border px-3 py-1.5 text-sm ${
                                    is_active
                                        ? 'border-zinc-900 bg-zinc-900 text-white'
                                        : 'border-zinc-300 bg-white text-zinc-700 hover:bg-zinc-50'
                                }`}
                            >
                                {preset.label}
                            </button>
                        );
                    })}
                </div>
                <a
                    href={`/panel/api/reports/sales-export?${query}`}
                    className="ml-auto rounded-md border border-zinc-300 bg-white px-3 py-1.5 text-sm text-zinc-700 hover:bg-zinc-50"
                >
                    Descargar CSV
                </a>
                <p className="w-full text-xs text-zinc-500">
                    Se cuentan las ventas cobradas (pago confirmado), por la fecha del pedido en hora de Lima. Máximo un
                    año por consulta.
                </p>
            </div>

            <SummaryCards query={query} />

            <div className="mt-6">
                <DailySalesCard query={query} />
            </div>

            <div className="mt-6 grid gap-6 lg:grid-cols-2">
                <TopProductsCard query={query} />
                <TopCustomersCard query={query} />
            </div>
        </PanelLayout>
    );
}

function Card({ title, children }: { title: string; children: ReactNode }) {
    return (
        <section className="rounded-xl border border-zinc-200 bg-white p-5">
            <h2 className="mb-4 text-sm font-semibold text-zinc-900">{title}</h2>
            {children}
        </section>
    );
}

function Loaded<T>({
    resource,
    skeleton,
    children,
}: {
    resource: { data: T | null; error: string | null; is_loading: boolean };
    skeleton: ReactNode;
    children: (data: T) => ReactNode;
}) {
    if (resource.error) return <p className="text-sm text-red-600">{resource.error}</p>;
    if (!resource.data) return <>{skeleton}</>;
    return <div className={resource.is_loading ? 'opacity-60 transition-opacity' : ''}>{children(resource.data)}</div>;
}

function SummaryCards({ query }: { query: string }) {
    const resource = useJsonResource<SalesSummary>(`/panel/api/reports/sales-summary?${query}`);

    return (
        <Loaded
            resource={resource}
            skeleton={
                <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                    {Array.from({ length: 4 }, (_, index) => (
                        <CardSkeleton key={index} />
                    ))}
                </div>
            }
        >
            {(summary) => (
                <>
                    <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                        <Stat label="Ventas cobradas" value={format_money(summary.revenue)} />
                        <Stat label="Pedidos pagados" value={`${summary.paid_orders} de ${summary.orders}`} />
                        <Stat label="Ticket promedio" value={format_money(summary.average_ticket)} />
                        <Stat label="Clientes nuevos" value={summary.new_customers} />
                    </div>
                    {summary.by_status.length > 0 && (
                        <div className="mt-4 flex flex-wrap gap-2 text-xs text-zinc-600">
                            {summary.by_status.map(({ status, count }) => (
                                <span key={status} className="rounded-full bg-zinc-100 px-2.5 py-1">
                                    {order_status_labels[status]}: <strong className="tabular-nums">{count}</strong>
                                </span>
                            ))}
                        </div>
                    )}
                </>
            )}
        </Loaded>
    );
}

function Stat({ label, value }: { label: string; value: ReactNode }) {
    return (
        <div className="rounded-xl border border-zinc-200 bg-white p-5">
            <p className="text-xs text-zinc-500">{label}</p>
            <p className="mt-1 text-2xl font-semibold text-zinc-900 tabular-nums">{value}</p>
        </div>
    );
}

const short_day = new Intl.DateTimeFormat('es-PE', { day: 'numeric', month: 'short', timeZone: 'UTC' });

function label_day(day: string): string {
    return short_day.format(new Date(`${day}T00:00:00Z`));
}

function DailySalesCard({ query }: { query: string }) {
    const resource = useJsonResource<DaySales[]>(`/panel/api/reports/daily-sales?${query}`);
    const [shows_table, set_shows_table] = useState(false);

    return (
        <section className="rounded-xl border border-zinc-200 bg-white p-5">
            <header className="mb-4 flex items-center justify-between">
                <h2 className="text-sm font-semibold text-zinc-900">Ventas por día</h2>
                <button
                    type="button"
                    onClick={() => set_shows_table(!shows_table)}
                    className="text-xs text-zinc-500 hover:text-zinc-900"
                >
                    {shows_table ? 'Ver gráfico' : 'Ver tabla'}
                </button>
            </header>
            <Loaded resource={resource} skeleton={<Skeleton className="h-48 w-full" />}>
                {(days) => (shows_table ? <DailyTable days={days} /> : <DailyChart days={days} />)}
            </Loaded>
        </section>
    );
}

function DailyChart({ days }: { days: DaySales[] }) {
    const [hovered, set_hovered] = useState<number | null>(null);
    const highest = Math.max(...days.map((day) => Number(day.revenue)), 0);

    if (highest === 0) {
        return <p className="py-16 text-center text-sm text-zinc-500">No hubo ventas cobradas en este periodo.</p>;
    }

    const label_every = Math.ceil(days.length / 8);
    const active = hovered === null ? null : days[hovered];

    return (
        <div>
            <div className="mb-2 h-5 text-xs text-zinc-600" aria-live="polite">
                {active ? (
                    <>
                        <strong className="text-zinc-900">{label_day(active.day)}</strong> ·{' '}
                        {format_money(active.revenue)} · {active.orders} {active.orders === 1 ? 'pedido' : 'pedidos'}
                    </>
                ) : (
                    <>Máximo del periodo: {format_money(highest)}</>
                )}
            </div>
            <div
                className="flex h-48 items-end gap-[2px] border-b border-zinc-200"
                role="img"
                aria-label="Ventas cobradas por día"
                onMouseLeave={() => set_hovered(null)}
            >
                {days.map((day, index) => {
                    const height = (Number(day.revenue) / highest) * 100;
                    return (
                        <div
                            key={day.day}
                            className="flex h-full flex-1 items-end"
                            onMouseEnter={() => set_hovered(index)}
                            title={`${label_day(day.day)}: ${format_money(day.revenue)}`}
                        >
                            <div
                                className="w-full rounded-t"
                                style={{
                                    height: `${height}%`,
                                    minHeight: Number(day.revenue) > 0 ? 2 : 0,
                                    backgroundColor: hovered === index ? '#1b64be' : '#257de0',
                                }}
                            />
                        </div>
                    );
                })}
            </div>
            <div className="mt-1 flex gap-[2px] text-[10px] text-zinc-500">
                {days.map((day, index) => (
                    <span key={day.day} className="flex-1 truncate text-center">
                        {index % label_every === 0 ? label_day(day.day) : ''}
                    </span>
                ))}
            </div>
        </div>
    );
}

function DailyTable({ days }: { days: DaySales[] }) {
    return (
        <div className="max-h-80 overflow-y-auto">
            <table className="w-full text-left text-sm">
                <thead className="sticky top-0 bg-zinc-50 text-xs text-zinc-500 uppercase">
                    <tr>
                        <th className="px-3 py-2 font-medium">Día</th>
                        <th className="px-3 py-2 text-right font-medium">Pedidos</th>
                        <th className="px-3 py-2 text-right font-medium">Ventas</th>
                    </tr>
                </thead>
                <tbody>
                    {days.map((day) => (
                        <tr key={day.day} className="border-t border-zinc-100">
                            <td className="px-3 py-2">{label_day(day.day)}</td>
                            <td className="px-3 py-2 text-right tabular-nums">{day.orders}</td>
                            <td className="px-3 py-2 text-right tabular-nums">{format_money(day.revenue)}</td>
                        </tr>
                    ))}
                </tbody>
            </table>
        </div>
    );
}

function RankingTable({
    headers,
    rows,
    empty,
}: {
    headers: [string, string, string];
    rows: { key: number; name: ReactNode; count: ReactNode; revenue: string }[];
    empty: string;
}) {
    if (rows.length === 0) return <p className="py-8 text-center text-sm text-zinc-500">{empty}</p>;

    return (
        <table className="w-full text-left text-sm">
            <thead className="text-xs text-zinc-500 uppercase">
                <tr>
                    <th className="py-2 font-medium">{headers[0]}</th>
                    <th className="py-2 text-right font-medium">{headers[1]}</th>
                    <th className="py-2 text-right font-medium">{headers[2]}</th>
                </tr>
            </thead>
            <tbody>
                {rows.map((row) => (
                    <tr key={row.key} className="border-t border-zinc-100">
                        <td className="py-2 pr-3">{row.name}</td>
                        <td className="py-2 text-right tabular-nums">{row.count}</td>
                        <td className="py-2 text-right tabular-nums">{format_money(row.revenue)}</td>
                    </tr>
                ))}
            </tbody>
        </table>
    );
}

function TopProductsCard({ query }: { query: string }) {
    const resource = useJsonResource<ProductSales[]>(`/panel/api/reports/top-products?${query}`);

    return (
        <Card title="Productos más vendidos">
            <Loaded resource={resource} skeleton={<Skeleton className="h-40 w-full" />}>
                {(products) => (
                    <RankingTable
                        headers={['Producto', 'Unidades', 'Ventas']}
                        empty="Sin ventas en este periodo."
                        rows={products.map((product) => ({
                            key: product.product_id,
                            name: (
                                <Link
                                    href={`/panel/catalogo/productos/${product.product_id}`}
                                    className="hover:underline"
                                >
                                    {product.product_name}
                                </Link>
                            ),
                            count: Number(product.units),
                            revenue: product.revenue,
                        }))}
                    />
                )}
            </Loaded>
        </Card>
    );
}

function TopCustomersCard({ query }: { query: string }) {
    const resource = useJsonResource<CustomerSales[]>(`/panel/api/reports/top-customers?${query}`);

    return (
        <Card title="Mejores clientes">
            <Loaded resource={resource} skeleton={<Skeleton className="h-40 w-full" />}>
                {(customers) => (
                    <RankingTable
                        headers={['Cliente', 'Pedidos', 'Compras']}
                        empty="Sin ventas en este periodo."
                        rows={customers.map((customer) => ({
                            key: customer.customer_id,
                            name: (
                                <Link href={`/panel/clientes/${customer.customer_id}`} className="hover:underline">
                                    {customer.name}
                                </Link>
                            ),
                            count: customer.orders,
                            revenue: customer.revenue,
                        }))}
                    />
                )}
            </Loaded>
        </Card>
    );
}
