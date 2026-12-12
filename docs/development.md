# Desarrollo — WEABOOCRM

## Requisitos

- Rust 1.99+ (`rust-version` en `Cargo.toml`).
- Node 22.18+ o 24.11+.
- MySQL 8.x con `utf8mb4` (ver `docs/compatibility.md`, hallazgo 1).
- El CLI `laravel` es opcional; sin él, usar `cargo run -- <comando>`.

## Base de datos local (MySQL 8.4 nativo, puerto 3307)

En local se usa `root` sin clave. El `root` de MySQL en Ubuntu viene con `auth_socket`, así que la primera vez hay que habilitarlo:

```shell
sudo mysql
```

```sql
ALTER USER 'root'@'localhost' IDENTIFIED WITH caching_sha2_password BY '';
CREATE USER IF NOT EXISTS 'root'@'127.0.0.1' IDENTIFIED WITH caching_sha2_password BY '';
GRANT ALL PRIVILEGES ON *.* TO 'root'@'127.0.0.1' WITH GRANT OPTION;
FLUSH PRIVILEGES;
```

En `.env`:

```ini
DB_CONNECTION=mysql
DATABASE_URL=mysql://root@127.0.0.1:3307/weaboocrm
```

Esto solo vale en local: ese MySQL escucha únicamente en `127.0.0.1`. En producción, usar un usuario con clave.

No usar el puerto 3306 de XAMPP: es MariaDB 10.4 en `latin1` (ver `docs/compatibility.md`).

Si una base de datos se creó antes en `latin1`, borrarla y dejar que `migrate` la vuelva a crear, o convertirla:

```sql
ALTER DATABASE weaboocrm CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;
```

Las copias de tests (`weaboocrm_N`) toman el charset por defecto del servidor. Si alguna quedó en `latin1`, borrarlas (`DROP DATABASE weaboocrm_1;` …) para que se regeneren.

## Primer arranque

```shell
cp .env.example .env      # y ajustar DATABASE_URL
npm install
cargo run -- key:generate # si APP_KEY está vacío
cargo run -- migrate
cargo run -- db:seed      # empresa "Weaboo Demo" con 3 usuarios (ver abajo)
npm run dev               # servidor Rust + worker de colas + Vite, con recarga
```

La app queda en `http://localhost:8000`. Health check: `GET /up`.

## Datos de prueba (`db:seed`)

Empresa **Weaboo Demo**. Todas las cuentas usan la clave `password`:

| Correo | Rol |
| --- | --- |
| `test@example.com` | Super administrador |
| `admin@example.com` | Administrador |
| `vendedor@example.com` | Vendedor |

Si el puerto 8000 está ocupado, usa `cargo run -- serve --port 8091` con `APP_URL=http://localhost:8091`.

## Comandos

| Tarea | Comando |
| --- | --- |
| Servidor + cola + Vite | `npm run dev` |
| Listar comandos | `cargo run -- list` |
| Rutas | `cargo run -- route:list` |
| Migrar | `cargo run -- migrate` |
| Estado de migraciones | `cargo run -- migrate:status` |
| Rehacer la base (borra datos) | `cargo run -- migrate:fresh` |
| Sembrar | `cargo run -- db:seed` |
| Tests | `cargo test` (filtro: `cargo test pedidos`) |
| Lint Rust | `cargo clippy --all-targets -- -D warnings` |
| Formato Rust | `cargo fmt` |
| Typecheck frontend | `npm run types:check` |
| Lint + formato frontend | `npm run check` / `npm run check:fix` |
| Build de assets | `npm run build` |

## Antes de cerrar una oleada

```shell
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
npm run types:check && npm run check && npm run build
```

El CI (`.github/workflows/ci.yml`) corre lo mismo contra un MySQL 8.4.

## Notas

- Los tests leen `.env.testing` si existe, si no `.env`, y fuerzan cola `sync`, sesión y cache en memoria (`src/testing.rs`).
- Los tests nunca llaman a Culqi, SUNAT ni Meta reales: se usan los fakes del cliente HTTP.
- No hay zona horaria global: guardar en UTC y convertir a `America/Lima` al mostrar.

## Archivos subidos

Las imágenes de productos se guardan en `storage/app/public/` y se sirven en `/storage/...`. Esa carpeta no se versiona (tiene su propio `.gitignore`). En producción conviene un disco S3 compatible (ver `docs/filesystem` del framework).
