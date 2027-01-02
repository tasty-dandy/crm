#!/bin/sh
# Rend la place prise par les tests : clean.sh <quoi>
#   conteneurs   passages interrompus, qui fausseraient le suivant (machine)
#   cache        cache de construction de Docker, au-delà de 2 Go (machine)
#   bases        bases créées par les tests (conteneur des tests)
#   finies       celles des tests déjà réussis, pendant que d'autres tournent
#   compilation  ceux du CRM, compilés par les passages d'avant ; à lancer du dépôt
# Jamais `docker volume prune -a` ni `docker system prune --volumes` : ils
# effaceraient les données d'une application arrêtée.
set -u

# Les comptes des rapports dont la base n'existe plus.
accounts() {
  psql "$DATABASE_URL" -qAt -c "SELECT format('DROP ROLE IF EXISTS %I;', rolname)
      FROM pg_roles WHERE rolname ~ '^crm_(g|r_[0-9a-f]{32})_[0-9a-f]{16}$'
        AND NOT EXISTS (SELECT FROM pg_database
                        WHERE left(md5(datname), 16) = right(rolname, 16))" \
    | psql "$DATABASE_URL" -q
}

# Celles de Superset, que les tests lui font : elles ont le début du nom de celle du test.
superset_bases() {
  psql "$DATABASE_URL" -qAt -c "SELECT format('DROP DATABASE IF EXISTS %1$I WITH (FORCE); DROP ROLE IF EXISTS %1$I;', datname)
      FROM pg_database AS made WHERE datname ~ '^_sqlx_test_.*_superset$'
        AND NOT EXISTS (SELECT FROM pg_database
                        WHERE datname <> made.datname
                          AND left(datname, 50) || '_superset' = made.datname)" \
    | sed 's/; DROP ROLE/;\nDROP ROLE/' | psql "$DATABASE_URL" -q
}

case "${1:-}" in
  conteneurs)
    docker ps -aq --filter label=com.docker.compose.project=crm-tests \
      --filter label=com.docker.compose.oneoff=True | xargs -r docker rm -f
    ;;
  cache)
    docker image prune -f
    # Le plus récent est gardé. L'ancien nom de l'option, pour un Docker ancien.
    docker builder prune -f --max-used-space 2gb \
      || docker builder prune -f --keep-storage 2gb
    # Ce qui reste, dans le journal du déploiement.
    docker system df
    ;;
  bases)
    psql "$DATABASE_URL" -qAt -c "SELECT format('DROP DATABASE IF EXISTS %I WITH (FORCE);', datname)
        FROM pg_database JOIN pg_roles ON pg_roles.oid = datdba
        WHERE rolname = current_user AND datname <> current_database()" \
      | psql "$DATABASE_URL" -q
    accounts
    superset_bases
    ;;
  finies)
    # Un test réussi supprime sa base, mais pas celles de ses sociétés, dont le
    # commentaire est « crm <base du test> <id> ». Sans base du test, plus
    # personne ne s'en sert. Une base refusée part au tour suivant.
    psql "$DATABASE_URL" -qAt -c "SELECT format('DROP DATABASE IF EXISTS %I WITH (FORCE);', datname)
        FROM (SELECT datname, shobj_description(oid, 'pg_database') AS mark FROM pg_database) AS made
        WHERE starts_with(mark, 'crm _sqlx_test_')
          AND NOT EXISTS (SELECT FROM pg_database WHERE datname = split_part(mark, ' ', 2))" \
      | psql "$DATABASE_URL" -q
    accounts
    superset_bases
    ;;
  compilation)
    # Chaque version du CRM s'ajoutait aux autres : 3 Go par passage. Les
    # dépendances restent, longues à compiler et qui changent peu.
    cargo clean --workspace
    size=$(du -sm /src/target 2>/dev/null | cut -f1)
    echo "Dépendances compilées : ${size:=0} Mo"
    # Les anciennes versions des dépendances. Le dossier est gardé.
    if [ "$size" -gt 4096 ]; then find /src/target -mindepth 1 -delete; fi
    ;;
  *)
    echo "usage : clean.sh conteneurs|cache|bases|finies|compilation" >&2
    exit 2
    ;;
esac
