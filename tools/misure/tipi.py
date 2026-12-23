#!/usr/bin/env python3
"""Tavola d'insieme: l'originale e gli oggetti del motore colorati per tipo.

  tipi.py <uscita.png> <cartella del --dump di dst2nsd> [<x0,y0,x1,y1>]

Rosso: punto steso che ricalca una copertura punto per punto (un percorso con
quasi un nodo per penetrazione): un `manual` mascherato, che B.6 non vede.
"""
import json
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt  # noqa: E402
from tavola import curva  # noqa: E402

COLORI = {"satin": "#1f5fa8", "fill": "#3a7d34", "running": "#8a8f96", "finto": "#d0021b",
          "manual": "#c78a00", "applique": "#7b3fa0"}
NOMI = {"satin": "satin", "fill": "riempimento", "running": "punto steso",
        "finto": "punto steso finto (ricalca i punti)", "manual": "punti sciolti",
        "applique": "appliqué"}


def finto(o):
    r = o["recognition"]
    punti = sum(b - a + 1 for a, b in r["records"])
    punti -= sum(b - a + 1 for x in r.get("absorbed") or [] for a, b in [x["records"]])
    nodi = sum(len(p["nodes"]) for p in o["paths"])
    return o["stitch"]["type"] == "running" and nodi >= 40 and nodi >= 0.25 * punti


def main():
    uscita, cartella = sys.argv[1:3]
    rec = json.load(open(f"{cartella}/stitches.json"))["records"]
    ogg = json.load(open(f"{cartella}/objects.json"))["objects"]
    p = [r for r in rec if r[2] == "stitch"]
    x0, y0, x1, y1 = (min(r[0] for r in p) - 2, min(r[1] for r in p) - 2,
                      max(r[0] for r in p) + 2, max(r[1] for r in p) + 2)
    if len(sys.argv) > 3:
        x0, y0, x1, y1 = map(float, sys.argv[3].split(","))
    alto = 10 * (y1 - y0) / (x1 - x0)
    fig, assi = plt.subplots(1, 2, figsize=(20, min(alto, 14) + 0.6))
    for a, b in zip(rec, rec[1:]):
        if b[2] == "stitch" and a[2] != "color":
            assi[0].plot([a[0], b[0]], [a[1], b[1]], color="#30343a", lw=0.35)
    visti = set()
    for o in ogg:
        t = "finto" if finto(o) else o["stitch"]["type"]
        for s in o["paths"]:
            if len(s["nodes"]) < 2:
                continue
            q = curva(s["nodes"], s.get("closed"))
            assi[1].plot(*zip(*q), color=COLORI[t], lw=0.5 if t == "finto" else 1.3,
                         label=None if t in visti else NOMI[t])
            visti.add(t)
        n = [q["p"] for s in o["paths"] for q in s["nodes"]]
        if t != "running" and x0 < n[0][0] < x1 and y0 < n[0][1] < y1:
            m = [sum(v) / len(n) for v in zip(*n)]
            assi[1].text(*m, o["id"], color=COLORI[t], fontsize=10, weight="bold", ha="center",
                         bbox=dict(fc="white", ec=COLORI[t], alpha=0.85, boxstyle="round"))
    assi[0].set_title("originale")
    assi[1].set_title("come lo vede il motore")
    assi[1].legend(loc="best")
    for a in assi:
        a.set_xlim(x0, x1)
        a.set_ylim(y1, y0)
        a.set_aspect("equal")
    fig.tight_layout()
    fig.savefig(uscita, dpi=95)


if __name__ == "__main__":
    main()
