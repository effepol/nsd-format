#!/usr/bin/env bash
# Truth files of M3 (brief M3, «Da dove vengono i dati di prova», point 1).
#
# Every <nome>.nsd of this folder is written by hand: type, parameters,
# underlay and ties are the right answer. This script turns each one into
# <nome>.dst with `novastitch convert`, the Linux binary of the public
# pre-release cli-v0.5.0 of NOVAstitch Designer, checked against its SHA-256
# (CONTRATTO.md §3.9). The DST files are committed next to the .nsd files, so
# the tests do not need the binary; the CI job `verita-novastitch` runs this
# script with --check and fails if a DST differs.
#
#   genera.sh [--check] [path/to/novastitch]
#
# Without a path the binary is downloaded into a temporary folder.
set -euo pipefail

URL="https://github.com/effepol/NOVAstitch-designer/releases/download/cli-v0.5.0/novastitch"
SHA256="df9961bc97b07da1c80196270219079afe1f484cbd224e7bc92ac9e41f86cc22"

check=0
if [[ "${1:-}" == "--check" ]]; then
  check=1
  shift
fi

dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

bin="${1:-}"
if [[ -z "$bin" ]]; then
  bin="$tmp/novastitch"
  curl -sSfL --retry 3 -o "$bin" "$URL"
fi
echo "$SHA256  $bin" | sha256sum -c --quiet
chmod +x "$bin"

status=0
for nsd in "$dir"/*.nsd; do
  name="$(basename "$nsd" .nsd)"
  out="$tmp/$name.dst"
  "$bin" convert "$nsd" "$out" >/dev/null
  if [[ $check -eq 1 ]]; then
    if ! cmp -s "$out" "$dir/$name.dst"; then
      echo "diverso: $name.dst" >&2
      status=1
    fi
  else
    cp "$out" "$dir/$name.dst"
  fi
done
exit $status
