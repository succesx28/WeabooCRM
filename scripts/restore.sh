#!/usr/bin/env bash
# Restaura un volcado de scripts/backup.sh en una base de datos.
#
# Uso: scripts/restore.sh <archivo.sql.gz> <base_destino>
#
# Por seguridad, la base destino debe estar vacía o no existir: restaura primero en una base
# de prueba (por ejemplo weaboocrm_restore), verifica y recién entonces cambia DATABASE_URL.
# Usa las mismas variables DB_HOST, DB_PORT, DB_USER y MYSQL_DEFAULTS_FILE que backup.sh.
set -euo pipefail

DUMP="${1:?Indica el archivo .sql.gz}"
TARGET="${2:?Indica la base de datos destino}"
DB_HOST="${DB_HOST:-127.0.0.1}"
DB_PORT="${DB_PORT:-3306}"
DB_USER="${DB_USER:-root}"

if [[ ! "$TARGET" =~ ^[A-Za-z0-9_]+$ ]]; then
    echo "Nombre de base inválido: $TARGET" >&2
    exit 1
fi

auth=()
if [[ -n "${MYSQL_DEFAULTS_FILE:-}" ]]; then
    auth=(--defaults-extra-file="$MYSQL_DEFAULTS_FILE")
fi
mysql_cmd=(mysql "${auth[@]}" -h "$DB_HOST" -P "$DB_PORT" -u "$DB_USER")

tables="$("${mysql_cmd[@]}" -N -e "select count(*) from information_schema.tables where table_schema = '$TARGET'")"
if [[ "$tables" != "0" ]]; then
    echo "La base $TARGET ya tiene tablas; no se sobrescribe." >&2
    exit 1
fi

"${mysql_cmd[@]}" -e "create database if not exists \`$TARGET\` character set utf8mb4 collate utf8mb4_unicode_ci"
gunzip -c "$DUMP" | "${mysql_cmd[@]}" "$TARGET"

echo "Restaurado en $TARGET:"
"${mysql_cmd[@]}" -N "$TARGET" -e "select 'tenants', count(*) from tenants union all select 'orders', count(*) from orders union all select 'sales_documents', count(*) from sales_documents union all select 'audit_logs', count(*) from audit_logs"
