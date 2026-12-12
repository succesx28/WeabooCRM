import { Head, Link, router, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { role_labels } from '@/lib/labels';
import type { Permission, SharedProps } from '@/types';

interface MenuItem {
    label: string;
    href: string;
    permission: Permission;
}

interface MenuSection {
    title?: string;
    items: MenuItem[];
}

const menu: MenuSection[] = [
    { items: [{ label: 'Dashboard', href: '/panel', permission: 'view_dashboard' }] },
    { title: 'Ventas', items: [{ label: 'Pedidos', href: '/panel/pedidos', permission: 'view_orders' }] },
    {
        title: 'CRM',
        items: [
            { label: 'Clientes', href: '/panel/clientes', permission: 'view_crm' },
            { label: 'Prospectos', href: '/panel/prospectos', permission: 'view_crm' },
            { label: 'Oportunidades', href: '/panel/oportunidades', permission: 'view_crm' },
        ],
    },
    {
        title: 'Catálogo',
        items: [
            { label: 'Productos', href: '/panel/catalogo/productos', permission: 'view_catalog' },
            { label: 'Categorías', href: '/panel/catalogo/categorias', permission: 'view_catalog' },
        ],
    },
    { title: 'Organización', items: [{ label: 'Usuarios', href: '/panel/usuarios', permission: 'view_users' }] },
];

interface PanelLayoutProps {
    title: string;
    actions?: ReactNode;
    children: ReactNode;
}

export default function PanelLayout({ title, actions, children }: PanelLayoutProps) {
    const { auth, name } = usePage<SharedProps>().props;
    const permissions = auth?.permissions ?? [];
    const visible_sections = menu
        .map((section) => ({
            ...section,
            items: section.items.filter((item) => permissions.includes(item.permission)),
        }))
        .filter((section) => section.items.length > 0);

    return (
        <>
            <Head title={title} />

            <div className="flex min-h-screen bg-zinc-50 text-zinc-900">
                <aside className="hidden w-64 shrink-0 flex-col border-r border-zinc-200 bg-white md:flex">
                    <div className="border-b border-zinc-200 px-5 py-4">
                        <p className="text-sm font-semibold tracking-tight">{name}</p>
                        <TenantSwitcher />
                    </div>

                    <nav className="flex flex-1 flex-col gap-5 px-3 py-4">
                        {visible_sections.map((section, index) => (
                            <div key={section.title ?? index} className="flex flex-col gap-1">
                                {section.title && (
                                    <p className="px-2 pb-1 text-xs font-medium tracking-wide text-zinc-400 uppercase">
                                        {section.title}
                                    </p>
                                )}
                                {section.items.map((item) => (
                                    <MenuLink key={item.href} item={item} />
                                ))}
                            </div>
                        ))}
                    </nav>

                    {auth && (
                        <div className="border-t border-zinc-200 px-5 py-4 text-sm">
                            <p className="truncate font-medium">{auth.user.name}</p>
                            <p className="truncate text-zinc-500">{auth.role ? role_labels[auth.role] : ''}</p>
                            <Link
                                href="/logout"
                                method="post"
                                as="button"
                                className="mt-3 text-sm font-medium text-zinc-600 hover:text-zinc-900"
                            >
                                Cerrar sesión
                            </Link>
                        </div>
                    )}
                </aside>

                <div className="flex min-w-0 flex-1 flex-col">
                    <header className="flex items-center justify-between gap-4 border-b border-zinc-200 bg-white px-6 py-4">
                        <h1 className="text-lg font-semibold tracking-tight">{title}</h1>
                        {actions}
                    </header>
                    <main className="flex-1 p-6">{children}</main>
                </div>
            </div>
        </>
    );
}

function MenuLink({ item }: { item: MenuItem }) {
    const { url } = usePage();
    const is_active = url === item.href || (item.href !== '/panel' && url.startsWith(item.href));

    return (
        <Link
            href={item.href}
            className={`rounded-md px-2 py-1.5 text-sm ${
                is_active
                    ? 'bg-zinc-100 font-medium text-zinc-900'
                    : 'text-zinc-600 hover:bg-zinc-50 hover:text-zinc-900'
            }`}
        >
            {item.label}
        </Link>
    );
}

function TenantSwitcher() {
    const { auth } = usePage<SharedProps>().props;

    if (!auth?.tenant) {
        return null;
    }

    if (auth.tenants.length < 2) {
        return <p className="mt-0.5 truncate text-xs text-zinc-500">{auth.tenant.name}</p>;
    }

    return (
        <select
            aria-label="Empresa"
            value={auth.tenant.id}
            onChange={(event) => router.put('/panel/empresa-actual', { tenant_id: Number(event.target.value) })}
            className="mt-1.5 w-full rounded-md border border-zinc-300 bg-white px-2 py-1 text-xs"
        >
            {auth.tenants.map((tenant) => (
                <option key={tenant.id} value={tenant.id}>
                    {tenant.name}
                </option>
            ))}
        </select>
    );
}
