# 7. THE NOVA BLOCK

`nova` holds the data of the standard that is neither shape nor stitch.

| `schemaVersion` | Version of the data model. Required, 1 today (chapter 9) |
| `app` | Name and version of the program that wrote the file |
| `hoopRef`, `hoopKind` | The hoop chosen from the list; `flat` or `cap` |
| `fabricPreset` | The fabric preset applied |
| `splitGroups` | The «Divide and direct» groups |
| `optimizer`, `optimizations` | Settings of the optimizer, and what it optimized |
| `guides` | The ruler guides |
| `mode`, `edit`, `patchGroups`, `lesson` | Editor data |
| `ext` | Data of other programs (chapter 9) |

A program that does not use a field keeps it. Sewing does not depend on `nova`: the objects
already have all they need.

## 7.1 «Divide and direct» groups

A satin letter is made of several columns. In the file the columns are ordinary objects with
the same `group`. The group remembers the shape they come from and how it was divided, so it
can be divided again. In NOVAstitch Designer the command is called «Dividi e dirigi».

![](nsd-gruppo.png "1:0.016,0.05 2:0.352,0.05 3:0.689,0.05")

(1) `source`, the shape with its hole. The cuts (`cuts`) are in red, the overlap at the tip (`laps`) in orange, the direction lines (`rungs`) in blue.
(2) The pieces: three satins.
(3) Sewn.

| Field | What it says |
|---|---|
| `id` | The group of the pieces |
| `source` | The shape before it was divided, with its holes |
| `cuts` | Cut lines, with their ends on the outline |
| `rungs` | Direction lines, with their ends on the outline |
| `laps` | Corners where the legs overlap instead of being cut |
| `overlap` | How much the pieces overlap at the cuts, in mm |
| `stitch` | The satin parameters, for all the pieces |
| `pieceIds`, `linkIds` | The objects that are pieces, and those that are travels |
| `start`, `end` | Where the group starts and ends |
| `underlay` | `perPart`: each piece with its own underlay. `first`: all the underlay first |

A program that does not know the groups sews the pieces, which are satins like any other, and
keeps `splitGroups`.

## 7.2 Optimizations

`optimizations` says which objects the optimizer put in order, with which values and for which
fabric. If the fabric changes, a program MAY offer to optimize again. It is information only:
the embroidery does not change.

## 7.3 Guides

```
"guides": [ { "axis": "x", "at": 50 }, { "axis": "y", "at": 32.5 } ]
```

`axis: "x"` is a vertical guide at that x, `axis: "y"` a horizontal one. They are not sewn and
do not move when the hoop changes.

## 7.4 In an object

| `edited` | The parameters changed by hand: a preset does not overwrite them |
| `stitchPreset` | The preset the stitch comes from, with `id` and `rev` |
| `varietyPreset` | The chosen variety |
| `order` | Order constraints for the optimizer: before, after |
