#!/usr/bin/env bash
# Démarre une image avec le vrai docker-compose.yml, dans une stack jetable.
set -euo pipefail

export IMAGE_TAG=$1 APP_PORT=18530 PUBLIC_URL=https://crm.example.test
export POSTGRES_PASSWORD=essai CRM_DATABASE_PASSWORD=essai
SECRET_KEY=$(openssl rand -hex 32)
export SECRET_KEY

stack() { docker compose -p crm-essai -f docker-compose.yml "$@"; }
finish() {
  status=$?
  [ "$status" = 0 ] || stack logs --tail 50
  stack down --volumes
  exit "$status"
}
trap finish EXIT

stack up --detach --wait
curl --fail --silent --show-error --retry 30 --retry-delay 1 --retry-all-errors \
  "http://127.0.0.1:$APP_PORT/health"
curl --fail --silent --show-error "http://127.0.0.1:$APP_PORT/" | grep --quiet 'id="root"'
stack exec -T app crm create-tenant "Essai"
# Ce qui copie un environnement, avec le compte qui fait tourner le CRM.
stack exec -T app sh -c 'export HOME=/tmp; supabase --version && greenmask --version && pg_dump --version'
superuser=$(stack exec -T postgres psql -U postgres -tAc "SELECT rolsuper FROM pg_roles WHERE rolname = 'crm'")
[ "$superuser" = f ] || { echo "le CRM ne doit pas être superutilisateur"; exit 1; }
