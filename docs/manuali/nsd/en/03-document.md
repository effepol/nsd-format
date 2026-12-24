# 3. THE DOCUMENT

| Field | Needed | What it says |
|---|---|---|
| `version` | yes | Always 1 |
| `nova` | yes | Version of the standard, program that wrote the file, document data (chapter 7) |
| `threads` | yes | The threads (chapter 6). May be empty |
| `objects` | yes | The objects, in the order they are sewn |
| `hoop` | should | The hoop |
| `fabric` | should | The fabric: `cotton`, `denim`, `knit`, `pique`, `towel`, `cap`, `leather`… |
| `machine` | no | Stitch limits, trim distance, lock stitches, speed |
| `options` | no | Options for the whole design |
| `name` | no | The title |
| `content` | no | `design` if missing, or `presets` (chapter 8) |
| `license`, `author`, `year` | no | Licence and author of the design |
| `presets` | no | Copies of the presets the design uses |

A missing optional field means its default, given in the schema.

## 3.1 The hoop

`width` and `height` are the sewable area, not the outer frame. `shape` is `rect` or `oval`.
A rounded hoop is a `rect` with `cornerRadius`: a program that does not know the field sees a
rectangle. `outer` gives the outer size, for information only.

## 3.2 The machine

| Field | Default | What it says |
|---|---|---|
| `maxStitch` | {{schema.MachineSettings.maxStitch}} mm | The longest movement before the stitch is split |
| `minStitch` | {{schema.MachineSettings.minStitch}} mm | Shorter stitches are dropped |
| `sewThrough` | {{schema.MachineSettings.sewThrough}} mm | Up to here, a connection nobody chose is always sewn |
| `trimDistance` | {{schema.MachineSettings.trimDistance}} mm | Beyond it, the connection becomes a trim |
| `ties` | yes | Lock stitches at the start and at the end |
| `lockStart`, `lockEnd` | `halfStitch` | The style of the lock stitches |
| `spm` | {{schema.MachineSettings.spm}} | Stitches per minute, to estimate times |

## 3.3 Licence and author

`license` has an SPDX expression (`"CC-BY-4.0"`), a free text, or both, and a `url`. If
`license` is missing, the file says nothing about the licence: it does not mean free to use.
A program that writes the file back MUST keep these fields.
