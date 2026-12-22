#!/usr/bin/env python3
"""Makes the PES and JEF test files again from the DSTs of ../dst.

    pip install pyembroidery==1.5.1
    python3 converti.py [--novastitch PATH] [--check]

- pyembroidery/  written by pyembroidery 1.5.1 (MIT);
- novastitch/    written by `novastitch convert` (NOVAstitch Designer,
                 release cli-v0.7.0-ottimizza.2), only with --novastitch.

--check writes nothing: it compares with the files in the folders. The save
time in the JEF header (14 characters at byte 8) is set to a fixed value, so
the files do not depend on the day. pyembroidery gives random colours to a
DST without colours: the seed is fixed too.
"""

import argparse
import hashlib
import importlib.metadata
import random
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
DST = HERE.parent / "dst"
PYEMBROIDERY = "1.5.1"
NOVASTITCH_SHA256 = "47abfd0ffd09d7869f6e1126b93d66edd93f439bc323c799d0d29912dc64a40c"
DATE = b"20261222000000"
NAMES = [
    "016-cuore",
    "501-quadrato-tatami",
    "503-cerchio-tatami",
    "514-fermature-sette-quadrati",
    "601-stemma-repubblica",
    "605-scudetto-babbini",
    "612-alfabeto-serif-maiuscole",
    "701-applique",
    "703-paillettes",
]


def fixed_date(path):
    data = bytearray(path.read_bytes())
    data[8:22] = DATE
    path.write_bytes(data)


def with_pyembroidery(source, target):
    import pyembroidery

    random.seed(1)
    pyembroidery.write(pyembroidery.read(str(source)), str(target))


def with_novastitch(program):
    def convert(source, target):
        subprocess.run(
            [program, "convert", str(source), str(target)],
            check=True,
            stdout=subprocess.DEVNULL,
        )

    return convert


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--novastitch", help="the novastitch binary")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()

    found = importlib.metadata.version("pyembroidery")
    if found != PYEMBROIDERY:
        sys.exit(f"pyembroidery {found}: serve la {PYEMBROIDERY}")
    converters = {"pyembroidery": with_pyembroidery}
    if args.novastitch:
        digest = hashlib.sha256(Path(args.novastitch).read_bytes()).hexdigest()
        if digest != NOVASTITCH_SHA256:
            sys.exit(f"novastitch: SHA-256 {digest}, atteso {NOVASTITCH_SHA256}")
        converters["novastitch"] = with_novastitch(str(Path(args.novastitch).resolve()))

    different = []
    for folder, convert in converters.items():
        for name in NAMES:
            for extension in ("pes", "jef"):
                target = HERE / folder / f"{name}.{extension}"
                with tempfile.TemporaryDirectory() as tmp:
                    # The programs take the design name from the file name.
                    source = Path(tmp) / "disegno.dst"
                    source.write_bytes((DST / name / "disegno.dst").read_bytes())
                    made = Path(tmp) / f"disegno.{extension}"
                    convert(source, made)
                    if extension == "jef":
                        fixed_date(made)
                    if args.check:
                        if not target.is_file() or target.read_bytes() != made.read_bytes():
                            different.append(f"{folder}/{target.name}")
                    else:
                        target.parent.mkdir(exist_ok=True)
                        target.write_bytes(made.read_bytes())
    if different:
        sys.exit("file diversi: " + ", ".join(different))


if __name__ == "__main__":
    main()
