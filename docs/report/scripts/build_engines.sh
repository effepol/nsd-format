#!/usr/bin/env bash
# Build the dst2nsd binary of every engine listed in refs.json, each from its
# own git worktree, into docs/report/scripts/.work/bin/<milestone>/dst2nsd.
#
# Usage: docs/report/scripts/build_engines.sh
#
# Each worktree uses the toolchain pinned in its own engine/rust-toolchain.toml.
# Where that toolchain cannot be installed, set REPORT_TOOLCHAIN (for example
# REPORT_TOOLCHAIN=stable): cargo then builds with it and --ignore-rust-version,
# and the choice is written to .work/bin/<milestone>/toolchain.txt so the
# report can state it. The engine's output does not depend on the compiler
# version (contract §3.10: libm, total orders, one number writer), and A.1/G.1
# check byte identity in CI.
#
# SPDX-License-Identifier: MIT
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
repo="$(git -C "$here" rev-parse --show-toplevel)"
work="$here/.work"
mkdir -p "$work/bin" "$work/trees"

python3 -I - "$here/refs.json" <<'PY' > "$work/refs.tsv"
import json, sys
for e in json.load(open(sys.argv[1]))["engines"]:
    print(e["milestone"], e["ref"], sep="\t")
PY

while IFS=$'\t' read -r milestone ref; do
  tree="$work/trees/$milestone"
  out="$work/bin/$milestone"
  mkdir -p "$out"
  if ! git -C "$repo" rev-parse --verify --quiet "$ref^{commit}" >/dev/null; then
    git -C "$repo" fetch --quiet --depth=1 origin "$ref" || git -C "$repo" fetch --quiet --depth=1 origin "refs/tags/$ref:refs/tags/$ref"
  fi
  commit="$(git -C "$repo" rev-parse "$ref^{commit}")"
  if [ ! -d "$tree" ]; then
    git -C "$repo" worktree add --quiet --detach "$tree" "$commit"
  else
    git -C "$tree" checkout --quiet --detach "$commit"
  fi
  (
    cd "$tree/engine"
    if [ -n "${REPORT_TOOLCHAIN:-}" ]; then
      RUSTUP_TOOLCHAIN="$REPORT_TOOLCHAIN" cargo build --release --quiet --locked --ignore-rust-version -p nsd-rec-cli
      echo "$REPORT_TOOLCHAIN ($(RUSTUP_TOOLCHAIN="$REPORT_TOOLCHAIN" rustc --version)), --ignore-rust-version" > "$out/toolchain.txt"
    else
      cargo build --release --quiet --locked -p nsd-rec-cli
      echo "pinned ($(rustc --version))" > "$out/toolchain.txt"
    fi
  )
  cp "$tree/engine/target/release/dst2nsd" "$out/dst2nsd"
  echo "$commit" > "$out/commit.txt"
  sha256sum "$out/dst2nsd" | cut -d' ' -f1 > "$out/sha256.txt"
  echo "$milestone: $ref ($commit) -> $out/dst2nsd"
done < "$work/refs.tsv"
