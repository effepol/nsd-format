#!/usr/bin/env python3
"""Run every engine of refs.json on every DST of the test collection.

Writes docs/report/figures/data/results.json: for each engine and each file,
the summary of the recognition provenance and the type and underlay of every
object. Nothing here interprets the results; tables.py does.

Usage (after build_engines.sh):
    python3 -I docs/report/scripts/run_engines.py

SPDX-License-Identifier: MIT
"""

import hashlib
import io
import json
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPORT = HERE.parent
WORK = HERE / ".work"
OUT = REPORT / "figures" / "data" / "results.json"
EXT = "io.github.effepol.recognition"
UNDERLAY_KEYS = ("centerWalk", "contourUnderlay", "zigzagUnderlay")


def repo_root() -> Path:
    out = subprocess.run(
        ["git", "-C", str(HERE), "rev-parse", "--show-toplevel"],
        check=True, capture_output=True, text=True,
    )
    return Path(out.stdout.strip())


def extract_collection(ref: str, subdir: str, dest: Path) -> Path:
    """Extract the collection at a fixed commit, so the input is pinned too."""
    data = subprocess.run(
        ["git", "-C", str(repo_root()), "archive", "--format=tar", ref, subdir],
        check=True, capture_output=True,
    ).stdout
    with tarfile.open(fileobj=io.BytesIO(data)) as tar:
        tar.extractall(dest, filter="data")
    return dest / subdir


def underlay(stitch: dict) -> list:
    """Same rule as engine/crates/recognize/tests/m3.rs: only satin underlay."""
    if stitch.get("type") != "satin":
        return []
    return [k for k in UNDERLAY_KEYS if stitch.get(k) is True]


def run(binary: Path, dst: Path, tmp: Path) -> dict:
    # The engine writes the input file name into the provenance. The tests
    # (testkit check::file_name, A.1) name each file after its folder, so the
    # same name is used here and the output bytes can be compared with the
    # SHA-256 in engine/crates/wasm/tests/attesi.txt.
    named = tmp / (dst.parent.name + ".dst")
    named.write_bytes(dst.read_bytes())
    out = tmp / (dst.parent.name + ".nsd")
    subprocess.run(
        [str(binary), str(named), "-o", str(out), "--force"],
        check=True, capture_output=True,
    )
    named.unlink()
    doc = json.loads(out.read_text(encoding="utf-8"))
    prov = doc["nova"]["ext"][EXT]
    return {
        "engine": prov["engine"],
        "summary": prov["summary"],
        "objects": [
            {"type": o["stitch"]["type"], "underlay": underlay(o["stitch"])}
            for o in doc["objects"]
        ],
        "nsd_sha256": hashlib.sha256(out.read_bytes()).hexdigest(),
    }


def main() -> int:
    refs = json.loads((HERE / "refs.json").read_text(encoding="utf-8"))
    with tempfile.TemporaryDirectory() as t:
        tmp = Path(t)
        coll = extract_collection(refs["collection_ref"], refs["collection_dir"], tmp / "c")
        folders = sorted(p for p in coll.iterdir() if (p / "disegno.dst").is_file())
        files = []
        for f in folders:
            info = json.loads((f / "info.json").read_text(encoding="utf-8"))
            truth = f / "verita.json"
            files.append({
                "folder": f.name,
                "number": f.name.split("-")[0],
                "variant": "bis" if f.name.endswith("-bis") else "",
                "program": info.get("programma", ""),
                "program_version": info.get("versione", ""),
                "machine": info.get("macchina", ""),
                "licence": info.get("licenza", ""),
                "author": info.get("autore", ""),
                "dst_sha256": hashlib.sha256((f / "disegno.dst").read_bytes()).hexdigest(),
                "truth": json.loads(truth.read_text(encoding="utf-8")) if truth.is_file() else None,
            })
        engines = []
        for e in refs["engines"]:
            b = WORK / "bin" / e["milestone"]
            binary = b / "dst2nsd"
            if not binary.is_file():
                print(f"missing {binary}: run build_engines.sh first", file=sys.stderr)
                return 2
            # SHA-256 the CI expects for each output at this ref (test A.1).
            expected = {}
            attesi = subprocess.run(
                ["git", "-C", str(repo_root()), "show", f"{e['ref']}:engine/crates/wasm/tests/attesi.txt"],
                capture_output=True, text=True,
            )
            for line in attesi.stdout.splitlines():
                parts = line.split()
                if len(parts) >= 2:
                    expected[parts[0]] = parts[1]
            results = {}
            for f in folders:
                r = run(binary, f / "disegno.dst", tmp)
                r["ci_sha256_match"] = expected.get(f.name) == r["nsd_sha256"]
                results[f.name] = r
            engines.append({
                "milestone": e["milestone"],
                "tables": e.get("tables", True),
                "ref": e["ref"],
                "commit": (b / "commit.txt").read_text().strip(),
                "binary_sha256": (b / "sha256.txt").read_text().strip(),
                "toolchain": (b / "toolchain.txt").read_text().strip(),
                "results": results,
            })
    OUT.parent.mkdir(parents=True, exist_ok=True)
    data = {"collection_ref": refs["collection_ref"], "files": files, "engines": engines}
    OUT.write_text(json.dumps(data, indent=1, ensure_ascii=False, sort_keys=True) + "\n", encoding="utf-8")
    print(f"{len(files)} files x {len(engines)} engines -> {OUT.relative_to(repo_root())}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
