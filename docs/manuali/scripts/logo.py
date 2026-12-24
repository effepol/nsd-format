#!/usr/bin/env python3
"""Il logo di Time Machine: un orologio che gira all'indietro, con un ago per
lancetta. Il generatore lo stampa a puntini.

  logo.py <uscita.png>
"""
import math
import sys

import cairocffi as C

L = 1024


def disegna(uscita):
    sf = C.ImageSurface(C.FORMAT_RGB24, L, L)
    c = C.Context(sf)
    c.set_source_rgb(1, 1, 1)
    c.paint()
    c.set_source_rgb(0, 0, 0)
    m, r = L / 2 + 14, 390
    # il quadrante, aperto in alto a sinistra, con la punta di freccia
    # rivolta in senso antiorario: indietro nel tempo
    da, a = math.radians(-112), math.radians(205)
    c.set_line_width(66)
    c.arc(m, m, r, da, a)
    c.stroke()
    x, y = m + r * math.cos(da), m + r * math.sin(da)
    t = da - math.pi / 2  # il verso antiorario sullo schermo
    p = 118
    c.move_to(x + p * 1.15 * math.cos(t), y + p * 1.15 * math.sin(t))
    for s in (1, -1):
        c.line_to(x + s * p * 0.95 * math.cos(da), y + s * p * 0.95 * math.sin(da))
    c.close_path()
    c.fill()
    # le ore sono punti cuciti
    c.set_line_width(40)
    for ora in range(12):
        g = math.radians(30 * ora)
        if ora in (7, 8, 9):  # la freccia e l'apertura
            continue
        c.move_to(m + 262 * math.cos(g), m + 262 * math.sin(g))
        c.line_to(m + (325 if ora % 3 else 335) * math.cos(g),
                  m + (325 if ora % 3 else 335) * math.sin(g))
        c.stroke()
    # l'ago: punta in basso a sinistra, cruna in alto a destra
    c.save()
    c.translate(m, m)
    c.rotate(math.radians(45))
    c.move_to(0, 250)
    c.curve_to(-34, 120, -40, 0, -46, -180)
    c.curve_to(-46, -262, 46, -262, 46, -180)
    c.curve_to(40, 0, 34, 120, 0, 250)
    c.close_path()
    c.fill()
    c.set_source_rgb(1, 1, 1)
    c.set_line_width(34)
    c.set_line_cap(C.LINE_CAP_ROUND)
    c.move_to(0, -196)
    c.line_to(0, -120)
    c.stroke()
    c.restore()
    sf.write_to_png(uscita)


if __name__ == "__main__":
    disegna(sys.argv[1])
