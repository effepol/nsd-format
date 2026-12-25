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
# The corners of two arms (satin-angolo-<degrees>-<style>, K.7) and the
# staircase with an exception (satin-scala-eccezione) are sewn by
# cli-v0.7.0-ottimizza.2, the first one with the corner styles; so are the
# fills (tatami*, riempimento-*, M4) and the varieties (varieta-*, M5).
#
#   genera.sh [--check] [path/to/0.5.0 [path/to/0.7.0]]
#
# Without a path the binary is downloaded into a temporary folder.
set -euo pipefail

URL="https://github.com/effepol/NOVAstitch-designer/releases/download/cli-v0.5.0/novastitch"
SHA256="df9961bc97b07da1c80196270219079afe1f484cbd224e7bc92ac9e41f86cc22"
URL_CORNERS="https://github.com/effepol/NOVAstitch-designer/releases/download/cli-v0.7.0-ottimizza.2/novastitch"
SHA256_CORNERS="47abfd0ffd09d7869f6e1126b93d66edd93f439bc323c799d0d29912dc64a40c"

check=0
if [[ "${1:-}" == "--check" ]]; then
  check=1
  shift
fi

dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# The binary of $1 (a path, or empty), $2 its address, $3 its SHA-256.
binary() {
  local bin="$1"
  if [[ -z "$bin" ]]; then
    bin="$tmp/$(basename "$(dirname "$2")")"
    curl -sSfL --retry 3 -o "$bin" "$2"
  fi
  echo "$3  $bin" | sha256sum -c --quiet
  chmod +x "$bin"
  echo "$bin"
}
first="$(binary "${1:-}" "$URL" "$SHA256")"
corners="$(binary "${2:-}" "$URL_CORNERS" "$SHA256_CORNERS")"

status=0
for nsd in "$dir"/*.nsd; do
  name="$(basename "$nsd" .nsd)"
  out="$tmp/$name.dst"
  bin="$first"
  [[ "$name" == satin-angolo-*-* || "$name" == satin-scala-* || "$name" == satin-obliquo || "$name" == tatami* || "$name" == riempimento-* || "$name" == varieta-* ]] && bin="$corners"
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
