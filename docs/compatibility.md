# Compatibilidad verificada — Laravel for Rust

Verificado el 2026-12-11 sobre el repositorio real. Todo lo que dice "verificado" se ejecutó en esta máquina; lo que dice "según docs" se leyó en la documentación incluida en la versión instalada (`~/.cargo/registry/src/*/laravel-rust-0.3.0/docs/`), no en la documentación de Laravel PHP.

## Versiones

| Componente | Versión | Fuente |
| --- | --- | --- |
| `laravel-rust` | **0.3.0** (todas las sub-crates `=0.3.0`) | `Cargo.lock` |
| Rust | 1.99.0 (edition 2024) | `rustc --version` |
| Node | 22.22.1 | `node --version` |
| Inertia | `@inertiajs/react` 3.8 | `package.json` |
| React | 19.3 | `package.json` |
| Tailwind | 4.3 | `package.json` |
| Vite | Vite Plus (`vp`) 1.8 | `package.json` |

`Cargo.toml` pide `laravel-rust = "0.3"`, por lo que `cargo update` puede subir a 0.3.x. Para actualizar de versión menor usar la skill `upgrading-laravel-rust` y `docs/upgrade.md` del crate.

## Base de datos

| Punto | Estado |
| --- | --- |
| Driver | Feature `database-mysql` (sirve para MySQL y MariaDB). Verificado: compila y conecta. |
| Esquema de URL | `mysql://` para MySQL, `mariadb://` para MariaDB (cambia el SQL generado). Según docs. |
| Migraciones | Escritas en Rust con el schema builder; generan SQL por motor. Verificado: las 3 migraciones base corren. |
| Tests | Cada test usa una copia `<db>_N`; el usuario necesita permiso `CREATE DATABASE`. Verificado. |
| Decimales | `table.decimal(name, total, places)` ↔ `laravel::numeric::Decimal`. Según docs. |
| JSON | `table.json(...)` ↔ `serde_json::Value` o `db::Json<T>`. Según docs. |
| Charset | La conexión usa `utf8mb4` por defecto, pero **las tablas heredan el charset de la base de datos**. Ver hallazgo 1. |
| Fechas | `timestamp` se guarda en UTC (`datetime` en MySQL). Según docs. |
| Bloqueos | `lock_for_update`, `skip_locked` (MySQL ≥ 8.0, MariaDB ≥ 10.6). Según docs. |

### Hallazgo 1 — El puerto 3306 es MariaDB 10.4 de XAMPP, no MySQL

En esta máquina hay dos servidores:

| Servidor | Dirección | Versión | Charset por defecto |
| --- | --- | --- | --- |
| XAMPP (`/opt/lampp`) | `*:3306` | **MariaDB 10.4.32** | `latin1` |
| Ubuntu (`/usr/sbin/mysqld`) | `127.0.0.1:3307` | **MySQL 8.4.13** | `utf8mb4` |

El `.env` actual apunta al 3306 (MariaDB 10.4). Consecuencias verificadas o leídas:

1. **Verificado:** `tests/database.rs` falla porque la base de datos es `latin1`. Un emoji (`🛒`) da `Incorrect string value`. Los mensajes de WhatsApp y los nombres con emojis fallarían en producción.
2. **Según docs y código fuente:** la cola `database` usa `SKIP LOCKED` (`laravel-rust-queue-0.3.0/src/queue/database.rs`), que necesita MariaDB ≥ 10.6. Con MariaDB 10.4, `QUEUE_CONNECTION=database` fallaría al procesar trabajos.
3. MariaDB 10.4 ya no recibe soporte.
4. Con MariaDB habría que usar `mariadb://` en lugar de `mysql://`.

**Decisión (2026-12-11):** la app usa el MySQL 8.4 nativo (`127.0.0.1:3307`). En local, `root` entra sin clave (se cambió de `auth_socket` a `caching_sha2_password` con clave vacía). Verificado: `VERSION()` = 8.4.13, base en `utf8mb4`, todas las pruebas pasan.

## Capacidades del framework

| Capacidad | Disponible en 0.3.0 | Notas |
| --- | --- | --- |
| Rutas web/API, grupos, dominios | Sí | `src/routes/{web,api}.rs`. |
| Inertia v3 + React | Sí | Ya configurado. Soporta props diferidas, polling y "live props". |
| Autenticación por sesión | Sí | Guard de sesión ya registrado con `User`. **No hay páginas de login todavía.** Incluye throttling de login. |
| Autorización | Sí | `#[policy]`, comprobación de abilities y abilities compartidas con Inertia. |
| Validación | Sí | `Valid<T>`, `Query<T>`, reglas propias, transformaciones. |
| CSRF | Sí | Para rutas web con sesión. |
| Rate limiting | Sí | Por ruta y en código propio; usa el cache store (`database`). |
| Paginación | Sí | Paginación normal y por cursor, salida JSON. |
| Colas | Sí | Drivers `database`, `redis`, `sqs`, `sync`. Workflows durables disponibles. |
| Scheduler | Sí | `src/console/mod.rs`. |
| Cliente HTTP | Sí | Con fakes para tests: sirve para Culqi, el proveedor SUNAT y Meta sin SDK. |
| Cifrado de columnas | Sí | Para tokens y credenciales de integraciones. |
| Broadcasting/WebSockets | **Parcial** | Ver hallazgo 2. |
| Multi-tenancy | **No hay módulo** | Ver hallazgo 3. |
| Zona horaria global | **No existe** | Ver hallazgo 4. |

### Hallazgo 2 — WebSockets en producción

El servidor `reverb:start` del framework es **solo para desarrollo** (un proceso, estado en memoria). Según docs, en producción se usa Reverb gestionado de Laravel Cloud. El driver publica con el protocolo Pusher, así que un servicio compatible con Pusher (Pusher o Soketi) *probablemente* funcione, pero **no está verificado**.

Decisión para el inbox de WhatsApp (Oleada 8): empezar con polling moderado y configurable (Inertia trae polling), y pasar a WebSockets cuando se confirme dónde se desplegará.

### Hallazgo 3 — Multi-tenancy

El framework no trae un módulo de tenancy. Ofrece las piezas: middleware, `context::add("tenant", …)` (se propaga a los trabajos en cola) y grupos de rutas por dominio. El plan pide una base de datos compartida con `tenant_id`; se implementará en la Oleada 1 con:

- Tabla `tenants` y membresía `tenant_user` con el rol del usuario en ese tenant.
- Middleware que resuelve el tenant desde la membresía del usuario en la sesión (nunca desde un parámetro que mande el frontend).
- Todas las consultas de tablas del tenant filtran por `tenant_id`. Tests de aislamiento entre dos tenants en cada oleada.

### Hallazgo 4 — Zona horaria

Laravel for Rust **no tiene configuración global de zona horaria**. El reloj, el scheduler y los tests usan UTC. Por eso:

- Se guarda todo en UTC (`Timestamp`).
- Se convierte a `America/Lima` con `in_tz` solo al mostrar o al interpretar fechas locales (por ejemplo, la fecha de entrega).
- `APP_TIMEZONE` del plan **no tiene efecto** en el framework, así que no se agrega al `.env.example`. La zona de negocio se definirá como configuración propia de la app.

### Hallazgo 5 — Mensajes en inglés y sin traducciones

Laravel for Rust 0.3 **no tiene archivos de idioma**. Los mensajes de validación por defecto están en inglés ("The email field is required."). Por eso cada regla de un formulario visible lleva su mensaje en español con `.message("...")`, y los errores propios usan `invalid!(campo => "...")`. Revisarlo en cada formulario nuevo.

### Hallazgo 6 — Extractores propios

El framework acepta cualquier extractor de Axum. `Tenancy` implementa `FromRequestParts` reutilizando `Authenticated<User>` y `Session`, igual que los extractores del propio framework. No hay una API documentada para extractores propios, así que esto puede requerir ajustes al actualizar de versión.
