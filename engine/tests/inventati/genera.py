#!/usr/bin/env python3
"""Disegni inventati per le prove di M5: forme disegnate qui, cucite da
NOVAstitch Designer (CLI 5.1). Nessuno viene da un ricamo vero.

  genera.py path/to/novastitch

Ogni <nome>.nsd e' la risposta giusta, <nome>.dst quello che legge il motore;
l'`id` di un oggetto dice che cos'e'.
"""
import json, math, pathlib, subprocess, sys

DIR = pathlib.Path(__file__).parent


def path(points, smooth=False, closed=False):
    nodes = []
    for k, p in enumerate(points):
        n = {"p": [round(v, 3) for v in p]}
        if smooth:
            a, b = points[max(k - 1, 0)], points[min(k + 1, len(points) - 1)]
            d = math.dist(a, b)
            t = ((b[0] - a[0]) / d, (b[1] - a[1]) / d)
            for key, q, s in (("i", a, -1), ("o", b, 1)):
                l = math.dist(p, q) / 3
                if l > 0:
                    n[key] = [round(p[i] + s * t[i] * l, 3) for i in (0, 1)]
        nodes.append(n)
    return {"closed": closed, "nodes": nodes}


def satin(name, a, b, smooth=False, thread="t1", **k):
    s = {"type": "satin", "spacing": 0.4, "pullComp": 0, "pullCompPct": 0, "pushComp": 0,
         "shortStitchInset": 0, "underlayAuto": False, "centerWalk": False,
         "contourUnderlay": False, "zigzagUnderlay": False, "cornerStyle": "normal", **k}
    return {"id": name, "thread": thread, "paths": [path(a, smooth), path(b, smooth)],
            "stitch": s, "ties": "none"}


def column(name, x, y, w, h, lying=False, **k):
    """Righe orizzontali, o verticali se la colonna e' coricata."""
    if lying:
        return satin(name, [(x, y), (x + w, y)], [(x, y + h), (x + w, y + h)], **k)
    return satin(name, [(x, y), (x, y + h)], [(x + w, y), (x + w, y + h)], **k)


def letters(spacing):
    out, k = [], {"spacing": spacing}
    x = 10
    for n, (w, g) in enumerate((w, g) for w in (1.2, 1.8, 2.5) for g in (1.0, 1.25, 2.2)):
        l = w * g
        out += [column(f"grazia-{n}-alta", x - (l - w) / 2, 10, l, 0.8, True, **k),
                column(f"asta-{n}", x, 10.6, w, 5.8, centerWalk=True, **k),
                column(f"grazia-{n}-bassa", x - (l - w) / 2, 16.2, l, 0.8, True, **k)]
        x += 8
    x = 10
    for n, (w, h) in enumerate((w, h) for w in (1.6, 2.4, 3.2) for h in (0.8, 1.1, 1.5)):
        out.append(column(f"asta-e-{n}", x, 30, 1.3, 7, centerWalk=True, **k))
        out += [column(f"barretta-{n}-{y}", x + 1.1, y, w, h, True, **k) for y in (30, 33, 35.9)]
        x += 8
    x = 16
    for n, (w, r) in enumerate((w, r) for w in (1.0, 1.5, 2.0) for r in (3.5, 2.5)):
        a = [math.radians(t) for t in range(-140, 141, 28)]
        ring = lambda q: [(x + q * math.cos(t), 53 + q * math.sin(t)) for t in a]
        out.append(satin(f"arco-{n}", ring(r), ring(r - w), True, centerWalk=True, **k))
        x += 11
    return out


def caps():
    out, x = [], 20
    for y, l in ((20, 3), (35, 5.1), (50, 8.3)):
        x = 20
        for w in (1.5, 5):
            for deg in (0, 20, 45):
                for under in (False, True):
                    c, s = math.cos(math.radians(deg)), math.sin(math.radians(deg))
                    a, b = (x, y), (x + c * w, y - s * w)
                    out.append(satin(f"dritta-{l}-{w}-{deg}-{int(under)}",
                                     [a, (a[0] + s * l, a[1] + c * l)],
                                     [b, (b[0] + s * l, b[1] + c * l)], centerWalk=under))
                    x += 16
    x = 20
    for w in (1.5, 3):
        for r in (3, 6):
            for a0, a1 in ((0, 90), (30, 210), (-40, 250)):
                t = [math.radians(a0 + (a1 - a0) * k / 8) for k in range(9)]
                ring = lambda q: [(x + q * math.cos(v), 75 + q * math.sin(v)) for v in t]
                out.append(satin(f"curva-{r}-{w}-{a1 - a0}", ring(r + w), ring(r), True, centerWalk=True))
                x += 22
    x = 20
    for s in (0.8, 1.6):
        for w in (1.5, 3):
            out.append(satin(f"obliqua-{s}-{w}", [(x, 95), (x, 101)], [(x + w, 95 + s), (x + w, 101 + s)]))
            x += 12
    return out


def stars():
    out, x = [], 10
    for n, (r, step) in enumerate(((1.6, 0.2), (1.8, 0.2), (2.5, 0.2), (2.5, 0.25), (4, 0.2), (4, 0.25))):
        p = [(x + (r if k % 2 == 0 else r * 0.4) * math.sin(math.pi * k / 5),
              10 - (r if k % 2 == 0 else r * 0.4) * math.cos(math.pi * k / 5)) for k in range(10)]
        out.append({"id": f"stella-{n}", "thread": "t1", "paths": [path(p, closed=True)], "ties": "none",
                    "stitch": {"type": "fill", "method": "tatami", "rowSpacing": step, "angle": 0,
                               "maxStitch": 4, "underlay": True, "pullComp": 0}})
        x += 12
    return out


def foam():
    """Lo stesso satin tre volte: dopo un cambio colore, poi senza sosta."""
    line = lambda name, x, t: {"id": name, "thread": t, "ties": "none", "paths": [path([(x, 5), (x + 20, 5)])],
                               "stitch": {"type": "running", "length": 2.5}}
    col = lambda name, x, t: column(name, x, 10, 6, 25, thread=t, spacing=0.4, centerWalk=True,
                                    foam={"caps": True, "contourPasses": 1, "densityFactor": 1.45})
    return [line("linea-1", 10, "t1"), col("schiuma-dopo-la-sosta", 10, "t2"),
            line("linea-2", 40, "t2"), col("fitto-senza-sosta", 40, "t2")]


def main():
    base = json.loads((DIR / "../verita/comandi.nsd").read_text())
    for key in ("groups", "nova"):
        base.pop(key, None)
    thread = base["threads"][0]
    base["threads"] = [{**thread, "id": "t1"}, {**thread, "id": "t2", "color": "#b01030"}]
    for name, objects in (("lettere", letters(0.4)), ("lettere-fitte", letters(0.3)), ("capi", caps()),
                          ("stelle", stars()), ("schiuma", foam())):
        base["objects"], base["name"] = objects, name
        (DIR / f"{name}.nsd").write_text(json.dumps(base, indent=1, ensure_ascii=False) + "\n")
        subprocess.run([sys.argv[1], "convert", DIR / f"{name}.nsd", DIR / f"{name}.dst"], check=True)


main()
