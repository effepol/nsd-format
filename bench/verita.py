#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""B.3 e B.4: il motore contro le risposte note (contratto §3.9, §4.9).

  verita.py <CLI> <dst2nsd> [--uscita bench] [508 tatami ...]

B.3 è la quota di oggetti con il tipo giusto, B.4 quella con sottopunto e
fermature del tipo giusto. Due fonti:

- `verita.json` accanto ai DST della raccolta. Non ha coordinate: gli oggetti
  del motore si dividono fra le voci in ordine di cucitura, uno a uno se sono
  tanti quante le voci, se no per rasafilo, per
  pezzi che si toccano o per tipo che cambia, il primo modo che dà tanti pezzi
  quante voci. Se nessuno torna, le voci del file sono tutte sbagliate. Una voce
  è giusta se lo sono tutti i suoi oggetti.
- i file di verità del Designer (`engine/tests/verita/*.nsd`). Oggetto vero e
  oggetto del motore si ricuciono da soli e si accoppiano se hanno in comune
  almeno metà dell'area (IoU ≥ 0,5). Senza compagno, sbagliato. Fuori gli
  alfabeti: lì sottopunti e passaggi sono oggetti a parte, che il motore di
  proposito non rifà; le loro colonne le controlla la prova M3.7.

Le fermature di `verita.json` hanno i nomi del programma d'origine, che non
hanno un corrispondente sicuro nell'NSD: lì si guarda solo se ci sono. Il tipo
si guarda nei file del Designer. Un campo che `verita.json` non dice non conta.
Un riempimento con il solo bordo non si può dire nell'NSD (senza `underlay` il
Designer non cuce neanche il bordo): vale `underlay` con `underlayEdge`.
"""
import argparse
import json
import sys
import tempfile
from pathlib import Path

import cv2
import numpy as np

from bench import KEY, RACCOLTA, esegui, record, solo

VERITA = RACCOLTA.parent / "verita"
SOGLIA = 0.9
TIPI = {"satin": "satin", "satin spezzato": "satin", "schiuma": "satin", "punto steso": "running",
        "punto triplo": "running", "tatami": "fill", "circolare": "fill",
        "riempimento altro": "fill", "appliqué": "applique", "manual": "manual"}
SOTTO = {"satin": {"nessuno": (), "centrale": ("centerWalk",), "contorno": ("contourUnderlay",),
                   "zigzag": ("zigzagUnderlay",)},
         "fill": {"nessuno": (), "perpendicolare": ("underlay",),
                  "bordo": ("underlay", "underlayEdge"), "incrociato": ("underlay", "underlayCross")}}
CHIAVI = {"satin": ("centerWalk", "contourUnderlay", "zigzagUnderlay"),
          "fill": ("underlay", "underlayEdge", "underlayCross")}
R = 10  # celle per mm


def sottopunto(o):
    return {k for k in CHIAVI.get(o["stitch"]["type"], ()) if o["stitch"].get(k) is True}


def fermature(o, macchina):
    """Lo stile all'inizio e alla fine, `None` dove non c'è."""
    dove = o.get("ties") or "both"
    if not macchina.get("ties", True):
        dove = "none"

    def stile(capo, chiave):
        if dove not in ("both", capo):
            return None
        return (o.get("lock") or {}).get(capo) or macchina.get(chiave) or "halfStitch"

    return stile("start", "lockStart"), stile("end", "lockEnd")


def riquadro(o):
    p = np.array([n["p"] for q in o["paths"] for n in q["nodes"]], float)
    return p.min(0), p.max(0)


def pezzi(oggetti, quanti):
    """Gli oggetti divisi in `quanti` gruppi di seguito, o niente."""
    def taglia(nuovo):
        out = [[oggetti[0]]]
        for a, b in zip(oggetti, oggetti[1:]):
            if nuovo(a, b, out[-1]):
                out.append([])
            out[-1].append(b)
        return out

    def staccato(_, b, gruppo):
        (l, h) = riquadro(b)
        return all((np.maximum(l - y, x - h) > 0.3).any() for x, y in map(riquadro, gruppo))

    if quanti == 1:
        return [oggetti]
    # Tanti oggetti quante voci: uno per voce, nell'ordine. Il tipo di ognuno
    # dice se non e' vero (606: 43 e 43, con le stelle sopra il campo).
    if len(oggetti) == quanti:
        return [[o] for o in oggetti]
    for nuovo in (lambda a, b, g: a.get("trimAfter") is True, staccato,
                  lambda a, b, g: a["stitch"]["type"] != b["stitch"]["type"]):
        out = taglia(nuovo)
        if len(out) == quanti:
            return out
    return None


def a_mano(motore, t, solo_questi):
    """Le righe dei `verita.json`: file, voce, tipo, sottopunto, fermature, nota."""
    righe = []
    for f in sorted(RACCOLTA.glob("*/verita.json")):
        nome = f.parent.name
        if solo_questi and not any(nome.startswith(x) for x in solo_questi):
            continue
        voci = json.loads(f.read_text())["oggetti"]
        esito = Path(t) / "v.nsd"
        esegui(motore, next(f.parent.glob("*.dst")), "-o", esito, "--force")
        d = json.loads(esito.read_text())
        oggetti = [o for o in d["objects"] if o[KEY].get("recognized") != "link"]
        gruppi = pezzi(oggetti, len(voci))
        for i, v in enumerate(voci):
            riga = {"file": nome, "n": v["n"], "want": v["tipo"]}
            righe.append(riga)
            if v["tipo"] not in TIPI:
                riga["note"] = "tipo che l'NSD non dice con un oggetto: fuori dal conto"
                continue
            if gruppi is None:
                riga.update(type=False, note=f"{len(oggetti)} oggetti per {len(voci)} voci")
                continue
            g, tipo = gruppi[i], TIPI[v["tipo"]]
            riga["got"] = [o["stitch"]["type"] for o in g]
            riga["type"] = all(x == tipo for x in riga["got"])
            if v["tipo"] in ("tatami", "circolare"):
                metodo = {"tatami": "tatami", "circolare": "circular"}[v["tipo"]]
                riga["type"] &= all(o["stitch"].get("method") == metodo for o in g)
            if v["tipo"] == "schiuma":
                riga["type"] &= all("foam" in o["stitch"] for o in g)
            if "sottopunto" in v and tipo in SOTTO:
                vuole = {k for s in v["sottopunto"] for k in SOTTO[tipo].get(s, ("?",))}
                riga["underlay"] = all(sottopunto(o) == vuole for o in g)
                if not riga["underlay"]:
                    riga["note"] = f"sottopunto {[sorted(sottopunto(o)) for o in g]}, atteso {sorted(vuole)}"
            if "fermatura_inizio" in v or "fermatura_fine" in v:
                m = d.get("machine") or {}
                ha = fermature(g[0], m)[0], fermature(g[-1], m)[1]
                no = ("NO", "nessuna")
                chieste = [(h is not None) == (v[k] not in no)
                           for h, k in zip(ha, ("fermatura_inizio", "fermatura_fine")) if k in v]
                riga["ties"] = all(chieste)
    return righe


def dipinto(cli, motore, d, o, t):
    """L'area dell'oggetto cucito da solo, e l'angolo del suo riquadro in celle."""
    uno, dst = Path(t) / "u.nsd", Path(t) / "u.dst"
    uno.write_text(json.dumps(solo(d, o)))
    esegui(cli, "convert", uno, dst)
    p = np.array([r[:2] for r in record(motore, dst, t) if r[2] == "stitch"], float)
    if len(p) < 2:
        return None
    # Relativi al punto d'inizio del file: il telaio dei due non è lo stesso.
    p = np.round(p * R).astype(int)
    angolo = p.min(0) - 8
    a = np.zeros(p.max(0)[::-1] - angolo[::-1] + 9, np.uint8)
    cv2.polylines(a, [(p - angolo).astype(np.int32).reshape(-1, 1, 2)], False, 1, 4)
    return cv2.morphologyEx(a, cv2.MORPH_CLOSE, np.ones((9, 9), np.uint8)), angolo


def iou(a, b):
    (x, p), (y, q) = a, b
    l = np.maximum(p, q)
    h = np.minimum(p + x.shape[::-1], q + y.shape[::-1])
    if (h <= l).any():
        return 0.0
    def parte(m, o):
        return m[l[1] - o[1]:h[1] - o[1], l[0] - o[0]:h[0] - o[0]]
    c = int((parte(x, p) & parte(y, q)).sum())
    return c / (int(x.sum()) + int(y.sum()) - c)


def del_designer(cli, motore, t, solo_questi):
    righe = []
    for f in sorted(VERITA.glob("*.nsd")):
        if solo_questi and not any(f.stem.startswith(x) for x in solo_questi):
            continue
        if f.stem.startswith("alfabeto-"):
            continue
        vero = json.loads(f.read_text())
        esito = Path(t) / "v.nsd"
        esegui(motore, f.with_suffix(".dst"), "-o", esito, "--force")
        mio = json.loads(esito.read_text())
        veri = [(o, dipinto(cli, motore, vero, o, t)) for o in vero["objects"]]
        miei = [(o, dipinto(cli, motore, mio, o, t)) for o in mio["objects"]
                if o[KEY].get("recognized") != "link"]
        presi = set()
        punti = sorted(((iou(a[1], b[1]), i, j) for i, a in enumerate(veri) if a[1]
                        for j, b in enumerate(miei) if b[1]), key=lambda x: (-x[0], x[1], x[2]))
        di = {}
        for s, i, j in punti:
            if s < 0.5:
                break
            if i not in di and j not in presi:
                di[i] = j
                presi.add(j)
        for i, (o, _) in enumerate(veri):
            riga = {"file": f.stem, "n": i + 1, "want": o["stitch"]["type"]}
            righe.append(riga)
            if i not in di:
                riga.update(type=False, note="nessun oggetto con metà dell'area in comune")
                continue
            m = miei[di[i]][0]
            riga["got"] = [m["stitch"]["type"]]
            riga["type"] = m["stitch"]["type"] == o["stitch"]["type"]
            if riga["type"] and o["stitch"]["type"] in CHIAVI and not o["stitch"].get("underlayAuto"):
                riga["underlay"] = sottopunto(m) == sottopunto(o)
            a, b = (fermature(x, y.get("machine") or {}) for x, y in ((o, vero), (m, mio)))
            riga["ties"] = a == b
            if not riga["ties"]:
                riga["note"] = f"fermature {b}, attese {a}"
    return righe


def quota(righe, chiave):
    x = [r[chiave] for r in righe if chiave in r]
    return sum(x), len(x)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("cli")
    p.add_argument("motore")
    p.add_argument("--uscita", type=Path, default=Path(__file__).resolve().parent)
    p.add_argument("file", nargs="*")
    a = p.parse_args()
    cli, motore = Path(a.cli).resolve(), Path(a.motore).resolve()
    a.uscita.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as t:
        fonti = {"verita.json": a_mano(motore, t, a.file),
                 "file del Designer": del_designer(cli, motore, t, a.file)}
    (a.uscita / "verita.json").write_text(json.dumps(fonti, indent=1, ensure_ascii=False) + "\n")
    out = ["| Risposte note | B.3 tipo | B.4 sottopunto | B.4 fermature |", "|---|---|---|---|"]
    basso = False
    for nome, righe in fonti.items():
        celle = []
        for k in ("type", "underlay", "ties"):
            si, n = quota(righe, k)
            basso |= n > 0 and si < SOGLIA * n
            celle.append(f"{si}/{n} ({100 * si / n:.1f}%)" if n else "–")
        out.append(f"| {nome} | {' | '.join(celle)} |")
    out += ["", "Da guardare:", ""]
    for nome, righe in fonti.items():
        for r in righe:
            if "type" not in r or not all(r.get(k, True) for k in ("type", "underlay", "ties")):
                out.append(f"- {r['file']} {r['n']}: {r['want']} → {', '.join(r.get('got', [])) or '–'}. {r.get('note', '')}")
    testo = "\n".join(out) + "\n"
    (a.uscita / "verita.md").write_text(testo)
    print(testo, end="")
    if basso:
        sys.exit("sotto il 90%")


if __name__ == "__main__":
    main()
