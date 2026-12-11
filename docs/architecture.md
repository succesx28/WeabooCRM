# Arquitectura — WEABOOCRM

Monolito modular sobre Laravel for Rust 0.3, con frontend Inertia + React. Un solo backend, una sola base MySQL compartida entre tenants (`tenant_id`).

## Estado actual del repositorio (Oleada 0)

Es el esqueleto recién generado por el instalador de Laravel for Rust:

| Área | Contenido |
| --- | --- |
| Backend | `src/app.rs` (migraciones, guard de sesión con `User`, rutas, middleware Inertia), página `Welcome`, `GET /api/version`, `GET /up`. |
| Modelos | `User` (+ factory). |
| Migraciones | `users` + `sessions`, cache, jobs. |
| Frontend | `app.tsx`, páginas `Welcome` y `Error`, Tailwind 4. Sin layout, sin componentes, sin login. |
| Tests | `tests/api.rs`, `tests/welcome.rs`, `tests/database.rs` (charset). |
| CI | GitHub Actions: Rust (fmt, clippy, test sobre MySQL) y frontend (types, lint, build). |

No hay trabajo previo de negocio que preservar.

## Decisión: Inertia para el panel y JSON para los módulos interactivos

El proyecto ya usa Inertia, así que se mantiene (plan §2). Reparto:

- **Inertia** entrega cada *página* del panel y de la tienda (navegación entre módulos, layout, usuario y tenant compartidos, permisos para el menú).
- **Endpoints JSON** (`/api/...` o rutas de la web con sesión) para todo lo que se actualiza sin recargar: tablas paginadas, filtros, estadísticas, opciones de selects (plan §5). El estado de filtros y paginación vive en el componente React, no en la URL.
- La excepción del plan: `/pedido/{tracking_code}` con 16 dígitos.

Los endpoints JSON del panel usan la sesión web (cookie + CSRF), no tokens: es la misma aplicación y evita gestionar credenciales en el navegador. Por eso viven en el grupo `web`, con prefijo `/panel/api/...` o el que se decida en la Oleada 1. Las rutas `/api/` sin sesión quedan para la tienda pública y los webhooks.

## Estructura de carpetas

Se sigue la convención del framework (`AGENTS.md`): handlers por recurso, modelos con su factory y policy en el mismo archivo, sin repositorios especulativos.

```text
src/
  app.rs                       configuración, guards, middleware
  routes/web.rs, api.rs        rutas agrupadas por módulo
  http/
    handlers/
      auth/                    login, logout
      panel/                   páginas Inertia del panel
      customers/               index, store, show, update + sub-recursos (stats, options)
      products/ ...            un módulo por dominio
      store/                   tienda pública
      webhooks/                culqi, whatsapp
    middleware/
      handle_inertia_requests.rs
      resolve_tenant.rs        (Oleada 1)
  models/                      un archivo por agregado: modelo + factory + policy
  domain/                      reglas que no son CRUD: precios, stock, tracking_code
  integrations/                culqi.rs, sunat.rs, whatsapp.rs (encapsulan HTTP externo)
  events/, listeners/, jobs/
database/migrations/           una migración por tabla o grupo cohesivo
resources/js/
  layouts/                     PanelLayout, StoreLayout
  components/ui/               Skeleton, DataTable, Pagination, EmptyState, ErrorState
  hooks/                       use_paginated_resource (cancelación, debounce, reintento)
  pages/                       páginas Inertia por módulo
tests/                         un archivo por módulo
```

`domain/` e `integrations/` solo se crean cuando haya código real que poner ahí.

## Convenciones

- `snake_case` en columnas, tablas, campos JSON, funciones y variables (Rust y TS). `PascalCase` solo en tipos y componentes React (plan §3).
- Dinero: `DECIMAL(12,2)` ↔ `laravel::numeric::Decimal`. Nunca `f64`.
- Fechas: UTC en base de datos, `America/Lima` al mostrar.
- Toda tabla del tenant lleva `tenant_id` indexado y con FK. Las únicas tablas globales previstas: `tenants`, `users`, `sessions`, cache, jobs, migraciones, webhooks crudos antes de resolver tenant.
- Autorización en backend siempre (policies + filtro por tenant). Ocultar botones no es seguridad.

## Multi-tenancy

- Un `User` puede pertenecer a uno o más tenants (`tenant_user` con rol).
- El tenant activo se guarda en la sesión al iniciar sesión y se valida contra la membresía en cada request. El frontend no puede elegir un tenant arbitrario.
- `super_admin` de plataforma es un flag del usuario, separado de los roles por tenant, y usa rutas propias (`/plataforma/...`).
- El middleware publica el tenant con `context::add` para que logs y trabajos en cola lo hereden.

## Integraciones externas

Cada una en `src/integrations/<proveedor>.rs`, usando el cliente HTTP del framework (con fakes en tests). Los módulos de pedidos y CRM reciben tipos propios, nunca la respuesta cruda del proveedor. Las credenciales van en `.env` o en columnas cifradas.
