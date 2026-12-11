# Desarrollo — WEABOOCRM

## Requisitos

- Rust 1.99+ (`rust-version` en `Cargo.toml`).
- Node 22.18+ o 24.11+.
- MySQL 8.x con `utf8mb4` (ver `docs/compatibility.md`, hallazgo 1).
- El CLI `laravel` es opcional; sin él, usar `cargo run -- <comando>`.

## Base de datos local (MySQL 8.4 nativo, puerto 3307)

El `root` de MySQL en Ubuntu entra por `auth_socket`, así que la app necesita su propio usuario:

```shell
sudo mysql
```

```sql
CREATE USER 'weaboo'@'localhost' IDENTIFIED BY 'cambia-esta-clave';
CREATE USER 'weaboo'@'127.0.0.1' IDENTIFIED BY 'cambia-esta-clave';
-- Permisos globales: los tests crean sus propias bases weaboocrm_1, weaboocrm_2, ...
GRANT ALL PRIVILEGES ON *.* TO 'weaboo'@'localhost';
GRANT ALL PRIVILEGES ON *.* TO 'weaboo'@'127.0.0.1';
FLUSH PRIVILEGES;
```

En `.env`:

```ini
DB_CONNECTION=mysql
DATABASE_URL=mysql://weaboo:cambia-esta-clave@127.0.0.1:3307/weaboocrm
```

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
cargo run -- db:seed      # opcional: usuario test@example.com / password
npm run dev               # servidor Rust + worker de colas + Vite, con recarga
```

La app queda en `http://localhost:8000`. Health check: `GET /up`.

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
