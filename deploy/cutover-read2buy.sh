#!/usr/bin/env bash
set -euo pipefail

# Stage 9 cutover: read2buy.com -> Rust binary on 127.0.0.1:9009 (MySQL read2buy_db)
# Disables read2buy PHP-FPM pool after validating live HTTPS endpoints.

BACKUP_DIR="/var/backups/read2buy-cutover-$(date +%Y%m%d-%H%M%S)"
NGINX_AVAIL="/etc/nginx/sites-available/read2buy.com"
NGINX_ENABLED="/etc/nginx/sites-enabled/read2buy.com"
RUST_DIR="/var/www/read2buy-rust/current"

echo "[1/7] Creating backup at ${BACKUP_DIR}..."
mkdir -p "${BACKUP_DIR}"
DB_PASS=$(cat "${RUST_DIR}/.db_pass")
mysqldump --defaults-extra-file=<(printf "[client]\nuser=%s\npassword=%s\n" "read2buy_user" "${DB_PASS}") \
    -h 127.0.0.1 --single-transaction "read2buy_db" > "${BACKUP_DIR}/read2buy_db.sql"
if [ -f "${NGINX_AVAIL}" ]; then
    cp -a "${NGINX_AVAIL}" "${BACKUP_DIR}/nginx-read2buy.com.bak"
fi

echo "[2/7] Generating ${RUST_DIR}/.env from Laravel production settings (non-destructive)..."
if [ ! -f "${RUST_DIR}/.env" ]; then
    MAIL_USER=$(grep '^MAIL_USERNAME=' /var/www/read2buy/current/.env | cut -d= -f2- | tr -d '"' || true)
    MAIL_PASS=$(grep '^MAIL_PASSWORD=' /var/www/read2buy/current/.env | cut -d= -f2- | tr -d '"' || true)
    TS_SITE=$(grep '^TURNSTILE_SITE_KEY=' /var/www/read2buy/current/.env | cut -d= -f2- | tr -d '"' || true)
    TS_SEC=$(grep -E '^TURNSTILE_SECRET(_KEY)?=' /var/www/read2buy/current/.env | head -n1 | cut -d= -f2- | tr -d '"' || true)
    TS_HOST=$(grep '^TURNSTILE_HOSTNAMES=' /var/www/read2buy/current/.env | cut -d= -f2- | tr -d '"' || echo "read2buy.com")

    cat > "${RUST_DIR}/.env" <<EOF
APP_NAME=Read2Buy
APP_ENV=production
APP_URL=https://read2buy.com
BIND_ADDR=127.0.0.1:9009
DATABASE_URL=sqlite:///var/www/read2buy/shared/database/database.sqlite?mode=rwc
SESSION_COOKIE_NAME=read2buy_session
SESSION_LIFETIME=120
READ2BUY_WORKSPACE_ROOT=/var/www/read2buy-rust/current
MEDIA_STORAGE_DIR=/var/www/read2buy/shared/storage/app/public
MAIL_MAILER=smtp
MAIL_HOST=smtp.gmail.com
MAIL_PORT=587
MAIL_ENCRYPTION=tls
MAIL_USERNAME=${MAIL_USER}
MAIL_PASSWORD=${MAIL_PASS}
MAIL_FROM_ADDRESS=${MAIL_USER}
MAIL_FROM_NAME="Read2Buy"
TURNSTILE_SITE_KEY=${TS_SITE}
TURNSTILE_SECRET_KEY=${TS_SEC}
TURNSTILE_HOSTNAMES=${TS_HOST}
EOF
    chown sumo_read2buy:sumo_read2buy "${RUST_DIR}/.env"
    chmod 640 "${RUST_DIR}/.env"
fi

echo "[3/7] Removing legacy Laravel schedule cron for sumo_read2buy..."
crontab -u sumo_read2buy -l 2>/dev/null | grep -v 'artisan schedule:run' | crontab -u sumo_read2buy - || true

echo "[4/7] Installing read2buy-rust.service and verifying http://127.0.0.1:9009/up..."
install -m 0644 "${RUST_DIR}/deploy/templates/read2buy-rust.service" /etc/systemd/system/read2buy-rust.service
systemctl daemon-reload
systemctl enable read2buy-rust.service
systemctl restart read2buy-rust.service

for i in $(seq 1 30); do
    if curl -fsS http://127.0.0.1:9009/up >/dev/null 2>&1; then
        echo "read2buy-rust is healthy on 127.0.0.1:9009"
        break
    fi
    sleep 1
    if [ "$i" -eq 30 ]; then
        echo "ERROR: read2buy-rust failed healthcheck" >&2
        exit 1
    fi
done

echo "[5/7] Updating Nginx vhost and disabling PHP-FPM pool..."
install -m 0644 "${RUST_DIR}/deploy/templates/nginx-read2buy.conf" "${NGINX_AVAIL}"
ln -sfn "${NGINX_AVAIL}" "${NGINX_ENABLED}"
nginx -t
systemctl reload nginx

if [ -f /etc/php/8.4/fpm/pool.d/read2buy.conf ]; then
    cp -a /etc/php/8.4/fpm/pool.d/read2buy.conf "${BACKUP_DIR}/read2buy.conf.bak"
    mv /etc/php/8.4/fpm/pool.d/read2buy.conf /etc/php/8.4/fpm/pool.d/read2buy.conf.disabled
    php-fpm8.4 -t
    systemctl reload php8.4-fpm
fi

echo "[6/7] Verifying live HTTPS endpoints on read2buy.com..."
for p in /up / /guides /stories /blog /curation-standards /philosophy /about-us /contact /faq /editorial-policy /affiliate-disclosure /disclaimer /privacy-policy /terms /sitemap.xml /robots.txt /login /register; do
    code=$(curl -sS -o /dev/null -w '%{http_code}' "https://read2buy.com$p")
    echo "https://read2buy.com$p => HTTP $code"
    test "$code" = "200"
done

for p in /dashboard /admin; do
    code=$(curl -sS -o /dev/null -w '%{http_code}' "https://read2buy.com$p")
    echo "https://read2buy.com$p => HTTP $code"
    test "$code" = "302"
done

out_code=$(curl -sS -o /dev/null -w '%{http_code}' "https://read2buy.com/out/1")
echo "https://read2buy.com/out/1 => HTTP ${out_code}"
test "${out_code}" = "302"

echo "[7/7] Cutover complete. Backup saved at ${BACKUP_DIR}."
