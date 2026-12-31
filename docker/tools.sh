#!/bin/sh
# Installe dans le dossier donné les deux programmes qui remplissent la base
# d'une copie, toujours dans la même version : Supabase et Greenmask.
set -eu

folder=$1
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

install_tool() {
  name=$1 url=$2 sum=$3
  curl --fail --silent --show-error --location --retry 5 --output "$work/$name.tar.gz" "$url"
  echo "$sum  $work/$name.tar.gz" | sha256sum --check --quiet
  tar --extract --gzip --file "$work/$name.tar.gz" --directory "$work" "$name"
  install -m 755 "$work/$name" "$folder/$name"
}

install_tool supabase \
  https://github.com/supabase/cli/releases/download/v3.8.0/supabase_linux_amd64.tar.gz \
  2400039a779e802bd6b347e153162b6bc22e9961d160e3fabe14d032a9dffc96
install_tool greenmask \
  https://github.com/GreenmaskIO/greenmask/releases/download/v0.3.2/greenmask-linux-amd64.tar.gz \
  99cb64d6f42f897eee54b7c4a8251bd32e2d1201615152f8acf38e3b52640ed7
