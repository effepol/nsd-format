# 4. THE VERSIONS

Every version on the same collection: {{raccolta.file}} DST files, {{raccolta.punti}}
stitches, folder `engine/tests/dst` at commit {{commit.raccolta}}. Each one is compiled
again from its own commit and sewn with the same program, NOVAstitch Designer
{{commit.cli}}.

| Stage | Commit | manual % | Objects | Nodes | Trims | Area % | Direct. ° |
|---|---|---|---|---|---|---|---|
| DST | - | - | - | - | {{raccolta.tagli_prima}} | - | - |
| M2 | {{commit.M2}} | {{raccolta.M2_manual}} | {{raccolta.M2_oggetti}} | {{raccolta.M2_nodi}} | {{raccolta.M2_tagli}} | {{raccolta.M2_area}} | {{raccolta.M2_direzione}} |
| M3 | {{commit.M3}} | {{raccolta.M3_manual}} | {{raccolta.M3_oggetti}} | {{raccolta.M3_nodi}} | {{raccolta.M3_tagli}} | {{raccolta.M3_area}} | {{raccolta.M3_direzione}} |
| M3B | {{commit.M3B}} | {{raccolta.M3B_manual}} | {{raccolta.M3B_oggetti}} | {{raccolta.M3B_nodi}} | {{raccolta.M3B_tagli}} | {{raccolta.M3B_area}} | {{raccolta.M3B_direzione}} |
| M4 | {{commit.M4}} | {{raccolta.M4_manual}} | {{raccolta.M4_oggetti}} | {{raccolta.M4_nodi}} | {{raccolta.M4_tagli}} | {{raccolta.M4_area}} | {{raccolta.M4_direzione}} |

`manual` is the share of stitches that were not recognized. Trims, area and direction
compare the design sewn again with the original (chapter 6), on the
{{raccolta.b8_file}} files that have runs to compare.

Nodes say how editable a design is; area and direction how much it looks like the original
once sewn. M2 is perfect in the last two columns and useless in the first ones: it is the
DST under another name.

## 4.1 M2: the chain (0.2.0)

Reading, threads, hoop, trims and jumps translated. No recognition: every run is a
`manual`. It was there to prove the chain from end to end. It lives on as the `commands`
level: `dst2nsd --mode commands`.

## 4.2 M3: the pioneer

Satin, running stitch, lock stitches and underlay, recognized from the stitch sequence.
Fills stayed `manual`. It was never released.

## 4.3 Why the method changed

M3 cut the stitch sequence wherever something changed, then classified each piece. It did
not hold, for two reasons:

- a satin alternating whole and split stitches fell into pieces, and each piece looked like something else;
- underlay, lock stitches and links blurred the shape, although the program that sews makes its own anyway.

If service gets made again, it does not need rebuilding: it is enough to know it is there.
So covers come first, from the painted area, and everything else is one of their
parameters.

## 4.4 M3B: covers first

The chain of chapter 3. The columns of a letter are in a group, outlines are clean, corners
are rebuilt. Fills come out as plain tatami. M3 and M3B carry the same engine number
(0.3.0): the commit tells them apart.

## 4.5 M4: fills, appliqué, foam (0.4.0)

- Row spacing, stitch length and stagger of tatami, measured from the rows.
- Ring fills: `circular`, `contour`, `spiral`.
- True circles, sparse satins, appliqué, satin over foam.
- For lock stitches and underlay only the kind is written.

## 4.6 M6: PES and JEF

Released with M4, in 0.4.0. The same designs converted to PES and JEF give the same types in
{{raccolta.formati_uguali}} files out of {{raccolta.formati}}. The ones that differ:
{{raccolta.formati_diversi}}.
