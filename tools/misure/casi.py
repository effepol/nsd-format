#!/usr/bin/env python3
"""Una tavola per caso: originale, ricucito prima, ricucito ora.

  casi.py <CLI> <dst2nsd prima> <dst2nsd ora> <casi.json> <cartella di uscita>

casi.json: lista di {"nome", "file", "records": [da, a], "titolo", "nota",
"zona": [x0, y0, x1, y1]?}. `file` e' l'inizio di un nome di engine/tests/dst o
un disegno di engine/tests/inventati. Senza zona la tavola prende i record. PNG da 1600 px,
una per caso, da guardare anche dal telefono. Coordinate del documento NSD.
"""
import glob
import json
import math
import os
import subprocess
import sys
import tempfile

import cairocffi as C

CLI, PRIMA, ORA, CASI, USCITA = sys.argv[1:6]
PROVE = os.path.dirname(os.path.abspath(__file__)) + '/../../engine/tests'
LARGA, BORDO, TESTA = 1600, 12, 150


def esegui(*a):
    subprocess.run([str(x) for x in a], check=True, capture_output=True)


def cuciti(motore, dst, t):
    esegui(motore, dst, '-o', t + '/r.json', '--stop-after', 'read', '--force')
    return json.load(open(t + '/r.json'))['records']


def ricuci(motore, dst, t):
    esegui(motore, dst, '-o', t + '/n.nsd', '--force')
    ox, oy = json.load(open(t + '/n.nsd'))['options']['origin']
    esegui(CLI, 'convert', t + '/n.nsd', t + '/n.dst')
    return [(x + ox, y + oy, k) for x, y, k, *_ in cuciti(motore, t + '/n.dst', t)], (ox, oy)


def filo(cx, rec, box, x, y, scala):
    cx.save()
    cx.rectangle(x, y, (box[2] - box[0]) * scala, (box[3] - box[1]) * scala)
    cx.clip()
    cx.set_source_rgb(1, 1, 1)
    cx.paint()
    cx.translate(x - box[0] * scala, y - box[1] * scala)
    cx.scale(scala, scala)
    cx.set_line_cap(C.LINE_CAP_ROUND)
    cx.set_line_width(max(.12, 1.6 / scala))
    cx.set_source_rgba(.10, .28, .60, .62)
    # Un punto oltre 12,1 mm e' scritto a salti dritti e un punto: e' filo
    # steso. Un taglio invece fa un guizzo: la strada e' piu' lunga.
    ago = ultimo = None
    strada = 0
    for r in rec:
        if r[2] not in ('stitch', 'jump'):
            ago = ultimo = None
            continue
        strada += math.dist(ultimo[:2], r[:2]) if ultimo else 0
        ultimo = r
        if r[2] == 'stitch':
            if ago and strada - math.dist(ago[:2], r[:2]) < .3:
                cx.move_to(ago[0], ago[1])
                cx.line_to(r[0], r[1])
                cx.stroke()
            ago, strada = r, 0
    cx.restore()


def testo(cx, x, y, s, grande, grassetto=False):
    cx.select_font_face('DejaVu Sans', C.FONT_SLANT_NORMAL,
                        C.FONT_WEIGHT_BOLD if grassetto else C.FONT_WEIGHT_NORMAL)
    cx.set_font_size(grande)
    cx.move_to(x, y)
    cx.show_text(s)


os.makedirs(USCITA, exist_ok=True)
fatti = {}
for caso in json.load(open(CASI)):
    f = caso['file']
    with tempfile.TemporaryDirectory() as t:
        if f not in fatti:
            dst = (glob.glob(f'{PROVE}/dst/{f}*/*.dst') or [f'{PROVE}/inventati/{f}.dst'])[0]
            a, (ox, oy) = ricuci(PRIMA, dst, t)
            b, _ = ricuci(ORA, dst, t)
            o = [(x + ox, y + oy, k) for x, y, k, *_ in cuciti(ORA, dst, t)]
            fatti[f] = o, a, b
    tre = fatti[f]
    if 'zona' in caso:
        box = caso['zona']
    else:
        p = tre[0][caso['records'][0]:caso['records'][1] + 1]
        x, y = [q[0] for q in p], [q[1] for q in p]
        box = [min(x) - 1, min(y) - 1, max(x) + 1, max(y) + 1]
    w, h = box[2] - box[0], box[3] - box[1]
    if h < .5 * w:
        box = [box[0], box[1] - (.5 * w - h) / 2, box[2], box[3] + (.5 * w - h) / 2]
    if w < .45 * h:
        box = [box[0] - (.45 * h - w) / 2, box[1], box[2] + (.45 * h - w) / 2, box[3]]
    w, h = box[2] - box[0], box[3] - box[1]
    lato = (LARGA - 4 * BORDO) / 3
    alta = int(TESTA + lato * h / w + BORDO)
    s = C.ImageSurface(C.FORMAT_RGB24, LARGA, alta)
    cx = C.Context(s)
    cx.set_source_rgb(.93, .93, .93)
    cx.paint()
    cx.set_source_rgb(.1, .1, .1)
    testo(cx, BORDO, 42, caso['titolo'], 32, True)
    testo(cx, BORDO, 82, caso['nota'], 27)
    for k, (nome, rec) in enumerate(zip(('ORIGINALE', 'RICUCITO PRIMA', 'RICUCITO ORA'), tre)):
        x = BORDO + k * (lato + BORDO)
        cx.set_source_rgb(.1, .1, .1)
        testo(cx, x, 134, nome, 28, True)
        filo(cx, rec, box, x, TESTA, lato / w)
    s.write_to_png(f"{USCITA}/{caso['nome']}.png")
    print(caso['nome'], alta)
