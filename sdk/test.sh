#!/bin/bash
# Essaie la bibliothèque, l'outil et l'exemple, comme le ferait quelqu'un qui écrit un service.
set -euo pipefail
cd "$(dirname "$0")"
here=$PWD
rustup target add wasm32v1-none
cargo fmt --all --check
cargo fmt --check --manifest-path example/Cargo.toml
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --locked --bin crm-service
tool=$here/target/debug/crm-service

# L'exemple est copié ailleurs, comme le dit le guide. Seule différence : il prend la
# bibliothèque d'ici, et non celle qui est publiée.
copy=$here/target/example-copied
mkdir -p "$copy/.cargo"
cp -r example/. "$copy/"
cat > "$copy/.cargo/config.toml" <<TOML
[patch."https://github.com/tasty-dandy/crm"]
crm-service = { path = "$here/crm-service" }
TOML
cd "$copy"
cargo test
expect() {
  local wanted=$1; shift
  local told
  told=$("$@" 2>&1) || true
  grep -qF -- "$wanted" <<< "$told" || { printf '%s\n' "$told" "ATTENDU : $wanted"; exit 1; }
}
expect "Prix total : 432.00" \
  "$tool" try calculate_price quantity=4 unit_price=120.00 discount=10
expect "Remise trop grande" \
  "$tool" try calculate_price quantity=4 unit_price=120.00 discount=60
"$tool" check --out service.wasm
expect "pas du bon type" "$tool" try --file service.wasm calculate_price quantity=x unit_price=1

# Ce qui demande le dehors ne se construit pas, et dit pourquoi.
for outside in \
  'std::time::SystemTime::now();' \
  'std::fs::read("/etc/passwd").ok();' \
  'std::net::TcpStream::connect("example.com:80").ok();'
do
  sed "s|let discount = |let _ = $outside\n    let discount = |" "$here/example/src/lib.rs" > src/lib.rs
  expect "ni réseau, ni fichiers, ni heure" "$tool" check
done
cp "$here/example/src/lib.rs" src/lib.rs
echo "Tout va bien."
