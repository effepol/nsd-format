# SPDX-License-Identifier: MIT
"""RFC 8785 (JSON Canonicalization Scheme) and the fingerprint of a font's letter.

``canonical(value)`` gives the canonical UTF-8 bytes of a JSON value read with
``json.loads``; ``glyph_fingerprint(glyph)`` gives ``"sha256:<hex>"`` of
``{ objects, start, end }`` of a letter (SPEC §16), the value of ``route.for``.

Usage: python3 tools/jcs.py FONT.nsd   (prints each letter and whether its
recipe matches)
"""

from __future__ import annotations

import hashlib
import json
import math
import sys


def _number(x) -> str:
    if isinstance(x, bool):
        raise TypeError("bool is not a number")
    if isinstance(x, int):
        x = float(x) if abs(x) >= 2**53 else x
        if isinstance(x, int):
            return str(x)
    if not math.isfinite(x):
        raise ValueError("NaN and Infinity are not JSON")
    if x == 0:
        return "0"
    if x.is_integer() and abs(x) < 2**53:
        return str(int(x))
    # ECMAScript Number.prototype.toString: shortest round-trip digits
    r = repr(x)
    if "e" not in r and "E" not in r:
        return r[:-2] if r.endswith(".0") else r
    mant, exp = r.lower().split("e")
    exp = int(exp)
    neg = mant.startswith("-")
    mant = mant.lstrip("-")
    digits = mant.replace(".", "")
    point = (mant.index(".") if "." in mant else len(mant)) + exp
    digits = digits.rstrip("0") or "0"
    k = len(digits)
    if 0 < point <= 21:
        s = digits + "0" * (point - k) if k <= point else digits[:point] + "." + digits[point:]
    elif -6 < point <= 0:
        s = "0." + "0" * (-point) + digits
    else:
        e = point - 1
        s = (digits[0] + ("." + digits[1:] if k > 1 else "")) + "e" + ("+" if e > 0 else "-") + str(abs(e))
    return ("-" if neg else "") + s


def _string(s: str) -> str:
    out = ['"']
    for ch in s:
        c = ord(ch)
        if ch == '"':
            out.append('\\"')
        elif ch == "\\":
            out.append("\\\\")
        elif c < 0x20:
            out.append({8: "\\b", 9: "\\t", 10: "\\n", 12: "\\f", 13: "\\r"}.get(c, "\\u%04x" % c))
        else:
            out.append(ch)
    out.append('"')
    return "".join(out)


def _ser(v) -> str:
    if v is None:
        return "null"
    if v is True:
        return "true"
    if v is False:
        return "false"
    if isinstance(v, (int, float)):
        return _number(v)
    if isinstance(v, str):
        return _string(v)
    if isinstance(v, list):
        return "[" + ",".join(_ser(x) for x in v) + "]"
    if isinstance(v, dict):
        keys = sorted(v, key=lambda k: k.encode("utf-16-be"))
        return "{" + ",".join(_string(k) + ":" + _ser(v[k]) for k in keys) + "}"
    raise TypeError(type(v))


def canonical(value) -> bytes:
    return _ser(value).encode("utf-8")


def glyph_fingerprint(glyph: dict) -> str:
    letter = {"objects": glyph.get("objects", [])}
    for k in ("start", "end"):
        if k in glyph and glyph[k] is not None:
            letter[k] = glyph[k]
    return "sha256:" + hashlib.sha256(canonical(letter)).hexdigest()


def main(argv) -> int:
    doc = json.loads(open(argv[1], encoding="utf-8").read())
    bad = 0
    font = doc.get("font", {})
    for g in font.get("glyphs", []) + font.get("reverseGlyphs", []):
        r = g.get("route")
        fp = glyph_fingerprint(g)
        state = "no recipe" if r is None else ("ok" if r.get("for") == fp else "stale")
        bad += state == "stale"
        print(f"{g.get('name')}: {state} {fp}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
