# NSD — Needlework Source Design · Specification 1.0 (draft)
 
Status: **draft** — working name, open for review. Licence of this text: CC BY 4.0. Schema and examples: MIT.
 
The key words **MUST**, **MUST NOT**, **SHOULD**, **SHOULD NOT** and **MAY** are to be read as in RFC 2119.
 
## 1. Scope
 
An NSD file (`.nsd`) is the **source** of an embroidery design: vector shapes, the stitch type and parameters of every object, sewing order, threads, hoop, fabric and production data. Stitches are not stored: a program with a digitizing engine generates them from the parameters. Machine formats (DST, PES…) are outputs; NSD is what you edit.
 
A future version will add an optional, machine-editable stitch plan (section 12). Until then, a reader without an engine can still show shapes, colours, order and production data, and MUST keep everything else.
 
## 2. Conformance
 
- A **valid file** validates against `schema/nsd.schema.json` (JSON Schema draft 2020-12, which references `schema/core.schema.json`).
- A **conforming writer** writes only valid files and follows sections 3–10.
- A **conforming reader** accepts every valid file, follows section 9 (unknown data) and section 10 (versions), and MUST NOT fail on fields or extension data it does not understand.
## 3. Encoding
 
- UTF-8 JSON (RFC 8259), no byte-order mark. Extension `.nsd`. Proposed media type: `application/vnd.nsd+json`.
- Writers SHOULD indent (2 spaces) so people can read and compare files.
- Numbers: finite only (no NaN, no Infinity). Non-integers are written with **at most 6 decimals**, trailing zeros removed (`11.4`, not `11.399999999999999`). Exponent notation SHOULD NOT be used.
- Strings that people read (names) are free text; identifiers are opaque strings, unique within their list.
## 4. Units and coordinates
 
- Lengths in **millimetres**. Angles in **degrees**.
- Plane of the design: origin at the **top-left corner of the hoop**, x to the right, **y downwards** (as in SVG). Positions outside the hoop are allowed; a reader SHOULD warn.
- Fill row direction (`stitch.angle`) is counter-clockwise **on screen** (that is, in the y-down plane).
- Relative values (0–1) are marked as such in the schema (example: a fill's `center`, relative to the shape's bounding box).
## 5. Document
 
```json
{
  "version": 1,
  "name": "…",
  "threads": [ … ],
  "hoop": { … },
  "fabric": "cotton",
  "machine": { … },
  "options": { … },
  "objects": [ … ],
  "nova": { "schemaVersion": 1, "app": { "name": "…", "version": "…" } }
}
```
 
| Field | Required | Meaning |
|---|---|---|
| `version` | yes | Structure of the core document. Always `1` in this specification. |
| `nova` | yes | The NSD block: `schemaVersion` (section 10), `app` (who wrote the file) and the standard's own document data (section 8). |
| `threads` | yes | Thread list (section 6.3). May be empty. |
| `objects` | yes | Design objects **in sewing order**: the first is sewn first. May be empty. |
| `hoop` | should | Hoop: `name`, `width`, `height` (mm), `shape` (`"rect"` or `"oval"`). |
| `fabric` | should | Fabric kind: `cotton`, `polyester`, `denim`, `knit`, `sheer`, `felt`, `towel`, `cap`, `fleece`, `pique`, `leather`, `canvas`, `silk`. |
| `machine` | may | Machine settings the engine uses: stitch limits, trim distance, ties and lock styles, speed (`spm`), cutter. |
| `options` | may | Design-wide engine options (knockdown, basting…). |
| `name`, `references`, `groupNames`, `groupParents`, `threadLocks`, `threadSources` | may | Title, reference pictures, layer groups, thread bookkeeping. |
 
The schema is the authoritative list of fields, types and defaults. A missing optional field means its default.
 
## 6. Building blocks
 
### 6.1 Paths
A shape is a list of sub-paths. A sub-path is `{ "closed": bool, "nodes": [ … ] }`. A node is `{ "p": [x, y], "i": [x, y]?, "o": [x, y]? }`: `p` is the point, `i` the incoming and `o` the outgoing Bézier handle, all absolute in mm. A node without handles is a corner; two consecutive nodes without handles make a straight segment.
 
### 6.2 Objects
| Field | Required | Meaning |
|---|---|---|
| `id` | yes | Unique within the file. |
| `thread` | yes | `id` of a thread in `threads`. |
| `paths` | yes | The shape (6.1). |
| `stitch` | should | Stitch type and parameters (section 7). Default: a tatami fill. |
| `name`, `visible`, `locked` | may | For people and editors. |
| `trimAfter`, `stopAfter` | may | Trim the thread / stop the machine after this object. |
| `ties`, `lock` | may | Tie-in and tie-off: where (`both`, `start`, `end`, `none`) and their style. |
| `start`, `end` | may | Where stitching begins and ends, [x, y] in mm; absent = chosen by the engine. |
| `minJump`, `minStitch` | may | This object's thresholds for sewing through a gap and for the shortest stitch. |
| `link` | may | Connection to the next object: `"join"` (sewn with short running stitches, no trim) or `"jump"` (jump without trim); absent = the engine decides by distance. |
| `along` | may | For a running object: `{ "line", "from", "to", "backward"? }`, a passage that runs under another running object (`line`) from A to B; its needle points are the line's holes. A missing or unsuitable line: ignored, the object sews its own path. |
| `nova` | may | NSD per-object data (section 8). |
 
### 6.3 Threads
`{ "id", "name", "color": "#rrggbb", "brand"?, "code"?, "weight"?, "nova"?: { "kind": "standard" | "metallic" } }`. `weight` is the thread number (40 standard, 60 fine, 30, 12…). `brand` and `code` identify the maker's thread so a reader can match its own catalogue.
 
## 7. Stitch types
 
`stitch.type` selects the kind of stitching; the other fields of `stitch` are its parameters. Types defined in 1.0:
 
| `type` | What it is |
|---|---|
| `none` | Shape shown, not stitched (artwork reference). |
| `running` | Running stitch along the path (also bean, motifs, zig-zag, stem, ripple variants). |
| `satin` | Satin column: from a centre line with a width, or between two rails (two sub-paths whose node pairs are the rungs). Corners: `stitch.cornerStyle` (`normal`, `mitred`, `capped`, `overlap`) is the style of all its sharp corners (a turn of 30° or more); a node's `corner` gives one corner another style, or `free` (its lines drawn by hand). A missing `cornerStyle` means a file from before the field: the program finds the style from the lines. Optional `foam` block: satin over 3D foam (contour passes 1–2, density factor, end caps). |
| `fill` | Area fill: tatami and other methods (curved, guided, flow, meander, patterns, gradients, cross stitch). Includes underlay, pull compensation and `expand` (overlap with neighbours). |
| `applique` | Automatic appliqué sequence: placement line, stop, tack-down, stop, cover. `freeEdge` = frayed-edge appliqué without tack-down. |
| `layered3d` | Layered 3D satin: inner layers generated from the column (2–4 user layers plus the final one), with its own base thread. |
| `manual` | Every node of the path is a needle penetration. |
 
**Parameters and engines.** Parameter meanings follow the reference engine (NOVAstitch Designer, derived from Filum and Ink/Stitch) and are described field by field in the schema. Another engine:
- SHOULD map the parameters it understands to its own (density, angle, underlay, compensation are common to all digitizers);
- MAY ignore parameters it cannot reproduce, and SHOULD tell the user the result may differ;
- MUST keep every parameter it ignores and write it back unchanged.
`nova.app` names the program that wrote the file, so a reader knows which engine the parameters were tuned for.
 
## 8. The `nova` block (standard data)
 
Document level (`nova`):
 
| Field | Meaning |
|---|---|
| `schemaVersion` | Integer, required. Section 10. |
| `app` | `{ "name", "version" }` of the writer. Required for writers. |
| `hoopRef`, `hoopKind` | The hoop as chosen in the writer's list; `hoopKind`: `"flat"` or `"cap"` (a cap frame changes sewing order and compensation). |
| `fabricPreset` | Identifier of the fabric preset used. |
| `optimizations` | What the path optimizer optimized, one entry per optimization, with the values it was made with. Each entry MAY have `fabric`: `{ "fabric", "preset" }`, the design's `fabric` and `nova.fabricPreset` (`{ "id", "rev" }` or `null`) when the result was applied. A program MAY warn that the optimization should be made again when they differ from the current ones; without `fabric`, no warning. Information only: the embroidery does not change. |
| `mode` | `"studio"` or `"assisted"`: how the design was edited. |
| `edit`, `patchGroups`, `lesson` | Editor data (patch grids, lesson state). Readers that do not edit MAY ignore them, and MUST keep them. |
| `ext` | Third-party extension data (section 9). |
 
Object level (`objects[].nova`): `edited` — the names of parameters a person changed by hand (a preset must not overwrite them).
 
## 9. Unknown data and extensions
 
This is what makes NSD extensible and safe to share between programs.
 
1. A reader MUST accept fields it does not know, at any level, and MUST NOT fail on them.
2. A reader that writes the file back MUST keep unknown fields **untouched** (same value, same place).
3. A program that adds its own data MUST put it under a **namespaced key**: a reversed domain it controls, then a name, e.g. `"com.example.sequins"`. At document level the place is `nova.ext`; at other levels (an object, a thread) the key goes directly in that object. Plain keys without a dot are **reserved** for this specification.
4. Extension data SHOULD be JSON only (no binary); large data (pictures) SHOULD be referenced, not embedded.
5. An extension that proves useful to many programs can be proposed for the standard (GOVERNANCE.md); it then gets a plain name in a later version.
## 10. Versions
 
- `nova.schemaVersion` is the version of this specification's data model. 1.0 = `1`.
- Adding an **optional** field with a default is a compatible change: `schemaVersion` stays the same, the specification gets a minor number (1.1, 1.2…).
- An **incompatible** change (a field removed, renamed or whose meaning changes) raises `schemaVersion` by 1, with a published migration from the previous version.
- A reader meeting a `schemaVersion` **higher** than its own MUST open the file **read-only** (or refuse it with a clear message): writing it back could lose data.
- A reader meeting a **lower** `schemaVersion` migrates it in memory and writes the current version only when the user saves.
## 11. Writing a valid file, step by step
 
1. Write `version: 1` and `nova: { schemaVersion: 1, app: { name, version } }`.
2. List the threads with unique ids and `#rrggbb` colours.
3. Set the hoop (mm) and the fabric.
4. Add the objects in sewing order; each with a unique id, a thread id, its paths in mm (origin at the hoop's top-left, y down) and its `stitch`.
5. Round non-integers to at most 6 decimals; write indented UTF-8 JSON.
6. Validate against `schema/nsd.schema.json`.
Minimal example (`examples/minimal.nsd`, valid):
 
```json
{
  "version": 1,
  "name": "Minimal example",
  "threads": [
    { "id": "t1", "name": "Red", "color": "#cc1219", "brand": "Madeira Polyneon", "code": "1747", "weight": 40 }
  ],
  "hoop": { "name": "Hoop 100 × 100", "width": 100, "height": 100, "shape": "rect" },
  "fabric": "cotton",
  "objects": [
    {
      "id": "o1", "name": "Square", "thread": "t1",
      "paths": [ { "closed": true, "nodes": [ { "p": [30, 30] }, { "p": [70, 30] }, { "p": [70, 70] }, { "p": [30, 70] } ] } ],
      "stitch": { "type": "fill" }
    },
    {
      "id": "o2", "name": "Outline", "thread": "t1",
      "paths": [ { "closed": true, "nodes": [ { "p": [30, 30] }, { "p": [70, 30] }, { "p": [70, 70] }, { "p": [30, 70] } ] } ],
      "stitch": { "type": "running", "length": 2.5 }
    }
  ],
  "nova": {
    "schemaVersion": 1,
    "app": { "name": "Hand-written example", "version": "1.0" },
    "ext": { "org.example.note": "data of another program: readers keep it" }
  }
}
```
 
Validation, for example in Node with ajv (draft 2020-12): load both schema files, compile `nsd.schema.json`, validate. In Python: `jsonschema` with a `referencing.Registry` holding both schemas.
 
## 12. Reserved for future versions
 
The following names are reserved; writers MUST NOT use them for other purposes:
- `plan` (document level): a computed, machine-editable stitch plan — penetrations with flags (stitch, jump, trim, stop, colour change), optionally with per-stitch machine data.
- `machineData` (object and plan level): speed, thread tension, presser-foot height, needle per segment.
- `devices` (document and object level): sequins, cording, chenille, beads, laser cutting, boring.
- `production` (document level): stabilizer, topping, operator instructions, multi-head and frame data, thread consumption.
- `preview` (document level): an embedded or referenced preview picture.
- `job` (document level): the production job — quantity, garments, machine and head assignment, operator (human or robotic) instructions and actions, status.
- `inventory` (document level): materials needed and reserved — threads with expected metres, stabilizers, toppings, blanks — keyed to the maker's catalogue codes.
- `vision` (document and object level): registration of the garment in the frame, reference marks, inspection results (missing stitches, breaks, distortion) compared with the design.
- `measured` (object level and fabric data): values measured on the real result (pull, shrinkage, coverage) that a program may use to correct compensation and density in later jobs.
- `history` (document level): traceability log — who or what did what, when, on which machine, real consumption and times.
Until these are specified, programs that need them use namespaced extensions (section 9).
 
## 13. Relation with NOVAstitch Designer
 
NOVAstitch Designer (GPL-3.0) is the reference implementation: it reads and writes NSD and its engine defines the reference meaning of stitch parameters. The specification and schema live in this separate repository so that any program, open or closed, can adopt the format.
 
