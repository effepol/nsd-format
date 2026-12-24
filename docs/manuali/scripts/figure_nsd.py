#!/usr/bin/env python3
"""Le figure del manuale «Il formato NSD», dai `.nsd` del repository.

  figure_nsd.py <CLI> <cartella> <605.nsd>

Ogni punto cucito viene dal CLI di NOVAstitch Designer. <605.nsd> è quello
scritto dal motore: serve per il gruppo «Dividi e dirigi».
"""
import copy
import json
import math
import subprocess
import sys
import tempfile
from pathlib import Path

import terna
import vista
from terna import RADICE, linea

ESEMPI, VERITA = RADICE / "examples", RADICE / "engine/tests/verita"
BLU, ROSSO = terna.COLORI["satin"], (0.80, 0.07, 0.10)
METODI = ["tatami", "contour", "spiral", "circular", "radial", "meander", "stipple", "cross"]


def cuci(cli, d):
    """I tratti cuciti dal CLI, nel piano del `.nsd`."""
    with tempfile.TemporaryDirectory() as t:
        d = copy.deepcopy(d)
        d.setdefault("options", {})["origin"] = [0, 0]  # il DST parte dall'angolo del telaio
        Path(f"{t}/a.nsd").write_text(json.dumps(d))
        subprocess.run([cli, "convert", f"{t}/a.nsd", f"{t}/a.dst"], check=True, capture_output=True)
        return vista.leggi(f"{t}/a.dst")[0]


def nodi(c, vie, w, maniglie=True):
    for p in vie:
        for n in p["nodes"]:
            x, y = n["p"]
            for k in ("i", "o") if maniglie else ():
                if k in n:
                    c.set_source_rgb(*ROSSO)
                    c.set_line_width(w * 0.6)
                    linea(c, [n["p"], n[k]])
                    c.stroke()
                    c.arc(*n[k], w * 1.6, 0, 7)
                    c.fill()
            c.set_source_rgb(0, 0, 0)
            c.rectangle(x - w * 1.8, y - w * 1.8, w * 3.6, w * 3.6)
            c.fill()


def vie(c, percorsi, w, col=(0, 0, 0)):
    for p in percorsi:
        c.set_source_rgb(*col)
        c.set_line_width(w)
        linea(c, terna.curva(p["nodes"], p.get("closed")), p.get("closed"))
        c.stroke()


def intorno(d, margine=2, rapporto=None):
    """Il riquadro degli oggetti, con le proporzioni larghezza/altezza date."""
    q = [p for o in d["objects"] for v in o["paths"] if v["nodes"]
         for p in terna.curva(v["nodes"], v.get("closed"))]
    x, y = zip(*q)
    x0, y0, x1, y1 = min(x) - margine, min(y) - margine, max(x) + margine, max(y) + margine
    if rapporto:
        w, h = x1 - x0, y1 - y0
        if w / h < rapporto:
            m = (h * rapporto - w) / 2
            x0, x1 = x0 - m, x1 + m
        else:
            m = (w / rapporto - h) / 2
            y0, y1 = y0 - m, y1 + m
    return x0, y0, x1, y1


VARIETA = [
    ("fill", {}),
    ("fill", {"offsetPattern": [0, 0.5]}),
    ("fill", {"lengthPattern": [4, 2]}),
    ("fill", {"lengthRange": [2, 4], "offsetRange": [0, 1]}),
    ("satin", {}),
    ("satin", {"splitOffsetPattern": [0, 0.25, 0.5, 0.75]}),
]


def aghi(t):
    """Il filo sottile e le penetrazioni: è lì che si vede una varietà."""
    def disegna(c, _):
        c.set_source_rgb(0.62, 0.70, 0.82)
        c.set_line_width(0.10)
        for x0, y0, x1, y1, _k in t:
            linea(c, [(x0, y0), (x1, y1)])
            c.stroke()
        c.set_source_rgb(*BLU)
        for x, y in t[:, 2:4]:
            c.arc(x, y, 0.15, 0, 7)
            c.fill()
    return disegna


def telaio(c, t, w):
    """L'area che si cuce, piena, e l'esterno tratteggiato se il file lo dice."""
    def rettangolo(larghezza, altezza, r):
        x, y = larghezza / 2, altezza / 2
        for cx, cy, a in ((x - r, r - y, -90), (x - r, y - r, 0), (r - x, y - r, 90), (r - x, r - y, 180)):
            c.arc(cx, cy, r, math.radians(a), math.radians(a + 90))
        c.close_path()

    if "outer" in t:
        rettangolo(t["outer"]["width"], t["outer"]["height"], t.get("cornerRadius", 0))
        c.set_source_rgb(0.45, 0.45, 0.45)
        c.set_line_width(w)
        c.set_dash([3, 3])
        c.stroke()
        c.set_dash([])
    rettangolo(t["width"], t["height"], t.get("cornerRadius", 0))
    c.set_source_rgba(*BLU, 0.18)
    c.fill_preserve()
    c.set_source_rgb(*BLU)
    c.set_line_width(w * 1.5)
    c.stroke()


def main():
    cli, cartella, motore = sys.argv[1:]
    cartella = Path(cartella)

    def leggi(f):
        return json.loads(Path(f).read_text())

    def cucito(d):
        t, fili = cuci(cli, d), terna.fili_cuciti(d)
        return lambda c, _: terna.punti(c, t, fili)

    def ogg(d):
        return lambda c, w: terna.oggetti(c, d, w)

    # un satin tra due binari: nodi e maniglie, linee di direzione, punti
    d = leggi(VERITA / "satin-ci.nsd")

    def binari(c, w):
        vie(c, d["objects"][0]["paths"], w, BLU)
        nodi(c, d["objects"][0]["paths"], w)

    terna.figura(cartella / "nsd-satin.png", intorno(d, 5.5, 1.3), [binari, ogg(d), cucito(d)])

    # l'angolo nei quattro stili
    a = [leggi(VERITA / f"satin-angolo-90{s}.nsd") for s in ("", "-mitred", "-capped", "-overlap")]
    r = (62, 48.5, 88, 66)
    terna.figura(cartella / "nsd-angoli.png", r, [ogg(x) for x in a] + [cucito(x) for x in a], 4)

    # un gruppo «Dividi e dirigi»: la A di RACING
    d6 = leggi(motore)
    g = next(g for g in d6["nova"]["splitGroups"] if g["id"] == "g4")
    pezzi = {**d6, "objects": [o for o in d6["objects"] if o["id"] in g["pieceIds"]]}

    def sorgente(c, w):
        vie(c, g["source"]["paths"], w)
        nodi(c, g["source"]["paths"], w)
        for k, col in (("cuts", ROSSO), ("laps", (0.90, 0.45, 0.05)), ("rungs", BLU)):
            c.set_source_rgb(*col)
            c.set_line_width(w * 1.6)
            for l in g.get(k, []):
                linea(c, l)
                c.stroke()

    terna.figura(cartella / "nsd-gruppo.png", intorno(pezzi, 1.5, 1.45),
                 [sorgente, ogg(pezzi), cucito(pezzi)])

    # i metodi del riempimento, sulla stessa sagoma
    base = leggi(ESEMPI / "minimal.nsd")
    disegni = []
    for m in METODI:
        x = copy.deepcopy(base)
        x["objects"] = x["objects"][:1]
        k = [[43.5, 38], [56.5, 38], [60, 41.5], [60, 58.5], [56.5, 62], [43.5, 62], [40, 58.5],
             [40, 41.5]]
        x["objects"][0]["paths"] = [{"closed": True, "nodes": [{"p": p} for p in k]}]
        x["objects"][0]["stitch"] = {"type": "fill", "method": m, "underlay": False,
                                     "rowSpacing": 0.25 if m == "tatami" else 0.8}
        disegni.append(cucito(x))
    terna.figura(cartella / "nsd-metodi.png", (38.5, 36.5, 61.5, 63.5), disegni, 4)

    # le varietà: la stessa sagoma e la stessa densità, cambia dove cade l'ago
    disegni = []
    for tipo, varieta in VARIETA:
        x = copy.deepcopy(base)
        x["objects"] = x["objects"][:1]
        if tipo == "fill":
            forma = [{"closed": True, "nodes": [{"p": p} for p in
                                                ([42, 44], [58, 44], [58, 56], [42, 56])]}]
            punto = {"type": "fill", "underlay": False, "rowSpacing": 0.4, "maxStitchLength": 4}
        else:
            forma = [{"closed": False, "nodes": [{"p": [a, y]} for a in (42, 58)]} for y in (44, 56)]
            punto = {"type": "satin", "spacing": 0.8, "centerWalk": False, "maxStitchLength": 4}
        x["objects"][0] |= {"paths": forma, "stitch": punto | varieta}
        disegni.append(aghi(cuci(cli, x)))
    terna.figura(cartella / "nsd-varieta.png", (41, 43, 59, 57), disegni, 3)

    # i tre telai di presets.nsd, in proporzione
    telai = [p["data"] for p in leggi(ESEMPI / "presets.nsd")["presets"] if p["type"] == "hoop"]
    terna.figura(cartella / "nsd-telai.png", (-130, -100, 130, 100),
                 [lambda c, w, t=t: telaio(c, t, w) for t in telai])

    # gli esempi
    for nome, margine, rapporto in (("minimal", 3, 1.35), ("Stemma", 3, None)):
        d = leggi(ESEMPI / f"{nome}.nsd")
        terna.figura(cartella / f"nsd-{nome}.png", intorno(d, margine, rapporto), [ogg(d), cucito(d)])


if __name__ == "__main__":
    main()
