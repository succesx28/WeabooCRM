# Despliegue — WEABOOCRM

Guía para poner WEABOOCRM en un servidor Linux propio (VPS) detrás de nginx con HTTPS. Para el entorno local, ver `docs/development.md`.

## 1. Requisitos del servidor

- Linux x86_64 con systemd y cron.
- MySQL 8.x con `utf8mb4`. No usar la MariaDB de XAMPP (ver `docs/compatibility.md`).
- nginx (o un balanceador) que termine HTTPS.
- Un dominio con certificado TLS, por ejemplo con Let's Encrypt.

Rust y Node solo hacen falta en la máquina donde se compila.

## 2. Compilar

```shell
npm ci
npm run build              # deja los assets en public/build/
cargo build --release      # binario en target/release/app
```

Copiar al servidor, en una misma carpeta (por ejemplo `/srv/weaboocrm`):

- el binario `target/release/app`;
- `public/`, `resources/views/` y `storage/` (si es la primera vez).

## 3. Base de datos

```sql
CREATE DATABASE weaboocrm CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;
CREATE USER 'weaboo'@'127.0.0.1' IDENTIFIED BY '<clave larga>';
GRANT ALL PRIVILEGES ON weaboocrm.* TO 'weaboo'@'127.0.0.1';
```

En producción se usa un usuario con clave, nunca `root` sin clave.

En cada despliegue, antes de reiniciar el servidor, aplicar las migraciones:

```shell
./app migrate
```

## 4. Variables de entorno (`.env` en el servidor)

```ini
APP_ENV=production
APP_DEBUG=false                     # obligatorio: con true se muestran trazas a cualquiera
APP_KEY=base64:...                  # ./app key:generate --show (distinta a la local)
APP_URL=https://tu-dominio.pe
APP_TIMEZONE=America/Lima

DATABASE_URL=mysql://weaboo:<clave>@127.0.0.1:3306/weaboocrm

SESSION_DRIVER=database
CACHE_STORE=database                # compartido entre servidor, cola y scheduler
QUEUE_CONNECTION=database

TRUSTED_PROXIES=127.0.0.1           # IP de nginx o del balanceador

MAIL_MAILER=...                     # proveedor real de correo

CULQI_PUBLIC_KEY=pk_test_...
CULQI_SECRET_KEY=sk_test_...
CULQI_LIVE_ENABLED=false
NUBEFACT_PRODUCTION_ENABLED=false

WHATSAPP_APP_SECRET=...             # App Secret de la app de Meta (Configuración → Básica)
WHATSAPP_VERIFY_TOKEN=...           # texto largo al azar, el mismo que se pone en Meta
WHATSAPP_GRAPH_VERSION=v27.0
```

- **`APP_KEY`:** también cifra el TOKEN de Nubefact y el token de acceso de WhatsApp guardados en la base. Si se cambia o se pierde, hay que volver a ingresarlos en "Empresa y documentos" y en "WhatsApp Business". Guárdalo en un gestor de secretos.
- **`TRUSTED_PROXIES`:** sin esta variable, todas las peticiones parecen venir del proxy. Entonces el límite de intentos de login se aplica a todos a la vez y la auditoría registra una sola IP.
- **Secretos:** el `.env` debe tener permisos `600` y no se sube al repositorio.

## 5. Procesos

| Proceso | Comando | Para qué |
| --- | --- | --- |
| Servidor web | `./app` | Atiende la tienda y el panel. |
| Cola | `./app queue:work` | Envía los correos de confirmación de pago. |
| Scheduler | cron cada minuto: `./app schedule:run` | Libera reservas de pedidos impagos y consulta a Nubefact los comprobantes pendientes cada 5 minutos. |

Unidad systemd de ejemplo (`/etc/systemd/system/weaboocrm.service`):

```ini
[Unit]
Description=WEABOOCRM
After=network.target mysql.service

[Service]
WorkingDirectory=/srv/weaboocrm
ExecStart=/srv/weaboocrm/app
Restart=always
User=weaboo
Environment=SERVER_HOST=127.0.0.1
Environment=SERVER_PORT=8000

[Install]
WantedBy=multi-user.target
```

Crear una unidad igual para `queue:work`, con `ExecStart=/srv/weaboocrm/app queue:work`.

Línea de cron del usuario `weaboo`:

```cron
* * * * * cd /srv/weaboocrm && ./app schedule:run >> /dev/null 2>&1
```

## 6. nginx y HTTPS

```nginx
server {
    listen 443 ssl http2;
    server_name tu-dominio.pe;

    ssl_certificate     /etc/letsencrypt/live/tu-dominio.pe/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/tu-dominio.pe/privkey.pem;
    add_header Strict-Transport-Security "max-age=31536000" always;

    client_max_body_size 8m;   # imágenes de productos de hasta 4 MB

    location / {
        proxy_pass http://127.0.0.1:8000;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
    }
}

server {
    listen 80;
    server_name tu-dominio.pe;
    return 301 https://$host$request_uri;
}
```

El framework ya agrega `X-Frame-Options` y `X-Content-Type-Options`, y protege los formularios contra CSRF. Con `APP_URL` en `https`, la cookie de sesión solo viaja por HTTPS.

## 7. Integraciones

### Culqi (pagos)

1. En el panel de Culqi, registra el webhook `https://tu-dominio.pe/api/webhooks/culqi`.
2. Prueba con las llaves `pk_test`/`sk_test` y las tarjetas de prueba de Culqi.
3. Para cobrar de verdad:
   - pon las llaves `pk_live`/`sk_live` y `CULQI_LIVE_ENABLED=true`;
   - reinicia el servidor;
   - haz una compra real de monto bajo y devuélvela.

### Nubefact (SUNAT)

1. Prueba primero con la RUTA y el TOKEN de demostración, cargados en "Empresa y documentos".
2. Cuando el contador lo confirme:
   - pon `NUBEFACT_PRODUCTION_ENABLED=true`;
   - reinicia el servidor;
   - cambia a la RUTA y el TOKEN de producción;
   - crea las series reales (B001, F001, T001…).

Los XML, PDF y CDR se guardan en `storage/app/private`. La ley obliga a conservarlos, así que `storage/` debe vivir en un disco persistente y entrar en los respaldos.

### WhatsApp (Meta)

Se usa la API oficial (WhatsApp Cloud API). Hace falta una cuenta de Meta Business, una app en Meta for Developers con el producto WhatsApp y un número habilitado.

1. En el servidor, define `WHATSAPP_APP_SECRET` (el App Secret de la app) y `WHATSAPP_VERIFY_TOKEN` (un texto al azar que tú eliges). Sin ellos, el webhook rechaza todo.
2. En Meta, WhatsApp → Configuración → Webhook:
   - URL de devolución de llamada: `https://tu-dominio/api/whatsapp/webhook` (HTTPS con certificado válido; Meta no acepta certificados autofirmados);
   - token de verificación: el mismo `WHATSAPP_VERIFY_TOKEN`;
   - suscribe el campo `messages`.
3. En el panel, "WhatsApp Business": pega el Phone number ID y un token de acceso. El token temporal de la página de pruebas de Meta vence en horas; para producción usa el token de un usuario del sistema de Meta Business.
4. Prueba: escribe al número desde un teléfono y responde desde "WhatsApp" en el panel.

Notas:

- Todos los avisos llevan la firma `X-Hub-Signature-256`, que se verifica con el App Secret. Un aviso sin firma válida se rechaza.
- Cada aviso se guarda antes de procesarlo. Meta reintenta los fallidos y los repetidos se reconocen, así que no se duplican mensajes.
- Pasadas 24 horas desde el último mensaje del cliente, WhatsApp solo permite plantillas aprobadas. El panel todavía no las envía, así que la respuesta se bloquea hasta que el cliente vuelva a escribir.
- Las fotos, audios, videos, documentos y stickers se descargan en segundo plano: el programador de tareas (`download-whatsapp-media`, cada minuto) pide cada archivo a Meta y guarda una copia en `storage/app/private/whatsapp/`. Meta solo los guarda unos días, así que el cron del programador tiene que estar activo. Cada archivo se intenta 5 veces; si no se puede, el mensaje lo dice y el archivo queda solo en el teléfono. Se descartan los de más de 100 MB.
- Esas copias entran en el respaldo de `storage/app` y ocupan disco: vigilar el espacio.

## 8. Respaldos y restauración

`scripts/backup.sh` genera dos archivos:

- **Base de datos:** volcado consistente de MySQL (`--single-transaction`, no bloquea la tienda), comprimido.
- **Archivos:** copia de `storage/app` (imágenes y comprobantes).

Los respaldos de más de `KEEP_DAYS` días (14 por defecto) se borran.

Para que la clave no aparezca en la lista de procesos, usar un archivo de opciones:

```ini
# /srv/weaboocrm/.backup.cnf  (chmod 600)
[client]
user=weaboo
password=<clave>
```

Cron diario a las 3:00:

```cron
0 3 * * * cd /srv/weaboocrm && MYSQL_DEFAULTS_FILE=.backup.cnf DB_USER=weaboo scripts/backup.sh /var/backups/weaboocrm
```

Copia también esa carpeta fuera del servidor, por ejemplo a S3, Backblaze u otra máquina. Un respaldo que solo vive en el mismo disco no sirve si el disco falla.

### Probar la restauración (una vez al mes)

```shell
MYSQL_DEFAULTS_FILE=.backup.cnf DB_USER=weaboo \
  scripts/restore.sh /var/backups/weaboocrm/weaboocrm-db-<fecha>.sql.gz weaboocrm_restore
```

- El script se niega a restaurar sobre una base que ya tiene tablas.
- Al terminar, muestra los conteos de tiendas, pedidos, comprobantes y auditoría.
- Compara esos conteos con producción y luego borra `weaboocrm_restore`.

### Restaurar de verdad

1. Detener el servidor, la cola y el cron.
2. Restaurar en una base nueva con `restore.sh`.
3. Apuntar `DATABASE_URL` a esa base.
4. Recuperar los archivos: `tar -xzf weaboocrm-storage-<fecha>.tar.gz -C storage`.
5. Levantar los procesos de nuevo.

## 9. Lista de verificación antes de abrir

- [ ] `APP_DEBUG=false`, `APP_ENV=production` y un `APP_KEY` propio.
- [ ] Usuario de MySQL con clave, sin acceso desde fuera de `127.0.0.1`.
- [ ] HTTPS activo, con el puerto 80 redirigiendo a HTTPS.
- [ ] `TRUSTED_PROXIES` configurado.
- [ ] Cola y scheduler corriendo: un pedido impago se libera solo al vencer su reserva.
- [ ] Webhook de Culqi registrado y probado.
- [ ] Webhook de WhatsApp verificado en Meta, con un mensaje de prueba recibido y respondido.
- [ ] Respaldo diario configurado y una restauración probada.
- [ ] El usuario administrador inicial cambió la clave del seeder.
- [ ] Políticas de privacidad y términos publicados en la tienda.
