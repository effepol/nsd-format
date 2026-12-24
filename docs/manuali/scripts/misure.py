#!/usr/bin/env python3
"""I numeri del manuale: ogni versione del motore sulla stessa raccolta.

  misure.py <CLI> <uscita.json> --oggi <dst2nsd>
            --banco <uscita di b6_b7_novastitch> <tappa>=<dst2nsd> ...

La raccolta è `engine/tests/dst` di questo commit, uguale per tutte le versioni.
Per ognuna: quota di `manual`, oggetti, nodi, e le misure di B.8
(`tools/misure/vista.py`). I campi senza tappa davanti sono del motore di oggi
(--oggi), e così il banco B.6/B.7 e i file PES e JEF.
"""
import argparse
import json
import re
import subprocess
import tempfile
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from terna import CHIAVE, RADICE

RACCOLTA = RADICE / "engine/tests/dst"


def traduci(motore, f):
    with tempfile.TemporaryDirectory() as t:
        o = Path(t) / "o.nsd"
        subprocess.run([motore, f, "-o", o], check=True, capture_output=True)
        return json.loads(o.read_text())


def tipi(d):
    return Counter(o["stitch"]["type"] for o in d["objects"])


def versione(motore, cli):
    file = sorted(RACCOLTA.glob("*/disegno.dst"))
    with ThreadPoolExecutor() as p:
        tutti = list(p.map(lambda f: traduci(motore, f), file))
    s = [d["nova"]["ext"][CHIAVE]["summary"] for d in tutti]
    with tempfile.TemporaryDirectory() as t:
        r = Path(t) / "b8.json"
        subprocess.run(["python3", RADICE / "tools/misure/vista.py", cli, motore, "--rapporto", r],
                       check=True, capture_output=True)
        b8 = json.loads(r.read_text()).values()
    punti = sum(x["stitches"] for x in s)
    return {
        "file": len(file), "punti": punti,
        "manual": round(100 * sum(x["manualStitches"] for x in s) / punti, 2),
        "oggetti": sum(len(d["objects"]) for d in tutti),
        "nodi": sum(len(p["nodes"]) for d in tutti for o in d["objects"] for p in o["paths"]),
        "b8_file": len(b8),
        "area": round(sum(x["area"] for x in b8) / len(b8), 1),
        "direzione": round(sum(x["direzione"] for x in b8) / len(b8), 1),
        "tagli_prima": sum(x["tagli"][0] for x in b8), "tagli": sum(x["tagli"][1] for x in b8),
    }


def main():
    a = argparse.ArgumentParser(description=__doc__,
                                formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("cli")
    a.add_argument("uscita", type=Path)
    a.add_argument("tappe", nargs="+")
    a.add_argument("--banco", type=Path, required=True)
    a.add_argument("--oggi", type=Path, required=True)
    o = a.parse_args()
    esito, motore = {}, o.oggi.resolve()
    for t in o.tappe:
        nome, f = t.split("=")
        v = versione(Path(f).resolve(), o.cli)
        print(nome, v, flush=True)
        esito |= {f"{nome}_{k}": x for k, x in v.items()}
    esito |= versione(motore, o.cli)

    # il banco oggetto per oggetto: «satin: 773 oggetti, area 93.7%, direzione …»
    for m in re.finditer(r"^(\w+): (\d+) oggetti, area ([\d.]+)%, direzione ([\d.]+)%, "
                         r"buoni ([\d.]+)%", o.banco.read_text(), re.M):
        esito |= {f"b6_{m[1]}_{k}": float(x) if "." in x else int(x)
                  for k, x in zip(("oggetti", "area", "direzione", "buoni"), m.groups()[1:])}

    # gli stessi disegni da PES e JEF: stessi tipi, stesso numero di oggetti
    uguali, altri = 0, []
    formati = sorted((RADICE / "engine/tests/formati/novastitch").iterdir())
    for f in formati:
        da_dst = next(RACCOLTA.glob(f"{f.stem}/disegno.dst"))
        if tipi(traduci(motore, f)) == tipi(traduci(motore, da_dst)):
            uguali += 1
        else:
            altri.append(f.name)
    esito |= {"formati": len(formati), "formati_uguali": uguali,
              "formati_diversi": ", ".join(altri) or "nessuno"}
    o.uscita.write_text(json.dumps(esito, indent=1, ensure_ascii=False) + "\n")
    print(esito)


if __name__ == "__main__":
    main()
