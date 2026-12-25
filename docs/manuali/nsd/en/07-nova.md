# 7. THE NOVA BLOCK

`nova` holds the data of the standard that is neither shape nor stitch.

| `schemaVersion` | Version of the data model. Required, 1 today (chapter 9) |
| `app` | Name and version of the program that wrote the file |
| `hoopRef`, `hoopKind` | The hoop chosen from the list; `flat` or `cap` |
| `fabricPreset` | The fabric preset applied |
| `splitGroups` | The «Split and direct» groups |
| `optimizer`, `optimizations` | Settings of the optimizer, and what it optimized |
| `guides` | The ruler guides |
| `mode`, `edit`, `patchGroups`, `lesson` | Editor data |
| `ext` | Data of other programs (chapter 9) |

A program that does not use a field keeps it. Sewing does not depend on `nova`: the objects
already have all they need.

## 7.1 «Split and direct» groups

A satin letter is made of several columns. In the file the columns are ordinary objects with
the same `group`. The group remembers the shape they come from and how it was divided, so it
can be divided again.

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
| `contourUnderlayIds` | The contour underlay of the whole group, in sewing order. For now the same ids are in `linkIds` too |
| `start`, `end` | Where the group starts and ends |
| `underlay` | `perPart`: each piece with its own underlay. `first`: all the underlay first |

A program that does not know the groups sews the pieces, which are satins like any other, and
keeps `splitGroups`.

## 7.2 Optimizations

Drawing order is rarely the best sewing order. In NOVAstitch Designer, «Optimise» looks for
the path of the thread through a finished design: where each piece starts and ends, in which
order the pieces follow, and where the thread can pass under what is sewn later instead of
being trimmed.

It works on the path, not on the look. Shapes, stitch types, densities and colours stay as
they are, and so does the order of the colours. What it can add is straight travel stitches
that stay hidden and, at times, a sparse satin over a column already sewn. A satin column can
be sewn in several visits, if that lets the thread pass and come back without a trim.

It compares its result with the design it started from, in this order. The first item that
differs decides; if nothing gets better, the design stays as it was:

(1) thread passing over what is already sewn for more than 1 mm;
(2) thread in sight over a fill of another colour;
(3) trims;
(4) jumps without a trim;
(5) thread in sight;
(6) sparse satin;
(7) short passages allowed over the stitching;
(8) travel with the thread cut.

It is worth using on a finished design, above all with lettering and many columns close
together. When the order was set by hand on purpose, lock the objects: locked objects are not
touched. Otherwise their starts and ends are chosen again, even those set by hand. Fills other
than tatami stay where they are; running and triple stitch can be left out.

«De-optimise» brings back the sequence from before, even after saving and opening the file
again. Changes made after optimizing are lost, objects added later stay.

![](../figure/auto-trasporti/auto-trasporti-before-after.png "larga:0.55")

«Optimise design»: from 14 trims to 1 (the last), from 92.5 mm of travel with the thread cut
to 0; thread in sight grows from 11.5 to 16.5 mm, the price of the hidden passages.

Font AGS Garamond, OFL 1.1. The two designs, `.nsd` and `.dst`, are in
`docs/manuali/nsd/figure/auto-trasporti/`.

## 7.3 What the file keeps of an optimization

The result is written as objects in their new order. A program that sews them has to
understand two fields: `visitOf`, the satin column this object is a visit of, and `span`, the
stretch of the column to sew. Ignoring them would sew the whole column at every visit.

Beside the objects, `optimizations` keeps what is needed to go back or to do it again:

| `level`, `objectIds` | What was optimized, and the objects that came out of it |
| `params`, `thresholds` | The values it was made with |
| `algorithm` | The version of the optimizer |
| `fabric` | The fabric it was made for. If it changes, a program MAY offer to optimize again |
| `before` | The sequence as the person had set it |

`optimizer` holds the current settings, which can also be saved as a preset (chapter 8).

The format says more than NOVAstitch Designer does today. The program optimizes the whole
design; the format also has levels for a group, a selection or one thread. It has fields to
keep the starts and ends set by hand (`manualSE`), to let the order of the colours change
(`colorOrder`), and to put an object before or after another (`nova.order`), which the program
does not apply yet. The standard describes the data, not the method: another program can use
an optimizer of its own.

## 7.4 Guides

```
"guides": [ { "axis": "x", "at": 50 }, { "axis": "y", "at": 32.5 } ]
```

`axis: "x"` is a vertical guide at that x, `axis: "y"` a horizontal one. They are not sewn and
do not move when the hoop changes.

## 7.5 In an object

| `edited` | The parameters changed by hand: a preset does not overwrite them |
| `stitchPreset` | The preset the stitch comes from, with `id` and `rev` |
| `varietyPreset` | The chosen variety |
| `order` | Order constraints for the optimizer: before, after |
