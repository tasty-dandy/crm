#!/bin/bash
# Joue toute la suite sans s'arrêter au premier échec, puis résume.
set -uo pipefail
# cargo se fie aux dates : seuls les fichiers dont le contenu a changé sont
# réécrits, avec la date du jour. Le reste n'est pas recompilé.
rsync -rlpc --delete --exclude /target --exclude node_modules /depot/ /src/ || exit 1
git config --global --add safe.directory /src
cd /src || exit 1
clean() {
  sh /depot/deploy/tests/clean.sh "$1" || echo "nettoyage raté : $1"
}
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
types_up_to_date() {
  git status --short web/src/api/types
  [ -z "$(git status --porcelain web/src/api/types)" ]
}

step "rapport" python3 tests/test_report.py
step "stack komodo" python3 tests/test_komodo_stack.py
step "notification komodo" python3 tests/test_notify_komodo.py
step "format" cargo fmt --all --check
step "clippy" cargo clippy --workspace --all-targets --locked -- -D warnings
rm -r web/src/api/types
step "tests rust" cargo test --workspace --locked --no-fail-fast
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
step "navigateur" npm run e2e
clean bases
clean compilation
df -h /src

if [ ${#failed[@]} -gt 0 ]; then
  python3 /depot/deploy/tests/report.py "$logs" "$(cat "$green" 2>/dev/null)" "${failed[@]}"
  printf 'ÉCHEC : %s\n' "${failed[@]}"
  exit 1
fi
git rev-parse HEAD > "$green"
echo "TOUT PASSE"
