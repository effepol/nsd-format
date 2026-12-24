# 6. HOW IT IS MEASURED

A recognized object is right if, sewn again, it covers the same area with threads running
the same way. Counting equal stitches would reward copying.

## 6.1 The bench

The engine translates the DST, NOVAstitch Designer sews the `.nsd`, the bench compares the
two DST files. The program is pinned by version and SHA-256.

| Test | What it looks at | Threshold |
|---|---|---|
| B.6 | Area in common, object by object | {{config.check.areaMatch}} of the area |
| B.7 | Average direction error, object by object | {{config.check.directionError}}° |
| B.8 | The whole design: area, direction, trims, extra and missing thread | none, reported only |

An object that passes B.6 and B.7 is «good». At least 90% of every type must be. Today:

| Type | Objects | Area % | Direction % | Good % |
|---|---|---|---|---|
| Satin | {{raccolta.b6_satin_oggetti}} | {{raccolta.b6_satin_area}} | {{raccolta.b6_satin_direzione}} | {{raccolta.b6_satin_buoni}} |
| Fill | {{raccolta.b6_fill_oggetti}} | {{raccolta.b6_fill_area}} | {{raccolta.b6_fill_direzione}} | {{raccolta.b6_fill_buoni}} |
| Running stitch | {{raccolta.b6_running_oggetti}} | {{raccolta.b6_running_area}} | {{raccolta.b6_running_direzione}} | {{raccolta.b6_running_buoni}} |
| Appliqué | {{raccolta.b6_applique_oggetti}} | {{raccolta.b6_applique_area}} | {{raccolta.b6_applique_direzione}} | {{raccolta.b6_applique_buoni}} |

The columns give the share of objects that pass the test. For appliqué only the area counts:
the format has no field for the direction of its cover.

B.8 came later. B.6 and B.7 look at one object at a time: they did not see a band sewn under
instead of over, or a thread crossing the design. The pictures did.

## 6.2 The truth files

Group 5 of the collection holds designs made on purpose, each with a `verita.json` beside
it: type, underlay, lock stitches, angle. `engine/tests/verita` holds `.nsd` files written by
hand and sewn by NOVAstitch Designer: the engine has to find again what was there.

## 6.3 The boards

Numbers say that an object covers the right area, not that a digitizer would have drawn it
that way. So every stage went through boards with the original beside the objects, corrected
one by one by a digitizer. Every correction became a rule with its reason, measured on the
whole collection before it was kept.

## 6.4 Same input, same bytes

The same file with the same configuration gives the same `.nsd`, byte for byte, from the
native program and from the WebAssembly module. A test checks it at every change. No dates,
no random numbers, no ordering that depends on the machine.
