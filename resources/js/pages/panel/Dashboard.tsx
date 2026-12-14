import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { CardSkeleton } from '@/components/ui/Skeleton';
import { useJsonResource } from '@/hooks/useJsonResource';
import PanelLayout from '@/layouts/PanelLayout';
import { format_money } from '@/lib/format';
import { delivery_status_labels, order_status_labels } from '@/lib/labels';
import type { SharedProps } from '@/types';
import type { SalesWidget } from '@/types/reports';
import type { DeliveryStatus, OrderStatus } from '@/types/store';
import type { TaskStats } from '@/types/tasks';

interface LeadsWidget {
    new_this_week: number;
    follow_ups_due: number;
    open: number;
}

interface OpportunitiesWidget {
    open: number;
    open_amount: string;
    won_this_month: number;
    won_amount_this_month: string;
}

export default function Dashboard() {
    const { auth } = usePage<SharedProps>().props;
    const permissions = auth?.permissions ?? [];
    const sees_crm = permissions.includes('view_crm');
    const sees_orders = permissions.includes('view_orders');
    const sees_tasks = permissions.includes('view_tasks');
    const sees_reports = permissions.includes('view_reports');
    const sees_deliveries = permissions.includes('view_deliveries');

    return (
        <PanelLayout title="Dashboard">
            <div className="mb-6 rounded-xl border border-zinc-200 bg-white p-6">
                <p className="text-sm text-zinc-500">Bienvenido</p>
                <p className="mt-1 text-xl font-semibold tracking-tight">{auth?.user.name}</p>
                {!sees_crm && !sees_orders && !sees_tasks && !sees_deliveries && (
                    <p className="mt-4 text-sm text-zinc-600">
                        Tus indicadores aparecerán aquí a medida que se activen los módulos.
                    </p>
                )}
            </div>

            <div className="grid gap-6 lg:grid-cols-2">
                {sees_reports && <SalesCard />}
                {sees_tasks && <TasksCard />}
                {sees_crm && <LeadsCard />}
                {sees_crm && <OpportunitiesCard />}
                {sees_orders && <OrdersCard />}
                {sees_deliveries && <DeliveriesCard />}
            </div>
        </PanelLayout>
    );
}

function Widget({ title, href, children }: { title: string; href: string; children: ReactNode }) {
    return (
        <section className="rounded-xl border border-zinc-200 bg-white p-5">
            <header className="mb-4 flex items-center justify-between">
                <h2 className="text-sm font-semibold text-zinc-900">{title}</h2>
                <Link href={href} className="text-xs text-zinc-500 hover:text-zinc-900">
                    Ver todo →
                </Link>
            </header>
            {children}
        </section>
    );
}

function Metric({ label, value, tone = 'text-zinc-900' }: { label: string; value: ReactNode; tone?: string }) {
    return (
        <div>
            <dt className="text-xs text-zinc-500">{label}</dt>
            <dd className={`mt-1 text-2xl font-semibold tabular-nums ${tone}`}>{value}</dd>
        </div>
    );
}

function WidgetBody<T>({
    resource,
    children,
}: {
    resource: { data: T | null; error: string | null };
    children: (data: T) => ReactNode;
}) {
    if (resource.error) return <p className="text-sm text-red-600">{resource.error}</p>;
    if (!resource.data) return <CardSkeleton />;
    return children(resource.data);
}

function SalesCard() {
    const resource = useJsonResource<SalesWidget>('/panel/api/dashboard/sales');

    return (
        <Widget title="Ventas cobradas" href="/panel/reportes">
            <WidgetBody resource={resource}>
                {(sales) => (
                    <dl className="grid grid-cols-2 gap-4">
                        <Metric
                            label={`Hoy (${sales.today_orders} ${sales.today_orders === 1 ? 'pedido' : 'pedidos'})`}
                            value={format_money(sales.today_revenue)}
                        />
                        <Metric
                            label={`Este mes (${sales.month_orders} ${sales.month_orders === 1 ? 'pedido' : 'pedidos'})`}
                            value={format_money(sales.month_revenue)}
                            tone="text-emerald-700"
                        />
                    </dl>
                )}
            </WidgetBody>
        </Widget>
    );
}

function LeadsCard() {
    const resource = useJsonResource<LeadsWidget>('/panel/api/dashboard/leads');

    return (
        <Widget title="Prospectos" href="/panel/prospectos">
            <WidgetBody resource={resource}>
                {(leads) => (
                    <dl className="grid grid-cols-3 gap-4">
                        <Metric label="Nuevos (7 días)" value={leads.new_this_week} />
                        <Metric
                            label="Seguimientos para hoy"
                            value={leads.follow_ups_due}
                            tone={leads.follow_ups_due > 0 ? 'text-red-600' : 'text-zinc-900'}
                        />
                        <Metric label="Abiertos" value={leads.open} />
                    </dl>
                )}
            </WidgetBody>
        </Widget>
    );
}

function OpportunitiesCard() {
    const resource = useJsonResource<OpportunitiesWidget>('/panel/api/dashboard/opportunities');

    return (
        <Widget title="Oportunidades" href="/panel/oportunidades">
            <WidgetBody resource={resource}>
                {(opportunities) => (
                    <dl className="grid grid-cols-2 gap-4">
                        <Metric
                            label={`Abiertas (${opportunities.open})`}
                            value={format_money(opportunities.open_amount)}
                        />
                        <Metric
                            label={`Ganadas este mes (${opportunities.won_this_month})`}
                            value={format_money(opportunities.won_amount_this_month)}
                            tone="text-emerald-700"
                        />
                    </dl>
                )}
            </WidgetBody>
        </Widget>
    );
}

function OrdersCard() {
    const resource = useJsonResource<{ status: OrderStatus; count: number }[]>('/panel/api/dashboard/orders');

    return (
        <Widget title="Pedidos en curso" href="/panel/pedidos">
            <WidgetBody resource={resource}>
                {(counts) => (
                    <dl className="grid grid-cols-2 gap-4 sm:grid-cols-5">
                        {counts.map(({ status, count }) => (
                            <Metric key={status} label={order_status_labels[status]} value={count} />
                        ))}
                    </dl>
                )}
            </WidgetBody>
        </Widget>
    );
}

function DeliveriesCard() {
    const resource = useJsonResource<{ status: DeliveryStatus; count: number }[]>('/panel/api/dashboard/deliveries');

    return (
        <Widget title="Entregas de hoy" href="/panel/entregas">
            <WidgetBody resource={resource}>
                {(counts) => (
                    <dl className="grid grid-cols-2 gap-4 sm:grid-cols-5">
                        {counts.map(({ status, count }) => (
                            <Metric
                                key={status}
                                label={delivery_status_labels[status]}
                                value={count}
                                tone={status === 'failed' && count > 0 ? 'text-red-600' : 'text-zinc-900'}
                            />
                        ))}
                    </dl>
                )}
            </WidgetBody>
        </Widget>
    );
}

function TasksCard() {
    const resource = useJsonResource<TaskStats>('/panel/api/tasks/stats');

    return (
        <Widget title="Tareas" href="/panel/tareas">
            <WidgetBody resource={resource}>
                {(tasks) => (
                    <dl className="grid grid-cols-3 gap-4">
                        <Metric label="Pendientes" value={tasks.open} />
                        <Metric
                            label="Vencidas"
                            value={tasks.overdue}
                            tone={tasks.overdue > 0 ? 'text-red-600' : 'text-zinc-900'}
                        />
                        <Metric label="Completadas esta semana" value={tasks.done_this_week} tone="text-emerald-700" />
                    </dl>
                )}
            </WidgetBody>
        </Widget>
    );
}
