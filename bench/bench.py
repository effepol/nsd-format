#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Il banco di prova: lo scarto di ogni oggetto riconosciuto (contratto §3.9, B.2).

  bench.py <CLI> <dst2nsd> [--uscita bench] [501 605 ...]

Per ogni DST della raccolta il motore scrive il `.nsd`; ogni oggetto
riconosciuto si ricuce da solo con il CLI, senza sottopunto e fermature (come in
B.6), e i suoi buchi si confrontano con quelli dell'originale, cioè le
penetrazioni dei suoi `records` meno quello che è diventato un parametro.

Lo scarto è la distanza di Chamfer simmetrica: da ogni buco al più vicino
dell'altra parte, nei due versi. `mean` è la media delle due medie, `max` il più
grande. Dice quanto lontano cade l'ago, non se il disegno è giusto: righe
sfasate di mezzo passo danno uno scarto anche quando area e direzione sono
uguali (D6). Si riporta e non fa fallire niente.

Il rapporto conta a parte i buchi a oltre 3 mm dall'altra parte. Dell'originale:
tragitti e avanzi messi in conto a un oggetto lontano. Del ricucito: filo dove
l'originale non ne ha.

Uscite, nella cartella `--uscita`:

- `report.json` e `report.md`;
- `nsd/<file>.nsd`: copie con `deviation` in ogni oggetto misurato. Il `.nsd`
  del motore non ce l'ha (§2.7).
"""
import argparse
import copy
import json
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np

KEY = "io.github.effepol.recognition"
RACCOLTA = Path(__file__).resolve().parents[1] / "engine/tests/dst"
LIMITE = 0.3  # B.2, mm: indicazione, non limite
LONTANO = 3.0  # mm
UNDER = {"satin": ("centerWalk", "contourUnderlay", "zigzagUnderlay"),
         "fill": ("underlay", "underlayEdge")}


def esegui(*comando):
    r = subprocess.run([str(c) for c in comando], capture_output=True, text=True)
    if r.returncode:
        sys.exit(f"{comando[0]}: {r.stderr.strip()}")


def record(motore, dst, cartella):
    """I record di un file, letti dal motore: posizione (mm) e comando."""
    esito = Path(cartella) / "letto.json"
    esegui(motore, dst, "-o", esito, "--stop-after", "read", "--force")
    return json.loads(esito.read_text())["records"]


def intervalli(elenco):
    return {i for a, b in elenco for i in range(a, b + 1)}


def solo(disegno, oggetto):
    """Il disegno con quell'oggetto e basta, senza quello che sta sotto."""
    d = copy.deepcopy({k: v for k, v in disegno.items() if k not in ("objects", "groups")})
    o = copy.deepcopy(oggetto)
    for k in UNDER.get(o["stitch"]["type"], ()):
        o["stitch"][k] = False
    o["ties"] = "none"
    for k in ("trimAfter", "link", "lock"):
        o.pop(k, None)
    d["objects"] = [o]
    return d


def vicini(a, b):
    """Da ogni punto di `a`, la distanza dal più vicino di `b`."""
    out = np.empty(len(a))
    for i in range(0, len(a), 1024):
        q = a[i:i + 1024, None, :] - b[None, :, :]
        out[i:i + 1024] = np.sqrt((q * q).sum(2).min(1))
    return out


def griglia(a, b, passo=2.0):
    """Come `vicini`, a quadretti: i disegni grandi hanno 40.000 buchi."""
    if len(a) * len(b) < 4_000_000:
        return vicini(a, b)
    celle = {}
    for i, k in enumerate(map(tuple, np.floor(b / passo).astype(int))):
        celle.setdefault(k, []).append(i)
    gruppi = {}
    for i, k in enumerate(map(tuple, np.floor(a / passo).astype(int))):
        gruppi.setdefault(k, []).append(i)
    out = np.full(len(a), np.inf)
    for (x, y), chi in gruppi.items():
        qui = [i for dx in (-1, 0, 1) for dy in (-1, 0, 1) for i in celle.get((x + dx, y + dy), ())]
        if qui:
            out[chi] = vicini(a[chi], b[qui])
    # Oltre un quadretto il più vicino può stare più in là: si cerca ovunque.
    lontani = np.flatnonzero(out > passo)
    if len(lontani):
        out[lontani] = vicini(a[lontani], b)
    return out


def scarto(a, b):
    """Media, massimo, e quanti buchi stanno lontani: dell'originale, del ricucito."""
    ab, ba = griglia(a, b), griglia(b, a)
    return ((ab.mean() + ba.mean()) / 2, max(ab.max(), ba.max()),
            int((ab > LONTANO).sum()), int((ba > LONTANO).sum()))


def misura(cli, motore, dst, copia, t):
    esegui(motore, dst, "-o", copia, "--force")
    disegno = json.loads(copia.read_text())
    offset = np.array(disegno["nova"]["ext"][KEY]["transform"]["offset"])
    origine = np.array(disegno["options"]["origin"])
    st = record(motore, dst, t)
    uno, ricucito = Path(t) / "uno.nsd", Path(t) / "uno.dst"
    righe = []
    for o in disegno["objects"]:
        nota = o[KEY]
        if o["stitch"]["type"] == "manual":
            continue
        suoi = intervalli(nota["records"])
        for a in nota.get("absorbed") or []:
            suoi -= intervalli([a["records"]])
        prima = np.array([st[i][:2] for i in sorted(suoi) if st[i][2] == "stitch"], float)
        uno.write_text(json.dumps(solo(disegno, o)))
        esegui(cli, "convert", uno, ricucito)
        dopo = np.array([r[:2] for r in record(motore, ricucito, t) if r[2] == "stitch"], float)
        if not len(prima) or not len(dopo):
            continue
        # Tutti e due nel telaio: il CLI parte da `options.origin`.
        media, massimo, persi, inventati = scarto(prima + offset, dopo + origine)
        nota["deviation"] = {"mean": round(float(media), 3), "max": round(float(massimo), 3)}
        righe.append({"id": o["id"], "type": o["stitch"]["type"],
                      "record": min(r[0] for r in nota["records"]),
                      "penetrations": len(prima), **nota["deviation"],
                      "farOriginal": persi, "farSewn": inventati})
    copia.write_text(json.dumps(disegno, indent=2, ensure_ascii=False) + "\n")
    return righe


def medie(righe):
    n = sum(r["penetrations"] for r in righe)
    return round(sum(r["mean"] * r["penetrations"] for r in righe) / n, 3) if n else None


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("cli")
    p.add_argument("motore")
    p.add_argument("--uscita", type=Path, default=Path(__file__).resolve().parent)
    p.add_argument("file", nargs="*")
    a = p.parse_args()
    cli, motore = Path(a.cli).resolve(), Path(a.motore).resolve()
    (a.uscita / "nsd").mkdir(parents=True, exist_ok=True)
    versione = subprocess.run([str(motore), "--version"], capture_output=True, text=True).stdout.strip()
    esito = {"engine": versione, "limit": LIMITE, "files": {}}
    with tempfile.TemporaryDirectory() as t:
        for dst in sorted(RACCOLTA.glob("*/*.dst")):
            nome = dst.parent.name
            if a.file and not any(nome.startswith(f) for f in a.file):
                continue
            righe = misura(cli, motore, dst, a.uscita / "nsd" / f"{nome}.nsd", t)
            esito["files"][nome] = {"mean": medie(righe), "objects": righe}
    tutte = [r for f in esito["files"].values() for r in f["objects"]]
    tipi = sorted({r["type"] for r in tutte})
    esito["mean"] = medie(tutte)
    esito["types"] = {k: medie([r for r in tutte if r["type"] == k]) for k in tipi}
    (a.uscita / "report.json").write_text(json.dumps(esito, indent=1) + "\n")

    out = [f"Scarto medio dei buchi (B.2), indicazione sotto {LIMITE} mm. {versione}", "",
           "| File | Scarto medio (mm) | Oggetti | Oltre 0,3 mm | Buchi lontani: originale, ricucito | Il peggiore: record, tipo, media, massimo |",
           "|---|---|---|---|---|---|"]
    for nome, f in esito["files"].items():
        r = f["objects"]
        if not r:
            out.append(f"| {nome} | – | 0 | 0 | – | solo `manual` |")
            continue
        w = max(r, key=lambda x: x["mean"])
        segno = " ▲" if f["mean"] >= LIMITE else ""
        out.append(f"| {nome} | {f['mean']:.2f}{segno} | {len(r)} | {sum(x['mean'] >= LIMITE for x in r)} "
                   f"| {sum(x['farOriginal'] for x in r)}, {sum(x['farSewn'] for x in r)} "
                   f"| {w['record']}, {w['type']}, {w['mean']:.2f}, {w['max']:.1f} |")
    out.append(f"| **{len(esito['files'])} file** | **{esito['mean']:.2f}** | {len(tutte)} "
               f"| {sum(x['mean'] >= LIMITE for x in tutte)} "
               f"| {sum(x['farOriginal'] for x in tutte)}, {sum(x['farSewn'] for x in tutte)} | "
               + ", ".join(f"{k} {v:.2f}" for k, v in esito["types"].items()) + " |")
    testo = "\n".join(out) + "\n"
    (a.uscita / "report.md").write_text(testo)
    print(testo, end="")


if __name__ == "__main__":
    main()
