# 2. THE FILE

| Text | JSON in UTF-8, no BOM. Indenting by 2 spaces is recommended. |
| Lengths | Millimetres |
| Angles | Degrees |
| Numbers | At most 6 decimals, no trailing zeros: `11.4`, not `11.399999999999999`. No NaN, no infinity. |
| Origin | The top-left corner of the hoop. x to the right, y downwards, as in SVG. |
| Row angle | Counter-clockwise as seen on screen: 45 is a row rising to the right. |

A point outside the hoop is allowed: the program SHOULD warn.

Coming from DST, flip the y of the coordinates, not the angle of the rows: that one is
already as seen on screen.

## 2.1 A complete file

A tatami square with a running stitch outline (`examples/minimal.nsd`):

```
{
  "version": 1,
  "name": "Minimal example",
  "threads": [
    { "id": "t1", "name": "Red", "color": "#cc1219",
      "brand": "Madeira Polyneon", "code": "1747", "weight": 40 }
  ],
  "hoop": { "name": "Hoop 100 × 100", "width": 100, "height": 100, "shape": "rect" },
  "fabric": "cotton",
  "objects": [
    { "id": "o1", "name": "Square", "thread": "t1",
      "paths": [ { "closed": true, "nodes": [
        { "p": [30, 30] }, { "p": [70, 30] }, { "p": [70, 70] }, { "p": [30, 70] } ] } ],
      "stitch": { "type": "fill" } },
    { "id": "o2", "name": "Outline", "thread": "t1",
      "paths": [ { "closed": true, "nodes": [
        { "p": [30, 30] }, { "p": [70, 30] }, { "p": [70, 70] }, { "p": [30, 70] } ] } ],
      "stitch": { "type": "running", "length": 2.5 } }
  ],
  "nova": {
    "schemaVersion": 1,
    "app": { "name": "Hand-written example", "version": "1.0" },
    "ext": { "org.example.note": "data of another program: readers keep it" }
  }
}
```

![](nsd-minimal.png "1:0.02,0.05 2:0.52,0.05")

(1) The objects in the file.
(2) Sewn by NOVAstitch Designer. Row spacing, stitch length and underlay of the fill are not written: the defaults apply.
