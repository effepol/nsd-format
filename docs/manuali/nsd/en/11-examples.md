# 11. EXAMPLES, WITH NOTES

The files are in `examples/`, under the MIT licence.

## 11.1 minimal.nsd

The file of chapter 2: two objects and an extension. The place to start when testing a
reader.

## 11.2 Stemma.nsd

![](nsd-Stemma.png "1:0.02,0.035 2:0.52,0.035")

(1) Nine objects on eight threads. Green: fills. Blue: satin. Black: running stitch.
(2) Sewn by NOVAstitch Designer.

- `Sky` is sewn first and lies under everything; `Badge ring` closes the design.
- `Sun` is a `radial` fill, `Lake` a `spiral`: same type, another method.
- `Snow caps` has two paths in one object, one for each peak.
- `Cloud` is a triple running stitch: `beanRepeats: 2`.
- `Badge ring` is a satin between two closed rails: two circles of four nodes.

The ring, without the values equal to the defaults:

```
{ "name": "Badge ring",
  "stitch": { "type": "satin", "spacing": 0.4, "pullComp": 0.25,
              "centerWalk": false, "contourUnderlay": true } }
```

## 11.3 completo.nsd

The same design with document and editor data:

- `nova.edited` on `Sky`: angle and lock stitches changed by hand, which a preset must not touch;
- `hoopKind: "cap"` with `hoopRef`: a cap frame chosen from the list;
- `fabricPreset` with `id` and `rev`;
- a reference picture (`references`), a patch grid (`patchGroups`), a lesson in progress (`lesson`);
- an extension, `org.example.campo`.

Good for testing that a program keeps what it does not know.

## 11.4 presets.nsd

Nine presets, at least one for each type: two stitches, an optimizer, three hoops (straight,
rounded, cap), a fabric, a brickwork variety and a thread chart. `threads` and `objects` are
there, and empty.

This is the whole brickwork variety: 4 mm stitches, every other row shifted by half.

```
{ "type": "fill", "maxStitchLength": 4, "offsetPattern": [0, 0.5] }
```
