#!/usr/bin/env python3
"""Quali oggetti cambiano quando si muove una soglia.

  soglie.py <dst2nsd> <uscita.json> sezione.nome=valore[,valore...] ...

Per ogni valore rifà la raccolta e confronta con la configurazione di oggi il
tipo di ogni punto. Stampa gli intervalli di record che cambiano tipo.
"""
import json
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from itertools import groupby
from pathlib import Path

DST = Path(__file__).resolve().parents[2] / "engine/tests/dst"


def tipi(motore, file, soglia=None):
    """Tipo di ogni record, e quali gruppi hanno il sottopunto per primo."""
    with tempfile.TemporaryDirectory() as t:
        arg = [motore, str(file / "disegno.dst"), "-o", f"{t}/x.nsd", "--dump", f"{t}/d"]
        if soglia:
            (sezione, nome), valore = soglia
            Path(f"{t}/c.json").write_text(json.dumps({sezione: {nome: valore}}))
            arg += ["--config", f"{t}/c.json"]
        r = subprocess.run(arg, capture_output=True, text=True)
        if r.returncode:
            sys.exit(f"{file.name}: {r.stderr}")
        d = json.loads(next(Path(t, "d").rglob("objects.json")).read_text())
        primi = json.loads(Path(f"{t}/x.nsd").read_text())["nova"].get("splitGroups") or []
    di = {}
    for o in d["objects"]:
        for a, b in o["recognition"]["records"]:
            for i in range(a, b + 1):
                di[i] = o["stitch"]["type"]
    return di, sum(g.get("underlay") == "first" for g in primi)


def cambi(prima, dopo):
    chiave = lambda i: (prima.get(i), dopo.get(i))
    fuori = []
    for k, g in groupby(sorted(set(prima) | set(dopo)), chiave):
        g = list(g)
        if k[0] != k[1] and len(g) >= 6:
            fuori.append([g[0], g[-1], len(g), *k])
    return fuori


def main():
    motore, uscita, *soglie = sys.argv[1:]
    file = sorted(p for p in DST.iterdir() if (p / "disegno.dst").exists())
    tutto = {}
    with ThreadPoolExecutor(2) as ex:
        base = list(ex.map(lambda f: tipi(motore, f), file))
        for s in soglie:
            nome, valori = s.split("=")
            for v in valori.split(","):
                nuovi = ex.map(lambda f: tipi(motore, f, (nome.split("."), float(v))), file)
                fuori = {}
                for f, a, b in zip(file, base, nuovi):
                    c = cambi(a[0], b[0])
                    if a[1] != b[1]:
                        c.append(["gruppi first", a[1], b[1]])
                    if c:
                        fuori[f.name[:3]] = c
                tutto[f"{nome}={v}"] = fuori
                print(f"{nome}={v}: {len(fuori)} file", flush=True)
                for n, c in fuori.items():
                    print("  ", n, c[:8], "…" if len(c) > 8 else "")
    json.dump(tutto, open(uscita, "w"), indent=1)


if __name__ == "__main__":
    main()
