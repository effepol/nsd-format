# 3. THE CHAIN IN SIX STEPS

```
file.dst -1-> stitches.json -2-> regions.json -3-> classified.json
         -4-> shapes.json   -5-> objects.json -6-> file.nsd
```

Every step writes an intermediate file. The files point to the stitches by record number
and do not copy them, so one step can be replaced without touching the others. Each file
repeats the SHA-256 of the original: a step refuses inputs that come from different files.

![](605-catena.png "1:0.016,0.05 2:0.352,0.05 3:0.689,0.05 4:0.016,0.55 5:0.352,0.55 6:0.689,0.55")

(1) Read: penetrations and thread, from file 605.
(2) Painted: the regions of parallel thread, one colour each. The rest is grey.
(3) Classified: covers in light blue; underlay in orange, lock stitches in purple, links in grey.
(4) Shape: rails and nodes.
(5) Objects: columns, direction lines, groups.
(6) The `.nsd`, sewn again.

The general rule is «covers first»: find what shows on the fabric, then explain everything
else in relation to it.

## 3.1 Reading

| In | A DST, a PES or a JEF. The format is told from the bytes, then from the name. |
| Out | `stitches.json`: every record in millimetres with its command, the colour blocks, the trims, the header. |

- DST has no trim command. {{config.read.trimJumps}} consecutive jumps or more are a trim; one or two are a jump.
- No record is dropped. A damaged file gives warnings, not an error.
- The three readers give the same output: from step 2 on, the original format does not matter.

## 3.2 Painting and regions

| In | `stitches.json` |
| Out | `regions.json`: areas of dense parallel thread, with outline, holes, density, direction. |

Every run is painted on a {{config.coverage.cell}} mm grid, the resolution of DST, with a
thread {{config.coverage.threadWidth}} mm wide. Twelve direction planes, one every 15°, keep
crossing threads apart.

- A region is at least {{config.coverage.minWidth}} mm wide. Why: anything narrower is a line, not a cover.
- Its density is at least {{config.coverage.minDensity}} mm of thread per mm². Why: in the collection real covers start at 4.9 and sparse underlay reaches 3.3. An early threshold of 1.2 turned underlay into regions.
- A column goes on as long as its zigzag does, even into the tip. Why: the minimum width cut the tips off real satins.
- Two regions split where the direction jumps by more than {{config.coverage.directionBreak}}°.
- A zigzag sparser than a cover is a satin without underlay only if nothing is sewn over it. Otherwise it is underlay.

## 3.3 Covers and service

| In | `stitches.json`, `regions.json` |
| Out | `classified.json`: for every group of stitches its class, the confidence and the cover it belongs to. |

Covers first:

- Satin: the share of passes with penetrations in the middle is under {{config.cover.splitShare}}.
- Split satin: the passes have penetrations in the middle, but the direction turns, or they are equally wide with no repeating pattern.
- Fill: constant direction within {{config.cover.fillAngleSpread}}° and penetrations staggered in regular rows.

Tatami and split satin are told apart by where the inner penetrations fall. The way the
thread returns at the edge is not enough: in both it can come back in a V.

The rest is service, and the questions are asked in this order:

(1) Is it sewn before a cover and inside its area? Underlay of that cover: centre walk, contour or zigzag, depending on where it runs.
(2) Is it a few stitches with at least one return, at the start or the end of a run (within {{config.service.tieRadius}} mm)? Lock stitch.
(3) Does it take the short way from one cover to the next, or is it hidden by what is sewn later? Link.
(4) None of the three: it is a running stitch that shows, and becomes an object.

- A centre walk together with contour or zigzag is underlay only if every column of that colour has it. Why: it is often just a way to travel.
- The last passes of a satin are not a lock stitch, even when the very last is half a pass. Why: 14 invented lock stitches in 7 files of the collection.
- Appliqué and foam are recognized apart, from the sequence: placement, stop, tack-down, cover.

## 3.4 Shape

| In | `stitches.json`, `classified.json` |
| Out | `shapes.json`: outlines, rails, direction lines, paths. |

- The shape comes from the covered area, not from the stitch sequence. Straight sides rest on the row of penetrations. Why: the head of a slanted stitch sticks out and makes the edge jagged.
- Direction lines are few. Between one and the next, the new stitches stay within {{config.shape.lineAngleTolerance}}° of the original ones.
- A corner too tight for the stitch is rebuilt: its two sides are extended until they meet. If the needle followed a curve instead, the rounding stays.
- A tilt that is the same along the whole column is intended and stays. If it changes little by little it is an effect of the original program, and the stitches are squared.
- A column of constant width, sewn square, is a line with a width, not two rails.
- An outline that lies within tolerance of a circle is a circle, with four nodes.
- If the columns leave more than a {{config.shape.lostShare}} share of a cover bare, that cover stays `manual`. Why: a fill taken for satin was losing its middle.

## 3.5 Parameters and order

| In | `stitches.json`, `classified.json`, `shapes.json` |
| Out | `objects.json`: the objects with their parameters, in sewing order. |

- Satin density is measured across the stitches. Why: measured along the rail, a band at 60° came out with half the thread.
- The row spacing of a fill is measured from one row to the next, not from the density. Why: density counts the underlay too.
- What counts is the last piece of an object to be sewn, the one that stays on top. Why: a scrap of underlay sewn early put a band under the cross instead of over it.
- Start and end of every object come from the original, and so do straight joins and trims. In 0.4.0 the direction can still be turned to save trims (chapter 2).
- Columns that touch within {{config.groups.touch}} mm, of the same thread and with no trim between them, make a «Divide and direct» group.
- If the original sews all the underlay of a letter first (at least {{config.groups.underFirst}} of its stitches), the group says so with `underlay: "first"`.
- The parameters of a variety are written only when it is recognized with confidence. Otherwise it is «normal», and the user chooses.

## 3.6 Writing and losses

| In | `stitches.json`, `objects.json` |
| Out | The `.nsd` file |

- The hoop is square, the smallest of the series 5, 10, 15 cm… with {{config.write.margin}} mm to spare on each side.
- One thread for each colour block, with the colour from the header when there is one.
- The origin of the DST becomes `options.origin`: exported again, the design starts from the same point on the machine.
- The recognition data goes in the extension `io.github.effepol.recognition` (chapter 7).

The complete rules, with the record numbers of the cases they came from, are in the
contract, §2.2-2.7.
