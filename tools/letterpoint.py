# SPDX-License-Identifier: MIT
"""Where a letter point { object, t } of a font falls (SPEC §16).

``point(obj, t)`` gives [x, y] in the letter's plane. The line t is measured
along: the middle line of a two-rail satin, the line of a one-line satin, the
first path of anything else (with the closing segment if it is closed). Curves
are sampled densely, so the result is exact to well under 0.01 mm for letters
of ordinary size: tests compare with a small tolerance.
"""

from __future__ import annotations

import math

SAMPLES = 400  # per segment


def _segments(path):
    nodes = path["nodes"]
    pairs = list(zip(nodes, nodes[1:]))
    if path.get("closed") and len(nodes) > 1:
        pairs.append((nodes[-1], nodes[0]))
    return pairs


def _polyline(path):
    pts = [tuple(path["nodes"][0]["p"])]
    for a, b in _segments(path):
        p0, p3 = a["p"], b["p"]
        p1, p2 = a.get("o", p0), b.get("i", p3)
        for k in range(1, SAMPLES + 1):
            s = k / SAMPLES
            u = 1 - s
            pts.append(tuple(u**3 * p0[j] + 3 * u * u * s * p1[j] + 3 * u * s * s * p2[j] + s**3 * p3[j] for j in (0, 1)))
    return pts


def _at(pts, f):
    """The point at fraction f of the length of a polyline."""
    lengths = [math.dist(a, b) for a, b in zip(pts, pts[1:])]
    goal = f * sum(lengths)
    for (a, b), l in zip(zip(pts, pts[1:]), lengths):
        if goal <= l and l > 0:
            r = goal / l
            return (a[0] + (b[0] - a[0]) * r, a[1] + (b[1] - a[1]) * r)
        goal -= l
    return pts[-1]


def point(obj, t):
    paths = obj["paths"]
    kind = obj.get("stitch", {}).get("type")
    if kind == "satin" and len(paths) >= 2:
        first, second = _polyline(paths[0]), _polyline(paths[1])
        # turned round if its ends are nearer the first rail's that way
        same = math.dist(first[0], second[0]) + math.dist(first[-1], second[-1])
        turned = math.dist(first[0], second[-1]) + math.dist(first[-1], second[0])
        if turned < same:
            second = second[::-1]
        n = 2000
        middle = []
        for k in range(n + 1):
            a, b = _at(first, k / n), _at(second, k / n)
            middle.append(((a[0] + b[0]) / 2, (a[1] + b[1]) / 2))
        return list(_at(middle, t))
    return list(_at(_polyline(paths[0]), t))
