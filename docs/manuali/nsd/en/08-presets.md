# 8. PRESETS

An `.nsd` can hold settings instead of a design: to save them, or to pass them to another
computer or person. The extension is the same; `content` tells.

```
{
  "version": 1, "content": "presets", "name": "Sample presets",
  "threads": [], "objects": [],
  "presets": [
    { "type": "stitch", "id": "org.example.presets.tatami-soft", "rev": 2,
      "name": "Tatami morbido", "names": { "en": "Soft tatami" },
      "data": { "type": "fill", "method": "tatami", "rowSpacing": 0.45, "staggers": 4 } }
  ],
  "nova": { "schemaVersion": 1, "app": { "name": "Example", "version": "1.0" } }
}
```

`content` is checked before anything else, `schemaVersion` included. A program that does not
use presets, or meets a value it does not know, MUST NOT open the file as a design: it says
what the file holds and leaves it alone.

## 8.1 The types

| Type | What `data` holds |
|---|---|
| `stitch` | A stitch type with its parameters |
| `variety` | The pattern of the penetrations of a tatami or a split satin |
| `optimizer` | The settings of the optimizer |
| `hoop` | A hoop, cap frames included (`kind: "cap"`) |
| `fabric` | A fabric: compensation, underlay, overlaps, stabilizer, needle |
| `threadChart` | A thread chart: one line of a maker, with its codes |

A type of another program has a name with dots (`com.example.sequins`). A program that does
not know it says so and keeps the preset.

Applying a `stitch` preset changes only the parameters it holds, and not those in the
object's `nova.edited`.

## 8.2 Identity

The name is for people. A preset is identified by `id`, `rev` and the fingerprint of `data`
(SHA-256 in canonical form), which the program computes and does not write.

| Same `id`, same fingerprint | Already there |
| Same `id`, another `rev` | Another version: ask whether to update |
| Another `id`, same fingerprint | Already there under another name |
| Another `id`, same name | Ask whether to rename or overwrite |

A program decides its own base presets, from its own ids: a file cannot lock a name or
replace a base preset.

## 8.3 Varieties

A variety changes only where the penetrations fall: sequences or ranges of lengths and
shifts, or a carved pattern (`carve`). Applying it replaces the whole group of fields, even
those edited by hand, because the choice is made at that moment.

| Tatami | `lengthPattern`, `offsetPattern`, `lengthRange`, `offsetRange`, `carve` |
| Satin | `splitLengthPattern`, `splitOffsetPattern`, `splitLengthRange`, `splitOffsetRange` |

Density, compensation and underlay stay as they were. `family` only says where to list it:
`plain`, `weave`, `lines`, `geometric`, `animal`, `stone`, `plant`, `elements`, `metal`,
`edge`, `figure`. An unknown value counts as no family. «Normal» is not a preset: it is the
empty group.

## 8.4 Hoops, fabrics, thread charts

- Hoop: applying it writes `hoop`, `nova.hoopKind` and `nova.hoopRef`.
- Fabric: applying it writes `fabric` from its `base`, puts the parameters into the objects and records `nova.fabricPreset`. The design keeps all the values, so it sews the same without the preset.
- Thread chart: choosing a colour copies colour, name, code and brand into the thread. The design is not tied to the chart. The weight of the thread does not change.

## 8.5 Presets inside a design: which one wins

A design can carry copies of the presets it refers to. It is still a design: `content`
decides.

The values written in the design always win. A preset changes something only when a person
applies it. To find one by `id`, look in this order: the design, the person's list, the base
presets. If it is not found, the design stays as it is, and so does the reference.
