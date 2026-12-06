#!/usr/bin/env bash
# Regenerate every table, number and figure of the report from the engines
# pinned in refs.json and the test collection at refs.json's collection_ref.
#
#   docs/report/scripts/make_all.sh            # build engines, data, tables, figures
#   docs/report/scripts/make_all.sh --check    # same, then fail if a generated file changed
#
# SPDX-License-Identifier: MIT
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
"$here/build_engines.sh"
python3 -I "$here/run_engines.py"
python3 -I "$here/tables.py"
python3 -I "$here/figure_satin.py"
if [ "${1:-}" = "--check" ]; then
  # Compared: tables, numbers and rung counts used in the text. Not compared:
  # results.json and build.tex (local toolchain and binary hashes) and the
  # figure PDFs, whose bytes depend on the FreeType of the machine; what the
  # figures show is checked through satin_rungs.tex.
  git -C "$here" diff --exit-code -- ../figures/tables ../figures/numbers.tex ../figures/satin_rungs.tex
  python3 -I - "$here/../figures/data/results.json" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
bad = [(e["milestone"], k) for e in d["engines"] if e.get("tables", True)
       for k, r in e["results"].items() if not r["ci_sha256_match"]]
if bad:
    sys.exit(f"outputs differ from the CI hashes (attesi.txt): {bad}")
print("tables, numbers and engine outputs as committed")
PY
fi
