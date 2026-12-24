#!/usr/bin/env python3
"""Tagli per file: i rasafili dell'originale e quelli del .nsd ricucito dal CLI.

  tagli.py <dst2nsd> <CLI del Designer> <uscita.json> [<prima.json>]

Traduce ogni DST della raccolta (engine/tests/dst), lo ricuce con il CLI e
conta i rasafili come li legge il motore (`stitches.trims`). Dà il totale sui 56
file e sui 38 di M3B (tutti meno il gruppo 5). Con un secondo rapporto stampa
i file che cambiano.
"""
import json
import subprocess
import sys
import tempfile
from pathlib import Path

RACCOLTA = Path(__file__).resolve().parents[2] / "engine/tests/dst"


def rasafili(motore, dst, uscita):
    subprocess.run([motore, dst, "-o", uscita, "--stop-after", "read", "--force"],
                   check=True, capture_output=True)
    return len(json.loads(Path(uscita).read_text())["trims"])


def main():
    motore, cli, rapporto = sys.argv[1:4]
    esito = {}
    with tempfile.TemporaryDirectory() as t:
        nsd, dst, st = f"{t}/uno.nsd", f"{t}/uno.dst", f"{t}/uno.json"
        for f in sorted(RACCOLTA.glob("*/*.dst")):
            subprocess.run([motore, f, "-o", nsd, "--force"], check=True, capture_output=True)
            subprocess.run([cli, "convert", nsd, dst], check=True, capture_output=True)
            esito[f.parent.name] = [rasafili(motore, f, st), rasafili(motore, dst, st)]
    Path(rapporto).write_text(json.dumps(esito, indent=1))
    for nome, quali in [("tutti", esito), ("M3B", [n for n in esito if n[0] != "5"])]:
        v = [esito[n] for n in quali]
        print(f"{nome}, {len(v)} file: originali {sum(x[0] for x in v)}, "
              f"ricuciti {sum(x[1] for x in v)}")
    if len(sys.argv) > 4:
        prima = json.loads(Path(sys.argv[4]).read_text())
        for n, v in esito.items():
            if prima.get(n) != v:
                print(f"  {n}: {prima.get(n, [None, None])[1]} -> {v[1]} (originale {v[0]})")


if __name__ == "__main__":
    main()
