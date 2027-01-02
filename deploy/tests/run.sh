#!/bin/bash
# Joue toute la suite sans s'arrêter au premier échec, puis résume.
set -uo pipefail
# Le jeton ne sert qu'à la fin : les tests n'ont pas à le voir.
access=("ISSUE_TOKEN=${ISSUE_TOKEN:-}")
unset ISSUE_TOKEN
# cargo se fie aux dates : seuls les fichiers dont le contenu a changé sont
# réécrits, avec la date du jour. Le reste n'est pas recompilé.
rsync -rlpc --delete --exclude /target --exclude node_modules /depot/ /src/ || exit 1
git config --global --add safe.directory /src
cd /src || exit 1
clean() {
  sh /depot/deploy/tests/clean.sh "$1" || echo "nettoyage raté : $1"
}
# Chaque push met un passage en file, et tous prennent le dernier commit : le
# même, rejoué juste après, n'apprendrait rien.
last=/suivi/dernier-passage
if [ -n "$(find "$last" -mmin -15 2>/dev/null)" ]; then
  read -r commit result < "$last"
  if [ "$commit" = "$(git rev-parse HEAD)" ]; then
    echo "Commit $commit déjà testé à l'instant : $result"
    [ "$result" = réussi ]; exit
  fi
fi
clean compilation
df -h /src
echo "Commit testé : $(git log -1 --format='%h %s')"

failed=()
logs=$(mktemp -d)
# Gardé d'un passage à l'autre : le dernier commit où tout passait.
green=/suivi/dernier-vert
step() {
  local name=$1; shift
  echo "=== $name"
  local start=$SECONDS
  "$@" 2>&1 | tee "$logs/$name.log" || failed+=("$name")
  echo "--- $name : $((SECONDS - start)) s"
}
# Les bases des tests du navigateur restent jusqu'à l'arrêt du serveur : jouées
# d'un trait, elles remplissaient le disque. Chaque lot rend donc sa place.
BROWSER_PARTS=4
browser() {
  local code=0 part
  for ((part = 1; part <= BROWSER_PARTS; part++)); do
    npm run e2e -- --shard="$part/$BROWSER_PARTS" || code=1
    echo "Lot $part/$BROWSER_PARTS : il reste $(df --output=avail -m /src | tail -1) Mo avant nettoyage"
    clean bases
    rm -rf /tmp/crm-e2e-files
  done
  return "$code"
}
types_up_to_date() {
  git status --short web/src/api/types
  [ -z "$(git status --porcelain web/src/api/types)" ]
}

step "rapport" python3 tests/test_report.py
step "envoi du rapport" python3 tests/test_issue.py
step "stack komodo" python3 tests/test_komodo_stack.py
step "notification komodo" python3 tests/test_notify_komodo.py
step "format" cargo fmt --all --check
step "clippy" cargo clippy --workspace --all-targets --locked -- -D warnings
rm -r web/src/api/types
# Les bases d'un test réussi partent sans attendre la fin : toutes gardées, elles
# remplissaient le disque. `lowest` : la place libre au plus bas, en Mo.
lowest=$logs/place
df --output=avail -m /src | tail -1 > "$lowest"
while sleep 15; do
  sh /depot/deploy/tests/clean.sh finies > /dev/null 2>&1
  { cat "$lowest"; df --output=avail -m /src | tail -1; } | sort -n | head -1 > "$lowest.new"
  mv "$lowest.new" "$lowest"
done &
cleaner=$!
step "tests rust" cargo test --workspace --locked --no-fail-fast
step "services en rust" sdk/test.sh
echo "Place libre au plus bas : $(cat "$lowest") Mo"
clean bases
step "types des écrans" types_up_to_date
cd web || exit 1
step "npm ci" npm ci
step "lint" npm run lint
step "tests écrans" npm test
step "build écrans" npm run build
cd ..
step "programme" cargo build --locked
cd web || exit 1
step "navigateur" browser
kill "$cleaner"
echo "Place libre au plus bas : $(cat "$lowest") Mo"
clean compilation
df -h /src

if [ ${#failed[@]} -gt 0 ]; then
  python3 /depot/deploy/tests/report.py "$logs" "$(cat "$green" 2>/dev/null)" "${failed[@]}" \
    | tee "$logs/rapport.md"
  # Il n'y a alors rien à corriger dans le CRM, et un essai serait perdu.
  if grep -qsi "no space left on device" "$logs"/*.log; then
    echo "DISQUE PLEIN sur la machine de tests : les échecs ne disent rien du CRM, aucune issue"
  else
    env "${access[@]}" python3 /depot/deploy/tests/issue.py rapport "$logs/rapport.md"
  fi
  echo "$(git rev-parse HEAD) raté" > "$last"
  printf 'ÉCHEC : %s\n' "${failed[@]}"
  exit 1
fi
git rev-parse HEAD > "$green"
env "${access[@]}" python3 /depot/deploy/tests/issue.py vert
echo "$(git rev-parse HEAD) réussi" > "$last"
echo "TOUT PASSE"
