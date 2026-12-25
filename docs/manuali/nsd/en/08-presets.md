# 8. PRESETS

A shop has more to keep and share than designs: its hoops, the settings that work on a
fabric, the colours of its threads, the look of a tatami. In NSD they go in the same format
as designs. The extension is the same, `.nsd`; `content` tells what is inside.

| Content | What the file holds |
|---|---|
| `design` | A design. It is also the meaning of a file without `content` |
| `presets` | One or more presets, of one or several types |

One format means one reader, one validator, one set of rules on licences, unknown fields and
versions. A hoop maker can publish its hoops as one file; a digitizer can pass on the
settings for a difficult fabric; a program can export its whole list and take it to another
computer.

## 8.1 A preset file

```
{
  "version": 1, "content": "presets", "name": "Sample presets",
  "threads": [], "objects": [],
  "presets": [
    { "type": "stitch", "id": "org.example.presets.tatami-soft", "rev": 2,
      "name": "Tatami morbido", "names": { "en": "Soft tatami" },
      "description": "Open tatami for light fabrics.",
      "data": { "type": "fill", "method": "tatami", "rowSpacing": 0.45, "staggers": 4 } }
  ],
  "nova": { "schemaVersion": 1, "app": { "name": "Example", "version": "1.0" } }
}
```

`content` is checked before anything else, `schemaVersion` included. A program that does not
use presets, or meets a value it does not know, MUST NOT open the file as a design: it says
what the file holds and leaves it alone. `threads` and `objects` are there and empty, so an
older program opens an empty design instead of failing.

Every preset has an envelope, the same for all types, and its values in `data`:

| Field | Needed | What it says |
|---|---|---|
| `type` | yes | What the preset is, below |
| `id` | yes | Stable identifier: a reversed domain and a name for a program's presets, a UUID for a person's |
| `rev` | yes | Revision, a number that grows at every change |
| `name`, `names` | yes, no | The name people see, and the same in other languages |
| `data` | yes | The values |
| `description` | no | What it is for |
| `author`, `year`, `license` | no | They replace the document's for this preset |
| `origin` | no | Where it first came from, information only |
| `family` | no | Only for a variety: where to list it |

## 8.2 The types

| Type | What `data` holds | Applying it changes |
|---|---|---|
| `stitch` | A stitch type with its parameters | The object |
| `variety` | Where the penetrations fall in a tatami or a split satin | The object |
| `fabric` | The parameters that suit a fabric | The whole design |
| `hoop` | A hoop, cap frames included | The document's hoop |
| `threadChart` | The colours of a maker's line | Nothing: colours are picked from it |
| `optimizer` | The settings of the path optimizer | The optimizer's settings |

A type of another program has a name with dots (`com.example.sequins`). A program that does
not know it says so and keeps the preset. New types can be added to the standard without
changing the envelope.

One rule holds for all: the design keeps the values, not only the name of the preset. It sews
the same on a computer that does not have the preset.

## 8.3 stitch

A stitch type with the parameters it wants to set, and only those. Applying it leaves the
other parameters as they are, and those in the object's `nova.edited`, changed by hand. The
object records it in `nova.stitchPreset`.

```
{ "type": "satin", "spacing": 0.38, "contourUnderlay": true, "zigzagUnderlay": false }
```

## 8.4 variety

A variety changes only where the needle goes down: same shape, same density, another surface.

![](nsd-varieta.png "1:0.012,0.03 2:0.345,0.03 3:0.68,0.03 4:0.012,0.535 5:0.345,0.535 6:0.68,0.535")

(1) Tatami with no variety, stitches of 4 mm.
(2) `"offsetPattern": [0, 0.5]`: every other row shifted by half a stitch, a brickwork.
(3) `"lengthPattern": [4, 2]`: a long stitch and a short one, in turn.
(4) `"lengthRange": [2, 4]` with `"offsetRange": [0, 1]`: random lengths and shifts, no visible lines.
(5) Satin split at 4 mm, no variety.
(6) `"splitOffsetPattern": [0, 0.25, 0.5, 0.75]`: the splits step across the column.

| Tatami | `lengthPattern`, `offsetPattern`, `lengthRange`, `offsetRange`, `carve` |
| Satin | `splitLengthPattern`, `splitOffsetPattern`, `splitLengthRange`, `splitOffsetRange` |

Applying a variety replaces the whole group of fields, even those edited by hand, because the
choice is made at that moment. A variety can also set `maxStitchLength` and, with a carved
pattern, `carveSize`; if it does not, the object keeps its own. Density, compensation and
underlay stay as they were. The random ones depend on a seed, so the same file always sews the
same.

The fields it changes are added to the object's `nova.edited`, so a fabric preset leaves them
alone, and `nova.varietyPreset` records which variety it was.

`family` only says where to list it: `plain`, `weave`, `lines`, `geometric`, `animal`,
`stone`, `plant`, `elements`, `metal`, `edge`, `figure`. An unknown value counts as no
family. «Normal» is not a preset: it is the empty group.

## 8.5 hoop

![](nsd-telai.png "1:0.016,0.05 2:0.352,0.05 3:0.689,0.05")

(1) 130 × 180, straight corners.
(2) 200 × 140, rounded: the dashed line is the outer size.
(3) 130 × 60, cap frame.

```
{ "name": "Rounded hoop 200 × 140", "width": 200, "height": 140,
  "cornerRadius": 20, "outer": { "width": 240, "height": 180 } }
```

`width` and `height` are the area the machine can sew, not the frame. `kind: "cap"` marks a
cap frame, which changes sewing order and compensation. `brand` and `code` identify the
maker's hoop. Applying the preset writes the document's `hoop`, `nova.hoopKind` and
`nova.hoopRef`.

## 8.6 fabric

What a digitizer adjusts when the fabric changes, in one place:

```
{ "base": "cap", "elastic": false,
  "overlap": { "flat": 0.4, "cap": 0.4 },
  "satin": { "pullComp": 0, "contourInset": 0.5 },
  "fill": { "pullComp": 0, "underlay": true, "underlayAngle": 90 },
  "satinContourFrom": 2, "limits": { "minSpacingRatio": 0.75 },
  "stabilizer": { "type": "tear-away", "weight": "medium" },
  "topping": "none", "needlePoint": "normal" }
```

| `base` | The kind of fabric the program starts from: the document's `fabric` |
| `elastic` | A stretchy fabric, with its own warnings |
| `overlap` | How much neighbouring fills overlap, on a flat hoop and on a cap |
| `satin`, `fill`, `running` | The parameters the preset sets for each type |
| `satinContourFrom` | The satin width from which contour underlay is used |
| `limits` | The thresholds for warnings |
| `stabilizer`, `topping`, `needlePoint` | What to put under and over the fabric, and the needle point |
| `info` | Notes for the operator, in several languages |

Applying it puts the parameters into the objects, except those edited by hand, and records
`nova.fabricPreset` with its `rev`. When a newer revision arrives, the program can offer to
apply the new values.

## 8.7 threadChart

One preset is one chart: a line of a maker, with all its colours in order.

```
{ "brand": "Example", "series": "Rayon", "threads": [
  { "name": "White", "color": "#f4f4f0", "code": "0010" },
  { "name": "Red", "color": "#c4161c", "code": "0147", "lab": [42.1, 62.3, 42.9] } ] }
```

`color` is what a screen shows; `lab` is the colour measured on the spool. Picking a colour
copies its `color`, `name` and `code` into the design's thread. The thread's `brand` becomes
the name of the preset, here `"Example Rayon"`: not the chart's own `brand`, and never one of
its `names`, so the thread says the same in every language. The `weight` is not touched. The
design is not tied to the chart: if the chart changes, the design does not.

## 8.8 optimizer

The settings of chapter 7.2: which passages may be hidden, their stitch length, what may be
reordered. A program SHOULD write all its values, defaults included, so the preset still
means the same when the program's defaults change.

```
{ "optimizeRuns": false, "hiddenAlongLines": true, "hiddenAlongOtherLines": false }
```

## 8.9 Installing a preset: is it already there?

The name is for people. A preset is identified by `id`, `rev` and the fingerprint of `data`
(SHA-256 in canonical form), which the program computes and does not write.

| Same `id`, same fingerprint | Already there |
| Same `id`, another `rev` | Another version: ask whether to update |
| Another `id`, same fingerprint | Already there under another name |
| Another `id`, same name | Ask whether to rename or overwrite |

A program decides its own base presets, from its own ids: a file cannot lock a name or
replace a base preset. To change one, a person makes a copy, with a new `id`.

If `data` holds parameters the program does not know, it SHOULD install what it knows and say
what it left out, rather than refuse the preset.

## 8.10 Presets inside a design: which one wins

A design can carry copies of the presets it refers to, so whoever receives it has them too.
It is still a design: `content` decides. Opening it installs nothing; the program MAY offer
to add the presets to the person's list.

The values written in the design always win. A preset changes something only when a person
applies it. To find one by `id`, look in this order: the design, the person's list, the base
presets. If it is not found, the design stays as it is, and so does the reference.
