#!/usr/bin/env python3
"""La catena passo per passo, disegnata dai file intermedi del motore.

  catena.py <dst2nsd> <CLI> <cartella> <file> <x0,y0,x1,y1>

Scrive <file>-catena.png: letto, dipinto, classificato, forma, oggetti, ricucito.
"""
import json
import subprocess
import sys
import tempfile
from pathlib import Path

import cairocffi as C
import terna
import vista
from terna import linea

SERVIZIO = {"underlay": (0.90, 0.45, 0.05), "tie": (0.80, 0.10, 0.55), "link": (0.55, 0.55, 0.55)}
REGIONI = [(0.12, 0.37, 0.66), (0.18, 0.50, 0.20), (0.48, 0.25, 0.63), (0.78, 0.54, 0.0),
           (0.0, 0.50, 0.55), (0.64, 0.10, 0.25)]


def main():
    motore, cli, cartella, numero, riquadro = sys.argv[1:]
    cartella = Path(cartella)
    dst = next((terna.RADICE / "engine/tests/dst").glob(f"{numero}-*/disegno.dst"))
    with tempfile.TemporaryDirectory() as t:
        nsd, dopo = f"{t}/o.nsd", f"{t}/o.dst"
        subprocess.run([motore, dst, "-o", nsd, "--dump", t], check=True, capture_output=True)
        subprocess.run([cli, "convert", nsd, dopo], check=True, capture_output=True)
        st, rg, cl, sh = (json.loads(Path(f"{t}/{n}.json").read_text())
                          for n in ("stitches", "regions", "classified", "shapes"))
        d = json.loads(Path(nsd).read_text())
        cucito = vista.leggi(dopo)[0]
    ox, oy = d["nova"]["ext"][terna.CHIAVE]["transform"]["offset"]
    rec = st["records"]

    def sposta(c):
        c.translate(ox, oy)

    def tratto(c, i, w, col):
        if i and rec[i][2] == "stitch":
            c.set_source_rgb(*col)
            c.set_line_width(w)
            linea(c, [rec[i - 1][:2], rec[i][:2]])
            c.stroke()

    def letto(c, w):
        sposta(c)
        for i in range(1, len(rec)):
            tratto(c, i, w * 0.6, (0.35, 0.35, 0.35))
        c.set_source_rgb(0, 0, 0)
        for x, y, k in rec:
            if k == "stitch":
                c.arc(x, y, 0.09, 0, 7)
                c.fill()

    def dipinto(c, w):
        sposta(c)
        c.set_fill_rule(C.FILL_RULE_EVEN_ODD)
        k = 0
        for b in rg["blocks"]:
            for run in b["runs"]:
                for a, z in run["service"]:
                    for i in range(a, z + 1):
                        tratto(c, i, w * 0.6, (0.6, 0.6, 0.6))
                for r in run["regions"]:
                    col = REGIONI[k % len(REGIONI)]
                    k += 1
                    for v in [r["outline"], *r.get("holes", [])]:
                        linea(c, v, True)
                    c.set_source_rgba(*col, 0.45)
                    c.fill_preserve()
                    c.set_source_rgb(*col)
                    c.set_line_width(w * 0.7)
                    c.stroke()

    def classificato(c, w):
        sposta(c)
        for servizio in (False, True):
            for s in cl["layers"]:
                if (s["class"] in SERVIZIO) != servizio:
                    continue
                col = SERVIZIO.get(s["class"]) or terna.COLORI.get(s["class"], (0, 0, 0))
                if not servizio:
                    col = tuple(1 - 0.45 * (1 - v) for v in col)
                for i in range(s["records"][0], s["records"][1] + 1):
                    tratto(c, i, w * (1.6 if servizio else 0.8), col)

    def forma(c, w):
        sposta(c)
        for s in sh["shapes"]:
            for p in s.get("paths") or [{"nodes": [{"p": q} for q in v]} for v in s["geometry"].get("areas", [])]:
                c.set_source_rgb(*terna.COLORI.get(s["kind"], (0, 0, 0)))
                c.set_line_width(w)
                linea(c, terna.curva(p["nodes"], p.get("closed")), p.get("closed"))
                c.stroke()
                for n in p["nodes"]:
                    x, y = n["p"]
                    c.rectangle(x - 0.16, y - 0.16, 0.32, 0.32)
                    c.fill()

    x = list(map(float, riquadro.split(",")))
    for m in (cucito,):
        m[:, [0, 2]] += ox
        m[:, [1, 3]] += oy
    terna.figura(cartella / f"{numero}-catena.png", tuple(x),
                 [letto, dipinto, classificato, forma, lambda c, w: terna.oggetti(c, d, w),
                  lambda c, _: terna.punti(c, cucito, terna.fili_cuciti(d))], 3)


if __name__ == "__main__":
    main()
