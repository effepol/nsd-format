#!/usr/bin/env python3
"""DST prima -> NSD -> DST dopo, disegnati dai file.

  terna.py <dst2nsd> <CLI> <cartella> <file> [<nome>=<x0,y0,x1,y1> ...]

<file> è il numero nella raccolta (605). Scrive in <cartella>:
  <file>.png, tre riquadri: i punti dell'originale, gli oggetti del `.nsd`
  colorati per tipo, i punti del `.nsd` ricucito dal CLI;
  <file>-<nome>.png, lo stesso su un ritaglio (mm nel piano del `.nsd`);
  <file>.json, le misure che il testo cita.
Le misure sono quelle di B.8, da `tools/misure/vista.py`: non si rifanno qui.
I colori dei fili sono quelli del `.nsd`: il DST non sempre li contiene.
"""
import json
import math
import subprocess
import sys
from collections import Counter
from pathlib import Path

import cairocffi as C
import pyembroidery as pe

RADICE = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(RADICE / "tools/misure"))
import vista  # noqa: E402

CHIAVE = "io.github.effepol.recognition"
COLORI = {"satin": (0.12, 0.37, 0.66), "fill": (0.18, 0.50, 0.20),
          "running": (0.10, 0.10, 0.10), "manual": (0.78, 0.54, 0.0),
          "applique": (0.48, 0.25, 0.63)}
LARGO, SPAZIO = 1000, 26  # px di un riquadro, tra un riquadro e l'altro


def curva(nodi, chiuso, n=24):
    fuori = [tuple(nodi[0]["p"])]
    coppie = list(zip(nodi, nodi[1:])) + ([(nodi[-1], nodi[0])] if chiuso else [])
    for a, b in coppie:
        p, s = a["p"], b["p"]
        if "o" not in a and "i" not in b:
            fuori.append(tuple(s))
            continue
        q, r = a.get("o", p), b.get("i", s)
        for k in range(1, n + 1):
            t = k / n
            f = ((1 - t) ** 3, 3 * t * (1 - t) ** 2, 3 * t * t * (1 - t), t ** 3)
            fuori.append(tuple(f[0] * p[i] + f[1] * q[i] + f[2] * r[i] + f[3] * s[i]
                               for i in (0, 1)))
    return fuori


def rgb(h):
    return tuple(int(h[i:i + 2], 16) / 255 for i in (1, 3, 5))


def fili_cuciti(d):
    """I colori nell'ordine del DST: un blocco a ogni cambio di filo."""
    colore = {f["id"]: rgb(f["color"]) for f in d["threads"]}
    ordine = []
    for o in d["objects"]:
        if not ordine or ordine[-1] != o["thread"]:
            ordine.append(o["thread"])
    return [colore[i] for i in ordine]


def linea(c, punti, chiudi=False):
    c.move_to(*punti[0])
    for p in punti[1:]:
        c.line_to(*p)
    if chiudi:
        c.close_path()


def punti(c, tratti, fili):
    """I punti come filo largo 0,4 mm; la luce cambia con la direzione."""
    for x0, y0, x1, y1, k in tratti:
        d = math.hypot(x1 - x0, y1 - y0)
        if d < 0.01:
            continue
        r, g, b = fili[int(k) % len(fili)]
        luce = 0.75 + 0.35 * abs(x1 - x0) / d
        for w, v in ((0.42, 0.62 * luce), (0.28, luce), (0.09, 1.35 * luce)):
            c.set_source_rgb(min(1, r * v), min(1, g * v), min(1, b * v))
            c.set_line_width(w)
            c.move_to(x0, y0)
            c.line_to(x1, y1)
            c.stroke()


def oggetti(c, d, tratto):
    """Gli oggetti del `.nsd`: sagoma, linee di direzione, righe, percorso.

    `tratto` è lo spessore di una linea in mm."""
    for o in d["objects"]:
        s, col = o["stitch"], COLORI[o["stitch"]["type"]]
        vie = [(curva(p["nodes"], p.get("closed")), p.get("closed"))
               for p in o["paths"] if len(p["nodes"]) > 1]
        if not vie:
            continue
        tipo = s["type"]
        if tipo == "satin" and len(vie) == 2:
            (a, ca), (b, _) = vie
            c.set_fill_rule(C.FILL_RULE_EVEN_ODD)
            if ca:
                linea(c, a, True)
                linea(c, b, True)
            else:
                linea(c, a + b[::-1], True)
            c.set_source_rgba(*col, 0.22)
            c.fill()
            c.set_source_rgb(*col)
            c.set_line_width(tratto)
            for v, ch in vie:
                linea(c, v, ch)
                c.stroke()
            c.set_line_width(tratto * 0.6)
            for p, q in zip(o["paths"][0]["nodes"], o["paths"][1]["nodes"]):
                linea(c, [p["p"], q["p"]])
                c.stroke()
        elif tipo == "satin":  # linea di mezzo con la sua larghezza
            v, ch = vie[0]
            c.save()
            c.set_line_join(C.LINE_JOIN_MITER)
            c.set_line_cap(C.LINE_CAP_BUTT)  # la colonna finisce dove finisce la linea
            c.push_group()
            linea(c, v, ch)
            c.set_source_rgb(*col)
            c.set_line_width(s["width"])
            c.stroke_preserve()
            c.set_source_rgb(*(1 - 0.22 * (1 - x) for x in col))
            c.set_line_width(max(0.1, s["width"] - 2 * tratto))
            c.stroke()
            c.pop_group_to_source()
            c.paint()
            c.set_source_rgb(*col)
            c.set_line_width(tratto * 0.6)
            linea(c, v, ch)
            c.stroke()
            c.restore()
        elif tipo == "fill":
            c.set_fill_rule(C.FILL_RULE_EVEN_ODD)
            for v, _ in vie:
                linea(c, v, True)
            c.save()
            c.clip_preserve()
            c.set_source_rgba(*col, 0.16)
            c.fill()
            tutti = [p for v, _ in vie for p in v]
            mx, my = (sum(q) / len(tutti) for q in zip(*tutti))
            raggio = max(math.dist((mx, my), p) for p in tutti)
            g = -math.radians(s.get("angle", 0))  # antiorario sullo schermo
            dx, dy = math.cos(g), math.sin(g)
            c.set_source_rgba(*col, 0.75)
            c.set_line_width(tratto * 0.5)
            passo = 1.2  # solo per far vedere la direzione
            righe = int(raggio / passo) + 1 if s.get("method", "tatami") == "tatami" else -1
            for i in range(-righe, righe + 1):
                px, py = mx - dy * i * passo, my + dx * i * passo
                linea(c, [(px - dx * raggio, py - dy * raggio), (px + dx * raggio, py + dy * raggio)])
                c.stroke()
            c.restore()
            c.set_source_rgb(*col)
            c.set_line_width(tratto)
            for v, _ in vie:
                linea(c, v, True)
                c.stroke()
        else:
            c.set_source_rgb(*col)
            c.set_line_width(tratto)
            for v, ch in vie:
                linea(c, v, ch)
                c.stroke()


def figura(uscita, riquadri, disegni, colonne=None):
    """I riquadri in fila, o a capo ogni `colonne`; `riquadri` è uno per tutti o
    uno per disegno, tutti con le stesse proporzioni."""
    n = colonne or len(disegni)
    file = -(-len(disegni) // n)
    if not isinstance(riquadri, list):
        riquadri = [riquadri] * len(disegni)
    x0, y0, x1, y1 = riquadri[0]
    alto = round((y1 - y0) * LARGO / (x1 - x0))
    tutto = file * alto + (file - 1) * SPAZIO
    sf = C.ImageSurface(C.FORMAT_RGB24, n * LARGO + (n - 1) * SPAZIO, tutto)
    c = C.Context(sf)
    c.set_source_rgb(1, 1, 1)
    c.paint()
    c.set_line_join(C.LINE_JOIN_ROUND)
    for i, disegna in enumerate(disegni):
        ox, oy = i % n * (LARGO + SPAZIO), i // n * (alto + SPAZIO)
        x0, y0, x1, _ = riquadri[i]
        scala = LARGO / (x1 - x0)
        c.save()
        c.rectangle(ox, oy, LARGO, alto)
        c.clip()
        c.translate(ox - x0 * scala, oy - y0 * scala)
        c.scale(scala, scala)
        c.set_line_cap(C.LINE_CAP_ROUND)
        disegna(c, 3.2 / scala)
        c.restore()
    c.set_source_rgb(0, 0, 0)
    c.set_line_width(2)
    for i in range(1, n):
        linea(c, [(i * (LARGO + SPAZIO) - SPAZIO / 2, y) for y in (0, tutto)])
        c.stroke()
    for i in range(1, file):
        linea(c, [(x, i * (alto + SPAZIO) - SPAZIO / 2) for x in (0, sf.get_width())])
        c.stroke()
    sf.write_to_png(str(uscita))


def main():
    motore, cli, cartella, numero, *ritagli = sys.argv[1:]
    cartella = Path(cartella)
    cartella.mkdir(parents=True, exist_ok=True)
    dst = next((RADICE / "engine/tests/dst").glob(f"{numero}-*/disegno.dst"))
    nsd, dopo = cartella / f"{numero}.nsd", cartella / f"{numero}-ricucito.dst"
    letto = cartella / f"{numero}-letto.json"
    subprocess.run([motore, dst, "-o", nsd, "--force"], check=True, capture_output=True)
    subprocess.run([cli, "convert", nsd, dopo], check=True, capture_output=True)

    def tagli(f):
        subprocess.run([motore, f, "-o", letto, "--stop-after", "read", "--force"],
                       check=True, capture_output=True)
        return len(json.loads(letto.read_text())["trims"])

    t = [tagli(dst), tagli(dopo)]
    d = json.loads(nsd.read_text())
    ext = d["nova"]["ext"][CHIAVE]
    ox, oy = ext["transform"]["offset"]
    (a, pa), (b, pb) = vista.leggi(dst), vista.leggi(dopo)
    misura = vista.misura(a, b)[0]
    for m in (a, b):  # dal piano del DST a quello del .nsd
        m[:, [0, 2]] += ox
        m[:, [1, 3]] += oy
    fili_a, fili_b = [rgb(f["color"]) for f in d["threads"]], fili_cuciti(d)

    x = [*a[:, 0], *a[:, 2]]
    y = [*a[:, 1], *a[:, 3]]
    aree = {"": (min(x) - 1.5, min(y) - 1.5, max(x) + 1.5, max(y) + 1.5)}
    for r in ritagli:
        nome, v = r.split("=")
        aree["-" + nome] = tuple(map(float, v.split(",")))
    for nome, riquadro in aree.items():
        figura(cartella / f"{numero}{nome}.png", riquadro,
               [lambda c, _: punti(c, a, fili_a), lambda c, w: oggetti(c, d, w),
                lambda c, _: punti(c, b, fili_b)])

    tipi = Counter(o["stitch"]["type"] for o in d["objects"])
    s = ext["summary"]
    esito = {
        "motore": ext["engine"]["version"], "punti_prima": pa, "punti_dopo": pb,
        "tagli_prima": t[0], "tagli_dopo": t[1], "oggetti": len(d["objects"]),
        "gruppi": len(d["nova"].get("splitGroups", [])),
        "nodi": sum(len(p["nodes"]) for o in d["objects"] for p in o["paths"]),
        "manual": round(100 * s["manualStitches"] / s["stitches"], 2),
        **{k: tipi.get(k, 0) for k in COLORI}, **misura,
    }
    (cartella / f"{numero}.json").write_text(json.dumps(esito, indent=1, ensure_ascii=False) + "\n")
    print(esito)


if __name__ == "__main__":
    main()
