#!/usr/bin/env python3
"""Lo stesso file attraverso le versioni del motore: solo il riquadro NSD.

  versioni.py <cartella> <file> <tappa>=<dst2nsd> ... [--ritaglio x0,y0,x1,y1]

Scrive <file>-versioni.png (un riquadro per tappa, nell'ordine dato) e
<file>-versioni.json, con oggetti, nodi e quota di `manual` di ogni tappa.
"""
import json
import subprocess
import sys
from pathlib import Path

import terna


def main():
    cartella, numero, *tappe = sys.argv[1:]
    ritaglio = None
    if "--ritaglio" in tappe:
        ritaglio = tuple(map(float, tappe.pop().split(",")))
        tappe.pop()
    cartella = Path(cartella)
    dst = next((terna.RADICE / "engine/tests/dst").glob(f"{numero}-*/disegno.dst"))
    esito, disegni = {}, []
    for t in tappe:
        nome, motore = t.split("=")
        f = cartella / f"{numero}-{nome}.nsd"
        subprocess.run([motore, dst, "-o", f, "--force"], check=True, capture_output=True)
        d = json.loads(f.read_text())
        s = d["nova"]["ext"][terna.CHIAVE]["summary"]
        esito[f"{nome}_oggetti"] = len(d["objects"])
        esito[f"{nome}_nodi"] = sum(len(p["nodes"]) for o in d["objects"] for p in o["paths"])
        esito[f"{nome}_manual"] = round(100 * s["manualStitches"] / s["stitches"], 1)
        disegni.append(d)
    if not ritaglio:
        p = [n["p"] for o in disegni[0]["objects"] for v in o["paths"] for n in v["nodes"]]
        x, y = zip(*p)
        ritaglio = (min(x) - 1.5, min(y) - 1.5, max(x) + 1.5, max(y) + 1.5)
    terna.figura(cartella / f"{numero}-versioni.png", ritaglio,
                 [lambda c, w, d=d: terna.oggetti(c, d, w) for d in disegni])
    (cartella / f"{numero}-versioni.json").write_text(json.dumps(esito, indent=1) + "\n")
    print(esito)


if __name__ == "__main__":
    main()
