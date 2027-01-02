#!/bin/sh
# Prépare la base de Superset, que le CRM crée, puis reçoit les visiteurs.
set -eu
: "${CRM_REPORTS_SECRET:?à poser dans le .env}" "${CRM_PUBLIC_URL:?à poser dans le .env}"

python /app/crm.py wait
superset db upgrade
superset init
# Un processus prend environ 300 Mo. Chacun répond à plusieurs personnes à la fois.
exec gunicorn --bind 0.0.0.0:8088 --workers "${SUPERSET_WORKERS:-2}" --worker-class gthread \
  --threads 8 --timeout 90 --forwarded-allow-ips '*' 'superset.app:create_app()'
