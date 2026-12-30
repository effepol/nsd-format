# SPDX-License-Identifier: MIT
"""The density model of SPEC §6.4: the factor a written spacing is multiplied by.

``thread_factor(thread, design)`` and ``fabric_factor(design)``; a spacing is
sewn at ``written × fabric_factor × thread_factor`` (before the minimums of
§6.4).
"""

from __future__ import annotations

import math

FABRIC = {
    "cotton": 1.0, "polyester": 1.0, "cap": 1.0,
    "denim": 1.05, "knit": 1.05, "felt": 1.05, "pique": 1.05, "canvas": 1.05,
    "fleece": 1.1, "silk": 1.1, "leather": 1.15, "sheer": 1.2, "towel": 0.9,
}
UNDERLAY_FABRIC = {
    "cotton": 1.0, "polyester": 1.0, "denim": 1.0, "canvas": 1.0,
    "knit": 0.8, "cap": 0.8, "fleece": 0.8, "pique": 0.85, "towel": 0.7,
    "felt": 1.2, "sheer": 1.3, "leather": 1.3, "silk": 1.3,
}
TABLE = {0: 1.0, 40: 1.0, 75: 0.5, 60: 0.875, 30: 1.25, 12: 2.0}


def fabric_factor(design: dict) -> float:
    return FABRIC[design.get("fabric", "cotton")]


def thread_factor(thread: dict, design: dict, obj: dict | None = None) -> float:
    """The thread factor of SPEC §6.4; with the object, its nova.sewnFor counts."""
    own = _factor(thread, design)
    sewn_for = ((obj or {}).get("nova") or {}).get("sewnFor")
    if sewn_for and own <= 1.0:
        return min(1.0, own / _factor(sewn_for, {}))
    return own


def _factor(thread: dict, design: dict) -> float:
    yarn = (thread.get("nova") or {}).get("yarn") or thread.get("yarn")
    if yarn:
        return float(yarn["densityScale"])
    n = thread.get("weight")
    if n is None:
        n = (design.get("options") or {}).get("threadWeight")
    if n is None:
        n = 40
    if n in TABLE:
        return TABLE[n]
    return min(2.0, max(0.5, math.sqrt(40 / n)))


def fill_underlay_spacing(written: float, design: dict) -> float:
    """A fill's underlaySpacing as sewn: the fabric's own factor, never the thread, at least 0.3 mm."""
    return max(0.3, written * UNDERLAY_FABRIC[design.get("fabric", "cotton")])
