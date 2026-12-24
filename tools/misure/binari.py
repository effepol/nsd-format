#!/usr/bin/env python3
"""Binari dei satin contro i buchi dell'originale.

  binari.py <cartella --dump>...

Per ogni satin: quanto un binario esce dal filo cucito (distanza dal buco o dal
punto più vicino, massimo e nono decimo, mm), quanto i buchi in cui il filo
torna indietro distano dai binari, e quante linee di direzione ci sono.
"""
import json
import sys

import numpy as np

sys.path.insert(0, __file__.rsplit("/", 1)[0])
from tavola import curva  # noqa: E402


def segmenti(oggetto, punti):
    """I punti cuciti dell'oggetto, senza sottopunti e fermature."""
    via = set()
    for a in oggetto["recognition"].get("absorbed") or []:
        via.update(range(a["records"][0], a["records"][1] + 1))
    fuori = []
    for a, b in oggetto["recognition"]["records"]:
        for i in range(max(a, 1), b + 1):
            if i not in via and punti[i][2] == "stitch":
                fuori.append(punti[i - 1][:2] + punti[i][:2])
    return np.array(fuori, float).reshape(-1, 4)


def lontani(q, s):
    """Distanza di ogni punto q dal segmento più vicino."""
    a, d = s[:, :2], s[:, 2:] - s[:, :2]
    n = np.maximum((d * d).sum(1), 1e-9)
    w = q[:, None] - a[None]
    t = np.clip((w * d[None]).sum(2) / n, 0, 1)
    return np.sqrt(((w - t[..., None] * d[None]) ** 2).sum(2)).min(1)


def ritorni(s):
    """I buchi in cui il filo torna indietro: i bordi veri della colonna."""
    d = s[:, 2:] - s[:, :2]
    unito = (np.abs(s[1:, :2] - s[:-1, 2:]).sum(1) < 1e-6) & ((d[1:] * d[:-1]).sum(1) < 0)
    return s[:-1][unito][:, 2:]


def leggi(cartella):
    oggetti = json.load(open(cartella + "/objects.json"))["objects"]
    return oggetti, json.load(open(cartella + "/stitches.json"))["records"]


def main():
    cartelle = sys.argv[1:]
    for c in cartelle:
        oggetti, punti = leggi(c)
        for o in oggetti:
            if o["stitch"]["type"] != "satin":
                continue
            s = segmenti(o, punti)
            if not len(s):
                continue
            b = np.array([p for v in o["paths"] for p in curva(v["nodes"], v.get("closed"))])
            d = lontani(b, s)
            i = int(d.argmax())
            q = ritorni(s)
            lati = [np.array(curva(v["nodes"], v.get("closed"))) for v in o["paths"]]
            w = np.concatenate([np.hstack([x[:-1], x[1:]]) for x in lati])
            e = lontani(q, w) if len(q) else np.zeros(1)
            print(
                c.rstrip("/").rsplit("/", 1)[-1][:3], o["id"],
                f"fuori max {d[i]:.2f} p90 {np.quantile(d, .9):.2f} in ({b[i][0]:.1f}, {b[i][1]:.1f})",
                f"buchi max {e.max():.2f} p90 {np.quantile(e, .9):.2f}",
                f"linee {len(o['paths'][0]['nodes'])}",
            )


if __name__ == "__main__":
    main()
