# 5. THE STITCH TYPES

| `running` | Running stitch along the path |
| `satin` | Satin column |
| `fill` | Area fill |
| `applique` | Appliqué sequence |
| `layered3d` | Layered three-dimensional satin |
| `manual` | Every node is a penetration |
| `none` | The shape is shown but not sewn |

These are the parameters used most. All the others, with units, limits and defaults, are in
`schema/core.schema.json`.

## 5.1 running

| Field | Default | What it says |
|---|---|---|
| `length` | {{schema.RunningParams.length}} mm | Stitch length |
| `repeats` | {{schema.RunningParams.repeats}} | Passes along the path; 2 is there and back |
| `beanRepeats` | {{schema.RunningParams.beanRepeats}} | Extra repeats of each stitch; 2 is the triple stitch |
| `lengthPattern` | - | Several lengths used in turn |
| `zigzag`, `stem`, `motif`, `ripple` | - | Variants, each with its own parameters |

## 5.2 satin

A column is given in one of two ways:

- two paths, the rails: they have the same number of nodes, and each pair is a direction line;
- one path, the centre line, with `width`.

| Field | Default | What it says |
|---|---|---|
| `spacing` | {{schema.SatinParams.spacing}} mm | Distance between one zigzag and the next |
| `width` | {{schema.SatinParams.width}} mm | Width, only with a centre line |
| `maxStitchLength` | {{schema.SatinParams.maxStitchLength}} | Longer stitches are split; 0 is never |
| `centerWalk` | yes | Centre walk underlay |
| `contourUnderlay` | no | Underlay along the edges |
| `zigzagUnderlay` | no | Zigzag underlay |
| `underlayAuto` | no | Underlay chosen by the program: the switches above are ignored |
| `pullComp`, `pullCompPct` | {{schema.SatinParams.pullComp}} | Compensation across the width, in mm and as a percentage |
| `method` | `satin` | Also `eStitch`, `sStitch`, `zigzag` |
| `cornerStyle` | - | Style of the corners |
| `foam` | - | Satin over foam |

A missing `centerWalk` means yes: a satin without underlay is written with
`centerWalk: false`.

## 5.3 Satin corners

![](nsd-angoli.png "1:0.012,0.035 2:0.262,0.035 3:0.512,0.035 4:0.762,0.035")

(1) `normal`: the stitches turn around the corner.
(2) `mitred`: the two legs are cut along the diagonal.
(3) `capped`: one leg passes over the end of the other.
(4) `overlap`: the two legs overlap.

`cornerStyle` holds for all the sharp corners of the satin, that is turns of 30° or more. A
corner unlike the others says so on its node, with `corner`, which can also be `free`: lines
drawn by hand. A file without `cornerStyle` dates from before the field existed: the style is
worked out from the lines.

## 5.4 fill

| Field | Default | What it says |
|---|---|---|
| `method` | `tatami` | The method, below |
| `angle` | {{schema.FillParams.angle}}° | Direction of the rows, counter-clockwise on screen |
| `rowSpacing` | {{schema.FillParams.rowSpacing}} mm | Distance between rows |
| `maxStitchLength` | {{schema.FillParams.maxStitchLength}} mm | Stitch length in the row |
| `staggers` | {{schema.FillParams.staggers}} | After how many rows the stagger repeats |
| `underlay` | yes | Underlay in sparse rows |
| `underlayAngle` | {{schema.FillParams.underlayAngle}}° | Its angle, relative to the rows |
| `underlayEdge` | no | A run along the edge before the underlay |
| `underlayCross` | no | Two crossed underlay passes |
| `underpath` | yes | Inner travels stay inside the shape; if no, along the outline |
| `expand` | {{schema.FillParams.expand}} mm | Grows the shape, to overlap its neighbours |

![](nsd-metodi.png "1:0.012,0.02 2:0.262,0.02 3:0.512,0.02 4:0.762,0.02 5:0.012,0.52 6:0.262,0.52 7:0.512,0.52 8:0.762,0.52")

(1) `tatami` (2) `contour` (3) `spiral` (4) `circular` (5) `radial` (6) `meander` (7) `stipple` (8) `cross`

Tatami at 0.25 mm, the others at 0.8 mm to show the path. There are also `hilbert`,
`guided`, `flow`, `curved` and `tartan`.

## 5.5 applique

One object for the whole sequence: placement line, stop, tack-down, stop, cover. The path is
the edge of the fabric to apply.

| Field | Default | What it says |
|---|---|---|
| `tackdown` | `zigzag` | The tack-down, also `run` |
| `coverWidth` | {{schema.AppliqueParams.coverWidth}} mm | Width of the cover |
| `coverSpacing` | {{schema.AppliqueParams.coverSpacing}} mm | Density of the cover |
| `stops` | yes | The machine stops |
| `freeEdge` | no | Free edge, no tack-down |

## 5.6 manual

Every node is a penetration and the program touches nothing. It is the last resort: the
design can be sewn, but not edited as a shape.

## 5.7 Parameters a program cannot reproduce

Every parameter means what it means in the reference program. Another program:

- SHOULD translate the ones it knows: density, angle, underlay and compensation are everywhere;
- MAY ignore the ones it cannot reproduce, and SHOULD tell the user;
- MUST keep them and write them back unchanged.
