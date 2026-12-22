#!/usr/bin/env python3
"""Truth files M3.7: complete alphabets from two embroidery fonts shipped
with NOVAstitch Designer (Ink/Stitch fonts, `ui/public/embroidery-fonts`).

For each font and each case (capitals, small letters) it writes
`alfabeto-<nome>-<caso>.nsd`: one satin object per satin column of each
letter, with the rails and the rungs (`stitch.guides`) of the font, the
underlay the font declares (contour, zig-zag, centre walk), its spacing; a
trim after every letter; a group per letter. Running elements of a glyph
(connectors) become running objects. Letters in rows of seven, capital
height 25 mm.

Facts about the font format, no code from NOVAstitch Designer: a glyph is an
SVG group of paths; a satin column is a path with `inkstitch:satin_column`;
its two longest sub-paths are the rails, the others the rungs. The rails are
cut at the rungs (and at the nodes of either rail, carried to the other at
the same fraction between two rungs), so that each node pair of the NSD
satin is a rung; the rungs are also kept as `stitch.guides`.

    alfabeti.py <cartella embroidery-fonts>

Then genera.sh turns the .nsd into .dst like every other truth file.
"""
import gzip
import json
import re
import sys
from pathlib import Path

# (font folder, name in the file names, licence line written beside the file)
FONTS = [
    ("medium_font", "senza-grazie"),
    ("violin_serif", "con-grazie"),
]
CAP_HEIGHT_MM = 25.0
PER_ROW = 7
GAP_MM = 6.0
ROW_GAP_MM = 14.0
HOOP = 300.0


def tokens(d):
    return re.findall(r"[MmLlHhVvCcSsQqTtZz]|-?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?", d)


def subpaths(d):
    """Sub-paths of an SVG path as lists of nodes {p, i, o} (absolute)."""
    t = tokens(d)
    k = 0
    cmd = None
    cur = [0.0, 0.0]
    start = [0.0, 0.0]
    out = []
    path = None
    last_ctrl = None

    def num():
        nonlocal k
        v = float(t[k])
        k += 1
        return v

    def node(p):
        return {"p": [p[0], p[1]]}

    while k < len(t):
        if re.match(r"[A-Za-z]", t[k]):
            cmd = t[k]
            k += 1
            if cmd in "Zz":
                if path is not None:
                    path["closed"] = True
                cur = start[:]
                continue
        rel = cmd.islower()
        c = cmd.upper()
        base = cur if rel else [0.0, 0.0]
        if c == "M":
            p = [base[0] + num(), base[1] + num()]
            path = {"closed": False, "nodes": [node(p)]}
            out.append(path)
            cur = p
            start = p[:]
            cmd = "l" if rel else "L"
            last_ctrl = None
        elif c in "LHV":
            if c == "L":
                p = [base[0] + num(), base[1] + num()]
            elif c == "H":
                p = [(cur[0] if rel else 0.0) + num(), cur[1]]
            else:
                p = [cur[0], (cur[1] if rel else 0.0) + num()]
            path["nodes"].append(node(p))
            cur = p
            last_ctrl = None
        elif c == "C":
            c1 = [base[0] + num(), base[1] + num()]
            c2 = [base[0] + num(), base[1] + num()]
            p = [base[0] + num(), base[1] + num()]
            path["nodes"][-1]["o"] = c1
            n = node(p)
            n["i"] = c2
            path["nodes"].append(n)
            cur = p
            last_ctrl = c2
        elif c == "S":
            c1 = [2 * cur[0] - last_ctrl[0], 2 * cur[1] - last_ctrl[1]] if last_ctrl else cur[:]
            c2 = [base[0] + num(), base[1] + num()]
            p = [base[0] + num(), base[1] + num()]
            path["nodes"][-1]["o"] = c1
            n = node(p)
            n["i"] = c2
            path["nodes"].append(n)
            cur = p
            last_ctrl = c2
        elif c == "Q":
            q = [base[0] + num(), base[1] + num()]
            p = [base[0] + num(), base[1] + num()]
            c1 = [cur[0] + 2 / 3 * (q[0] - cur[0]), cur[1] + 2 / 3 * (q[1] - cur[1])]
            c2 = [p[0] + 2 / 3 * (q[0] - p[0]), p[1] + 2 / 3 * (q[1] - p[1])]
            path["nodes"][-1]["o"] = c1
            n = node(p)
            n["i"] = c2
            path["nodes"].append(n)
            cur = p
            last_ctrl = None
        else:
            raise ValueError(f"comando SVG non gestito: {cmd}")
    return out


INK = "http://inkstitch.org/namespace"


def elements(svg):
    """(attributes, d, translation) of every path of a glyph; group and path
    translations add up. Other transforms are refused."""
    import xml.etree.ElementTree as ET

    root = ET.fromstring(f'<svg xmlns:inkstitch="{INK}">{svg}</svg>')
    out = []

    def walk(el, dx, dy):
        t = el.get("transform")
        if t:
            m = re.fullmatch(r"\s*translate\(\s*([-\d.eE]+)[\s,]+([-\d.eE]+)\s*\)\s*", t)
            if not m:
                raise ValueError(f"transform non gestito: {t}")
            dx, dy = dx + float(m.group(1)), dy + float(m.group(2))
        if el.tag.endswith("path") and el.get("d"):
            out.append((el.attrib, el.get("d"), dx, dy))
        for c in el:
            walk(c, dx, dy)

    walk(root, 0.0, 0.0)
    return out


def attr(attrs, name):
    if name.startswith("inkstitch:"):
        return attrs.get("{%s}%s" % (INK, name.split(":", 1)[1]))
    return attrs.get(name)


def flag(attrs, name):
    return (attr(attrs, "inkstitch:" + name) or "").lower() == "true"


def transform(paths, f, dx, dy):
    for sp in paths:
        for n in sp["nodes"]:
            for k in ("p", "i", "o"):
                if k in n:
                    n[k] = [round(n[k][0] * f + dx, 4), round(n[k][1] * f + dy, 4)]
    return paths



# ---------------------------------------------------------------- rails

def segs(nodes):
    """Cubic segments (p0, c1, c2, p3) of a sub-path."""
    out = []
    for a, b in zip(nodes, nodes[1:]):
        out.append((a["p"], a.get("o", a["p"]), b.get("i", b["p"]), b["p"]))
    return out


def bez(s, t):
    p0, c1, c2, p3 = s
    u = 1 - t
    return [u**3 * p0[k] + 3 * u * u * t * c1[k] + 3 * u * t * t * c2[k] + t**3 * p3[k] for k in range(2)]


def lerp(a, b, t):
    return [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]


def split(s, t):
    p0, c1, c2, p3 = s
    a, b, c = lerp(p0, c1, t), lerp(c1, c2, t), lerp(c2, p3, t)
    d, e = lerp(a, b, t), lerp(b, c, t)
    f = lerp(d, e, t)
    return (p0, a, d, f), (f, e, c, p3)


def piece(s, t0, t1):
    """The part of segment s between t0 and t1."""
    left, _ = split(s, t1)
    if t1 <= 1e-12:
        return (s[0], s[0], s[0], s[0])
    _, right = split(left, t0 / t1)
    return right


N = 48


class Rail:
    def __init__(self, nodes):
        self.segs = segs(nodes)
        self.samples = []  # (s, seg, t, point)
        acc = 0.0
        prev = None
        for i, sg in enumerate(self.segs):
            for k in range(N + 1):
                if i > 0 and k == 0:
                    continue
                t = k / N
                p = bez(sg, t)
                if prev is not None:
                    acc += ((p[0] - prev[0]) ** 2 + (p[1] - prev[1]) ** 2) ** 0.5
                self.samples.append((acc, i, t, p))
                prev = p
        self.length = acc
        self.node_s = [0.0] + [next(x[0] for x in self.samples if x[1] == i and x[2] == 1.0) for i in range(len(self.segs))]

    def at(self, s):
        """(segment, t) at arc length s."""
        sm = self.samples
        for a, b in zip(sm, sm[1:]):
            if b[0] >= s - 1e-12:
                span = b[0] - a[0]
                f = 0.0 if span <= 0 else (s - a[0]) / span
                if a[1] != b[1]:
                    return b[1], f * b[2]
                return a[1], a[2] + (b[2] - a[2]) * f
        return len(self.segs) - 1, 1.0

    def cross(self, p, q):
        """Arc length where segment p–q crosses the rail (nearest crossing to
        its middle), or None."""
        best = None
        sm = self.samples
        for a, b in zip(sm, sm[1:]):
            x = seg_cross(p, q, a[3], b[3])
            if x is not None:
                u, v = x
                s = a[0] + (b[0] - a[0]) * v
                if best is None or abs(u - 0.5) < best[0]:
                    best = (abs(u - 0.5), s)
        return None if best is None else best[1]

    def nodes_at(self, ss):
        """Nodes at the arc lengths ss (sorted, from 0 to length): the rail
        cut there, each piece a part of one original segment."""
        cuts = [self.at(s) for s in ss]
        nodes = [{"p": bez(self.segs[cuts[0][0]], cuts[0][1])}]
        for (i0, t0), (i1, t1) in zip(cuts, cuts[1:]):
            if i1 != i0:  # the piece ends on the node between the segments
                t1, i1 = (1.0, i0) if t1 <= 1e-9 else (t1, i1)
            sg = piece(self.segs[i0], t0, t1) if i1 == i0 else piece(self.segs[i1], 0.0, t1)
            straight = sg[1] == sg[0] and sg[2] == sg[3]
            if not straight:
                nodes[-1]["o"] = sg[1]
            n = {"p": sg[3]}
            if not straight:
                n["i"] = sg[2]
            nodes.append(n)
        return nodes


def seg_cross(p, q, a, b):
    r = [q[0] - p[0], q[1] - p[1]]
    s = [b[0] - a[0], b[1] - a[1]]
    den = r[0] * s[1] - r[1] * s[0]
    if abs(den) < 1e-12:
        return None
    w = [a[0] - p[0], a[1] - p[1]]
    u = (w[0] * s[1] - w[1] * s[0]) / den
    v = (w[0] * r[1] - w[1] * r[0]) / den
    if -0.05 <= u <= 1.05 and 0 <= v <= 1:
        return u, v
    return None


def paired_rails(ra, rb, rungs):
    """Two rails with the same number of nodes, each pair a rung: the rungs
    of the font, the two ends, and every node of either rail with its point
    on the other at the same fraction between the rungs around it."""
    A, B = Rail(ra), Rail(rb)
    pairs = [(0.0, 0.0), (A.length, B.length)]
    for g in rungs:
        sa, sb = A.cross(*g), B.cross(*g)
        if sa is not None and sb is not None:
            pairs.append((sa, sb))
    pairs.sort()
    # Rungs must go forward on both rails.
    keep = [pairs[0]]
    for x in pairs[1:-1]:
        if x[1] > keep[-1][1] + 1e-6 and x[0] > keep[-1][0] + 1e-6 and x[1] < B.length - 1e-6:
            keep.append(x)
    keep.append(pairs[-1])

    def other(s, own, oth):
        for (a0, b0), (a1, b1) in zip(own, own[1:]):
            if a0 <= s <= a1:
                f = 0.0 if a1 - a0 <= 0 else (s - a0) / (a1 - a0)
                return b0 + f * (b1 - b0)
        return own[-1][1]

    allp = list(keep)
    for s in A.node_s[1:-1]:
        allp.append((s, other(s, keep, None)))
    flip = [(b, a) for a, b in keep]
    for s in B.node_s[1:-1]:
        allp.append((other(s, flip, None), s))
    allp.sort()
    out = []
    for x in allp:
        if not out or (x[0] - out[-1][0] > 1e-3 and x[1] - out[-1][1] > 1e-3):
            out.append(x)
    return A.nodes_at([x[0] for x in out]), B.nodes_at([x[1] for x in out])


def same(p, q):
    return abs(p[0] - q[0]) < 1e-3 and abs(p[1] - q[1]) < 1e-3


def oriented(ra, rb):
    """Rail B turned round when it runs against rail A."""
    d = lambda p, q: ((p[0] - q[0]) ** 2 + (p[1] - q[1]) ** 2) ** 0.5
    a0, a1, b0, b1 = ra[0]["p"], ra[-1]["p"], rb[0]["p"], rb[-1]["p"]
    if d(a0, b1) + d(a1, b0) < d(a0, b0) + d(a1, b1):
        rev = []
        for n in reversed(rb):
            m = {"p": n["p"]}
            if "o" in n:
                m["i"] = n["o"]
            if "i" in n:
                m["o"] = n["i"]
            rev.append(m)
        return rev
    return rb


def glyph_objects(svg, letter, f, dx, dy, ids):
    objs = []
    for tag, d, tx, ty in elements(svg):
        sps = transform(transform(subpaths(d), 1.0, tx, ty), f, dx, dy)
        if flag(tag, "satin_column"):
            if len(sps) < 2:
                continue
            # Rails: the two longest sub-paths (in the order of the path);
            # the others are rungs.
            longest = sorted(range(len(sps)), key=lambda i: -Rail(sps[i]["nodes"]).length if len(sps[i]["nodes"]) > 1 else 0)[:2]
            i_a, i_b = sorted(longest)
            guides = [
                [sp["nodes"][0]["p"], sp["nodes"][-1]["p"]]
                for k, sp in enumerate(sps)
                if k not in (i_a, i_b) and len(sp["nodes"]) >= 2
            ]
            ra = sps[i_a]["nodes"]
            rb = oriented(ra, sps[i_b]["nodes"])
            na, nb = paired_rails(ra, rb, guides)
            # A ring (the O): both rails of the font end where they start;
            # the NSD satin has two closed rails.
            ring = len(na) > 2 and same(na[0]["p"], na[-1]["p"]) and same(nb[0]["p"], nb[-1]["p"])
            if ring:
                for n in (na, nb):
                    last = n.pop()
                    if "i" in last:
                        n[0]["i"] = last["i"]
            rails = [{"closed": bool(ring), "nodes": na}, {"closed": bool(ring), "nodes": nb}]
            stitch = {
                "type": "satin",
                "spacing": float(attr(tag, "inkstitch:zigzag_spacing_mm") or 0.4),
                "pullComp": 0,
                "pullCompPct": 0,
                "contourUnderlay": flag(tag, "contour_underlay"),
                "zigzagUnderlay": flag(tag, "zigzag_underlay"),
                "centerWalk": flag(tag, "center_walk_underlay"),
                "underlayAuto": False,
                "shortStitchInset": 0,
            }
            if guides:
                stitch["guides"] = guides
            objs.append({"paths": rails, "stitch": stitch})
        else:
            # A running element (connector, detail).
            length = float(attr(tag, "inkstitch:running_stitch_length_mm") or 2.5)
            for sp in sps:
                if len(sp["nodes"]) >= 2:
                    objs.append({"paths": [sp], "stitch": {"type": "running", "length": length, "repeats": 1}})
    for k, o in enumerate(objs):
        o["id"] = f"o{ids + k + 1}"
        o["name"] = f"{letter} {k + 1}"
        o["thread"] = "t1"
        o["group"] = f"g-{letter}"
        o["ties"] = "both"
    if objs:
        objs[-1]["trimAfter"] = True
    for o in objs[:-1]:
        o["link"] = "join"
    return objs


def bbox(objs):
    xs, ys = [], []
    for o in objs:
        for sp in o["paths"]:
            for n in sp["nodes"]:
                xs.append(n["p"][0])
                ys.append(n["p"][1])
    return min(xs), min(ys), max(xs), max(ys)


def build(folder, letters, name):
    meta = json.load(gzip.open(folder / "font.json.gz"))
    glyphs = {}
    for ch in meta["chunks"]:
        glyphs.update(json.load(gzip.open(folder / ch["file"])))
    baseline = meta["chunks"][0]["baseline"]
    # Capital height in font units: from the top of «H» to the baseline.
    probe = glyph_objects(glyphs["H"], "H", 1.0, 0.0, 0.0, 0)
    top = bbox(probe)[1]
    f = CAP_HEIGHT_MM / (baseline - top)
    objects = []
    rows = [letters[i:i + PER_ROW] for i in range(0, len(letters), PER_ROW)]
    y = 20.0 + CAP_HEIGHT_MM
    for row in rows:
        x = 20.0
        for ch in row:
            objs = glyph_objects(glyphs[ch], ch, f, 0.0, 0.0, len(objects))
            x0, _, x1, _ = bbox(objs)
            for o in objs:
                transform(o["paths"], 1.0, x - x0, y - baseline * f)
                if "guides" in o["stitch"]:
                    o["stitch"]["guides"] = [
                        [[p[0] + x - x0, p[1] + y - baseline * f] for p in g] for g in o["stitch"]["guides"]
                    ]
            objects.extend(objs)
            x += (x1 - x0) + GAP_MM
        y += CAP_HEIGHT_MM + ROW_GAP_MM
    for o in objects:
        for g in o["stitch"].get("guides", []):
            for p in g:
                p[0], p[1] = round(p[0], 4), round(p[1], 4)
    return {
        "version": 1,
        "name": name,
        "threads": [{"id": "t1", "name": "Colore 1", "color": "#1f3a93", "weight": 40}],
        "fabric": "cotton",
        "hoop": {"name": "Telaio 30 × 30 cm", "width": HOOP, "height": HOOP, "shape": "rect"},
        "machine": {"ties": True, "lockStart": "halfStitch", "lockEnd": "halfStitch"},
        "options": {"origin": [20.0, 20.0], "threadWeight": 40},
        "groupNames": {f"g-{c}": c for c in letters},
        "objects": objects,
        "nova": {"schemaVersion": 1},
    }


def main(root):
    root = Path(root)
    here = Path(__file__).parent
    for folder, label in FONTS:
        lic = (root / folder / "LICENSE").read_text(encoding="utf-8")
        for case, letters in (("maiuscole", "ABCDEFGHIJKLMNOPQRSTUVWXYZ"), ("minuscole", "abcdefghijklmnopqrstuvwxyz")):
            name = f"alfabeto-{label}-{case}"
            doc = build(root / folder, letters, name)
            (here / f"{name}.nsd").write_text(json.dumps(doc, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        (here / f"alfabeto-{label}.LICENSE").write_text(
            f"Carattere da ricamo «{folder}» di NOVAstitch Designer (ui/public/embroidery-fonts/{folder}),\n"
            "usato per i file alfabeto-" + label + "-*.nsd e .dst di questa cartella.\n"
            "Licenza del carattere, copiata dal suo file LICENSE:\n\n" + lic,
            encoding="utf-8",
        )


if __name__ == "__main__":
    main(sys.argv[1])
