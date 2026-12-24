# 2. TRANSLATE, DO NOT COPY

Translation is lossy by definition. An `.nsd` that puts every stitch back where it was,
without saying what those stitches are, is useless: it is another DST.

## 2.1 What matters, in order

(1) The right type for every part: cover, underlay, lock stitch, link.
(2) The parameters: angle, row spacing, density, kind of underlay and of lock stitch.
(3) The shape: few nodes, sharp corners, few direction lines.
(4) How close the new stitches fall to the original ones.

When in doubt, the higher item wins. That is why corners rounded off by the original
program are rebuilt, and why a ring of fill that the needle sewed as a polygon becomes a
circle again.

## 2.2 The engine says what is there, not how to apply it

Lock stitches and underlay belong to the shape they serve. The engine writes which lock
stitch is there and which kind of underlay. Size, orientation, spacing and inset are up to
the program that sews, by its own rules and for the chosen fabric.

- The file holds no scales, lengths or insets for lock stitches and underlay.
- There are no travel objects. A link is a `join` (one straight, hidden stitch) or a trim.
- Compensation is 0, because it is already in the shape measured from the stitches. Its parameters are marked as edited by hand, so a fabric preset does not add it a second time.

The price is some more trims than the original: {{raccolta.tagli_prima}} ->
{{raccolta.tagli}} over {{raccolta.b8_file}} files. This is a choice: a clean `.nsd` can be
optimized later, one full of travels has to be cleaned first.

## 2.3 Losses are declared

Every object records which stitches it comes from, what was recognized and what was
approximated, with a stable code and the measure. An example, from one leg of an A:

```
"recognized": "satin",  "equivalent": "satin+centerWalk",  "confidence": 0.65,
"records": [[223, 223], [254, 255], [310, 358], [369, 369]],
"approximations": [
  { "code": "compensation.inShape", "detail": "…" },
  { "code": "shape.simplified", "detail": "…" }
]
```

The `detail` text is in Italian; programs should rely on `code`. The list of codes is in
the contract, §2.7.
