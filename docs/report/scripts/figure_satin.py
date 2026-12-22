#!/usr/bin/env python3
"""Before/after figure of the satin shape rule (contract §2.4, M3, 05/12).

For each file: the original penetrations of the DST; the satin rails and
rungs (direction lines) written by the engine just before the rule
(engine "M3pre" of refs.json); the same with the rule (engine "M3").
Writes figures/satin_<file>.pdf and figures/satin_rungs.tex (counts).

This is a minimal drawing for the report, made from the engine's own output.
It is replaced by the Operai's plates (tavole) from M4 on.

Usage (after build_engines.sh):
    python3 -I docs/report/scripts/figure_satin.py

SPDX-License-Identifier: MIT
"""

import io
import json
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

import matplotlib

matplotlib.use("pdf")
import matplotlib.pyplot as plt  # noqa: E402
from matplotlib.path import Path as MPath  # noqa: E402
from matplotlib.patches import PathPatch  # noqa: E402

HERE = Path(__file__).resolve().parent
REPORT = HERE.parent
WORK = HERE / ".work"
FIG = REPORT / "figures"
FILES = ["507-lettera-l-satin", "509-abc-satin-contorno-zigzag"]
PANELS = [("M3pre", "before the rule"), ("M3", "with the rule")]

# Deterministic PDF output: no creation date, fixed fonts.
plt.rcParams.update({"pdf.fonttype": 42, "font.size": 7, "svg.hashsalt": "nsd"})


def repo_root() -> Path:
    return Path(subprocess.run(["git", "-C", str(HERE), "rev-parse", "--show-toplevel"],
                               check=True, capture_output=True, text=True).stdout.strip())


def extract(ref: str, subdir: str, dest: Path) -> Path:
    data = subprocess.run(["git", "-C", str(repo_root()), "archive", "--format=tar", ref, subdir],
                          check=True, capture_output=True).stdout
    with tarfile.open(fileobj=io.BytesIO(data)) as tar:
        tar.extractall(dest, filter="data")
    return dest / subdir


def recognise(milestone: str, dst: Path, tmp: Path):
    out = tmp / f"{milestone}-{dst.stem}.nsd"
    dump = tmp / f"{milestone}-{dst.stem}"
    subprocess.run([str(WORK / "bin" / milestone / "dst2nsd"), str(dst), "-o", str(out),
                    "--dump", str(dump), "--force"], check=True, capture_output=True)
    return json.loads(out.read_text()), json.loads((dump / "stitches.json").read_text())


def rail_path(nodes: list) -> MPath:
    """Cubic Bézier path through the nodes (SPEC §6.1: p, i, o absolute)."""
    verts, codes = [tuple(nodes[0]["p"])], [MPath.MOVETO]
    for a, b in zip(nodes, nodes[1:]):
        c1 = a.get("o", a["p"])
        c2 = b.get("i", b["p"])
        verts += [tuple(c1), tuple(c2), tuple(b["p"])]
        codes += [MPath.CURVE4] * 3
    return MPath(verts, codes)


def draw_stitches(ax, st: dict, origin: list):
    ox, oy = origin
    prev = None
    for x, y, cmd in st["records"]:
        if cmd == "stitch" and prev is not None:
            ax.plot([prev[0] + ox, x + ox], [prev[1] + oy, y + oy], lw=0.25, color="#555555")
        prev = (x, y) if cmd in ("stitch", "jump") else prev


def draw_satin(ax, nsd: dict) -> int:
    rungs = 0
    for o in nsd["objects"]:
        if o["stitch"]["type"] != "satin" or len(o["paths"]) != 2:
            continue
        a, b = o["paths"][0]["nodes"], o["paths"][1]["nodes"]
        for rail in (a, b):
            ax.add_patch(PathPatch(rail_path(rail), fill=False, lw=0.8, color="#1f4e9c"))
        for na, nb in zip(a, b):
            ax.plot([na["p"][0], nb["p"][0]], [na["p"][1], nb["p"][1]], lw=0.6, color="#c0392b")
        rungs += min(len(a), len(b))
    return rungs


def main() -> int:
    refs = json.loads((HERE / "refs.json").read_text())
    counts = {}
    with tempfile.TemporaryDirectory() as t:
        tmp = Path(t)
        coll = extract(refs["collection_ref"], refs["collection_dir"], tmp / "c")
        for name in FILES:
            dst = tmp / f"{name}.dst"
            dst.write_bytes((coll / name / "disegno.dst").read_bytes())
            fig, axes = plt.subplots(1, 3, figsize=(6.6, 2.6 if name.startswith("507") else 1.55))
            results = {m: recognise(m, dst, tmp) for m, _ in PANELS}
            nsd0, st0 = results["M3"]
            draw_stitches(axes[0], st0, nsd0["options"]["origin"])
            axes[0].set_title("DST penetrations")
            for ax, (m, title) in zip(axes[1:], PANELS):
                n = draw_satin(ax, results[m][0])
                counts[(name[:3], m)] = n
                ax.set_title(f"{title}: {n} rungs")
            xs = [p for ax in axes for p in ax.dataLim.intervalx]
            ys = [p for ax in axes for p in ax.dataLim.intervaly]
            for ax in axes:
                ax.set_xlim(min(xs) - 1, max(xs) + 1)
                ax.set_ylim(max(ys) + 1, min(ys) - 1)  # y down, as in NSD
                ax.set_aspect("equal")
                ax.set_xticks([])
                ax.set_yticks([])
            fig.tight_layout()
            fig.savefig(FIG / f"satin_{name[:3]}.pdf", metadata={"CreationDate": None, "Creator": None,
                                                               "Producer": None})
            plt.close(fig)
    lines = ["% Generated by docs/report/scripts/figure_satin.py -- do not edit."]
    for (num, m), n in sorted(counts.items()):
        tag = {"M3pre": "Before", "M3": "After"}[m]
        word = {"507": "Five", "509": "Nine"}[num]
        lines.append(f"\\newcommand{{\\Rungs{word}O{tag}}}{{{n}}}")
    (FIG / "satin_rungs.tex").write_text("\n".join(lines) + "\n")
    print(", ".join(f"{k[0]} {k[1]}: {v} rungs" for k, v in sorted(counts.items())))
    return 0


if __name__ == "__main__":
    sys.exit(main())
