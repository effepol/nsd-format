#!/usr/bin/env bash
# Compila le versioni vecchie del motore e scarica il CLI, tutto da versioni.json.
#
#   prepara.sh <cartella>
#
# Una versione già compilata per lo stesso commit non si ricompila (cache del CI).
set -euo pipefail
fuori=$(mkdir -p "$1" && cd "$1" && pwd)
cd "$(dirname "${BASH_SOURCE[0]}")/../../.."
json=docs/manuali/versioni.json
leggi() { python3 -c "import json,sys; d=json.load(open('$json')); $1"; }

url=$(leggi 'print(d["cli"]["url"])')
sha=$(leggi 'print(d["cli"]["sha256"])')
if ! echo "$sha  $fuori/novastitch" | sha256sum -c --quiet 2>/dev/null; then
  curl -sSfL --retry 3 -o "$fuori/novastitch" "$url"
  echo "$sha  $fuori/novastitch" | sha256sum -c --quiet
fi
chmod +x "$fuori/novastitch"

leggi '[print(v["tappa"], v["commit"]) for v in d["motore"]]' |
while read -r tappa commit; do
  [ "$(cat "$fuori/$tappa.commit" 2>/dev/null)" = "$commit" ] && continue
  git cat-file -e "$commit^{commit}" 2>/dev/null || git fetch --quiet --depth 1 origin "$commit"
  albero=$(mktemp -d)
  git worktree add --quiet --detach "$albero" "$commit"
  [ -n "${RUSTUP_TOOLCHAIN:-}" ] || (cd "$albero/engine" && rustup toolchain install)
  (cd "$albero/engine" && CARGO_TARGET_DIR="$fuori/target" \
    cargo build --release --locked --ignore-rust-version -p nsd-rec-cli --bin dst2nsd)
  cp "$fuori/target/release/dst2nsd" "$fuori/dst2nsd-$tappa"
  echo "$commit" > "$fuori/$tappa.commit"
  git worktree remove --force "$albero"
done
