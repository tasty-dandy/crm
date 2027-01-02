#!/usr/bin/env bash
# Démarre une image avec le vrai docker-compose.yml, dans une stack jetable.
set -euo pipefail

export IMAGE_TAG=$1 APP_PORT=18530 PUBLIC_URL=https://crm.example.test
export POSTGRES_PASSWORD=essai CRM_DATABASE_PASSWORD=essai
SECRET_KEY=$(openssl rand -hex 32)
export SECRET_KEY
# Avec Superset, dont l'image se construit en même temps.
REPORTS_SECRET=$(openssl rand -hex 32)
export REPORTS_SECRET COMPOSE_PROFILES=reports REPORTS_PORT=18531
export REPORTS_URL=http://127.0.0.1:$REPORTS_PORT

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
# Superset prépare sa base, que le CRM lui crée, puis renvoie au CRM qui n'en vient pas.
curl --fail --silent --show-error --retry 120 --retry-delay 2 --retry-all-errors "$REPORTS_URL/health"
entrance=$(curl --silent --show-error --output /dev/null --write-out '%{redirect_url}' \
  --header 'Accept: text/html' "$REPORTS_URL/superset/welcome/")
[ "$entrance" = "$PUBLIC_URL/rapports" ] || { echo "Superset laisse entrer sans le CRM : $entrance"; exit 1; }
# L'installation donne ce que Superset demande : personne ne doit avoir à le faire à la main.
makes_accounts=$(stack exec -T postgres psql -U postgres -tAc "SELECT rolcreaterole FROM pg_roles WHERE rolname = 'crm'")
[ "$makes_accounts" = t ] || { echo "le compte du CRM ne peut pas créer ceux des rapports"; exit 1; }
superuser=$(stack exec -T postgres psql -U postgres -tAc "SELECT rolsuper FROM pg_roles WHERE rolname = 'crm'")
[ "$superuser" = f ] || { echo "le CRM ne doit pas être superutilisateur"; exit 1; }
