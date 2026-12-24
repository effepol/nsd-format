#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Le misure del `.nsd`, senza ricucirlo (contratto §4.9).

  misure_nsd.py <dst2nsd> [--uscita bench] [501 605 ...]

Dicono se il file è bello da aprire e da modificare: quanti nodi ha un oggetto
(mediana e massimo per tipo, con il file e il primo record del più grande),
quanti oggetti ha un file, quante penetrazioni sono rimaste `manual` (B.5). Per
un satin i nodi sono quelli dei due binari. Si riportano accanto al banco e non
fanno fallire niente. Uscite: `misure_nsd.json` e `misure_nsd.md`.
"""
import argparse
import json
import sys
import tempfile
from pathlib import Path
from statistics import median

from bench import KEY, RACCOLTA, esegui


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("motore")
    p.add_argument("--uscita", type=Path, default=Path(__file__).resolve().parent)
    p.add_argument("file", nargs="*")
    a = p.parse_args()
    a.uscita.mkdir(parents=True, exist_ok=True)
    motore, nodi, file = Path(a.motore).resolve(), {}, {}
    with tempfile.TemporaryDirectory() as t:
        for dst in sorted(RACCOLTA.glob("*/*.dst")):
            nome = dst.parent.name
            if a.file and not any(nome.startswith(f) for f in a.file):
                continue
            nsd = Path(t) / "uno.nsd"
            esegui(motore, dst, "-o", nsd, "--force")
            d = json.loads(nsd.read_text())
            s = d["nova"]["ext"][KEY]["summary"]
            file[nome] = {"objects": len(d["objects"]), "stitches": s["stitches"],
                          "manual": s["manualStitches"], "nodes": 0}
            for o in d["objects"]:
                n = sum(len(q["nodes"]) for q in o["paths"])
                file[nome]["nodes"] += n
                r = min((r[0] for r in o[KEY]["records"]), default=0)
                nodi.setdefault(o["stitch"]["type"], []).append((n, nome, r))
    if not file:
        sys.exit("nessun file")
    tipi = {k: {"objects": len(v), "median": median(x[0] for x in v),
                "max": max(v)[0], "maxAt": list(max(v)[1:])} for k, v in sorted(nodi.items())}
    punti, manual = (sum(f[k] for f in file.values()) for k in ("stitches", "manual"))
    oggetti = sorted((f["objects"], n) for n, f in file.items())
    (a.uscita / "misure_nsd.json").write_text(
        json.dumps({"types": tipi, "files": file}, indent=1, ensure_ascii=False) + "\n")
    out = ["| Tipo | Oggetti | Nodi: mediana | Nodi: massimo (file, record) |", "|---|---|---|---|"]
    out += [f"| {k} | {v['objects']} | {v['median']:g} | {v['max']} ({v['maxAt'][0]}, {v['maxAt'][1]}) |"
            for k, v in tipi.items()]
    out += ["", f"Oggetti per file: mediana {median(x[0] for x in oggetti):g}, "
                f"massimo {oggetti[-1][0]} ({oggetti[-1][1]}), {sum(x[0] for x in oggetti)} in {len(file)} file.",
            f"`manual` (B.5): {manual} penetrazioni su {punti}, {100 * manual / punti:.2f}%."]
    testo = "\n".join(out) + "\n"
    (a.uscita / "misure_nsd.md").write_text(testo)
    print(testo, end="")


if __name__ == "__main__":
    main()
