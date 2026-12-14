#!/usr/bin/env bash
# Respaldo de WEABOOCRM: volcado consistente de MySQL + archivos privados de storage/.
#
# Uso: scripts/backup.sh [carpeta_destino]
#
# Variables (con sus valores por defecto):
#   DB_HOST=127.0.0.1  DB_PORT=3306  DB_NAME=weaboocrm  DB_USER=root
#   MYSQL_DEFAULTS_FILE  archivo con [client] user/password (recomendado en producción,
#                        así la clave no aparece en la lista de procesos)
#   KEEP_DAYS=14         días que se conservan los respaldos antiguos
set -euo pipefail
umask 077

DEST="${1:-./backups}"
DB_HOST="${DB_HOST:-127.0.0.1}"
DB_PORT="${DB_PORT:-3306}"
DB_NAME="${DB_NAME:-weaboocrm}"
DB_USER="${DB_USER:-root}"
KEEP_DAYS="${KEEP_DAYS:-14}"
STAMP="$(date -u +%Y%m%dT%H%M%SZ)"

mkdir -p "$DEST"
chmod 700 "$DEST"

auth=()
if [[ -n "${MYSQL_DEFAULTS_FILE:-}" ]]; then
    auth=(--defaults-extra-file="$MYSQL_DEFAULTS_FILE")
fi

dump="$DEST/weaboocrm-db-$STAMP.sql.gz"
# --single-transaction: copia consistente de InnoDB sin bloquear la tienda.
mysqldump "${auth[@]}" -h "$DB_HOST" -P "$DB_PORT" -u "$DB_USER" \
    --single-transaction --quick --routines --triggers --no-tablespaces \
    --default-character-set=utf8mb4 "$DB_NAME" | gzip -9 > "$dump.partial"
mv "$dump.partial" "$dump"

# Imágenes de productos y comprobantes (XML, PDF y CDR de SUNAT).
if [[ -d storage/app ]]; then
    tar -czf "$DEST/weaboocrm-storage-$STAMP.tar.gz" -C storage app
fi

find "$DEST" -name 'weaboocrm-*' -mtime +"$KEEP_DAYS" -delete

echo "Respaldo listo: $dump"
