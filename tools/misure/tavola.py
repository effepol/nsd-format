#!/usr/bin/env python3
"""Tavola: i punti dell'originale accanto agli oggetti del motore.

  tavola.py <uscita.png> <x0,y0,x1,y1|tutto> <primo-ultimo> <titolo=cartella>...

Ogni cartella è un `--dump` di dst2nsd più il suo `o.nsd`. A sinistra i punti
dell'originale nel riquadro (mm del DST, y in giù), in rosso i record dati; poi
un pannello per cartella con i soli oggetti di quei record, un colore per
oggetto, con binari e linee.
"""
import json
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt  # noqa: E402

COLORI = ["#1f5fa8", "#c4570f", "#3a7d34", "#7b3fa0", "#a3195b", "#00798c", "#8a6d00", "#555555"]


def curva(nodi, chiuso):
    """I punti di un percorso, 60 per tratto di Bézier."""
    fuori = []
    coppie = list(zip(nodi, nodi[1:])) + ([(nodi[-1], nodi[0])] if chiuso else [])
    for a, b in coppie:
        p, s = a["p"], b["p"]
        q = [a.get("o", p)[i] for i in (0, 1)]
        r = [b.get("i", s)[i] for i in (0, 1)]
        for k in range(61):
            t = k / 60
            c = [(1 - t) ** 3, 3 * t * (1 - t) ** 2, 3 * t * t * (1 - t), t**3]
            fuori.append([c[0] * p[i] + c[1] * q[i] + c[2] * r[i] + c[3] * s[i] for i in (0, 1)])
    return fuori


def main():
    uscita, riquadro, evidenza, *cartelle = sys.argv[1:]
    primo, ultimo = map(int, evidenza.split("-"))
    cartelle = [c.split("=", 1) for c in cartelle]
    rec = json.load(open(f"{cartelle[0][1]}/stitches.json"))["records"]
    if riquadro == "tutto":
        x = [r[0] for r in rec if r[2] == "stitch"]
        y = [r[1] for r in rec if r[2] == "stitch"]
        x0, y0, x1, y1 = min(x) - 1, min(y) - 1, max(x) + 1, max(y) + 1
    else:
        x0, y0, x1, y1 = map(float, riquadro.split(","))
    n = 1 + len(cartelle)
    alto = 6.2 * (y1 - y0) / (x1 - x0)
    fig, assi = plt.subplots(1, n, figsize=(6.2 * n, min(max(alto, 3), 11) + 0.6))
    for i in range(1, len(rec)):
        a, b = rec[i - 1], rec[i]
        if b[2] != "stitch" or a[2] == "color":
            continue
        dentro = primo <= i <= ultimo
        assi[0].plot([a[0], b[0]], [a[1], b[1]], lw=1.4 if dentro else 0.5,
                     color="#d0021b" if dentro else "#9aa3ad", zorder=3 if dentro else 1,
                     marker="o" if dentro else None, ms=3)
    assi[0].set_title(f"originale, in rosso {primo}–{ultimo}")
    for asse, (titolo, cartella) in zip(assi[1:], cartelle):
        ogg = json.load(open(f"{cartella}/objects.json"))["objects"]
        k = 0
        for o in ogg:
            if not any(a <= ultimo and b >= primo for a, b in o["recognition"]["records"]):
                continue
            tratti = [curva(p["nodes"], p.get("closed")) for p in o["paths"] if len(p["nodes"]) > 1]
            if not any(x0 <= q[0] <= x1 and y0 <= q[1] <= y1 for t in tratti for q in t):
                continue
            c = COLORI[k % len(COLORI)]
            k += 1
            for t in tratti:
                asse.plot(*zip(*t), color=c, lw=1.8)
            if o["stitch"]["type"] == "satin" and len(o["paths"]) == 2:
                for a, b in zip(o["paths"][0]["nodes"], o["paths"][1]["nodes"]):
                    asse.plot([a["p"][0], b["p"][0]], [a["p"][1], b["p"][1]], color=c, lw=0.8, ls="--")
            q = [q for t in tratti for q in t if x0 <= q[0] <= x1 and y0 <= q[1] <= y1]
            m = [sum(v) / len(q) for v in zip(*q)]
            nome = f"{o['id']} {o['stitch']['type']}\nfermature: {o['ties']}"
            fine = (o.get("lock") or {}).get("end")
            asse.text(*m, nome + (f" ({fine})" if fine else ""), color=c, ha="center", va="center",
                      fontsize=9, bbox=dict(fc="white", ec=c, alpha=0.85, boxstyle="round"))
        asse.set_title(titolo)
    for asse in assi:
        asse.set_xlim(x0, x1)
        asse.set_ylim(y1, y0)
        asse.set_aspect("equal")
        asse.tick_params(labelsize=7)
    fig.tight_layout()
    fig.savefig(uscita, dpi=130)


if __name__ == "__main__":
    main()
