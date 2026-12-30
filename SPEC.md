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
| `hoop` | should | Hoop: `name`, `width`, `height` (mm: the sewable area, not the outer frame, as the hoop sits on the machine), `shape` (`"rect"` or `"oval"`), `cornerRadius` (mm, only `"rect"`: rounded corners), `outer` (`width`, `height`, mm: outer size, information only). |
| `fabric` | should | Fabric kind: `cotton`, `polyester`, `denim`, `knit`, `sheer`, `felt`, `towel`, `cap`, `fleece`, `pique`, `leather`, `canvas`, `silk`. |
| `machine` | may | Machine settings the engine uses: stitch limits, trim distance, ties and lock styles, speed (`spm`), cutter. |
| `options` | may | Design-wide engine options (knockdown, basting…). |
| `name`, `references`, `groupNames`, `groupParents`, `threadLocks`, `threadSources` | may | Title, reference pictures, layer groups, thread bookkeeping. |
| `content` | may | What the file holds: `"design"` (missing: design), `"presets"` (section 15) or `"font"` (section 16). |
| `license`, `author`, `year` | may | Licence and copyright notice of the file (section 14). |
| `presets` | with `content: "presets"` | The presets (section 15). In a design, optional: copies of the presets it uses. |
 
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

`nova.yarn` (optional) is the entry of the writer's thread list this thread is, with the numbers it is sewn with: `{ "id", "densityScale", "width"? }`. `id` is the entry's name in that list (`"serafil-200-2"`); a reader that does not know it keeps it and uses the numbers. `densityScale` (over 0, at most 4) is the thread's density factor (section 6.4), used instead of the one from `weight`. `width` (mm, over 0) is the width of the thread laid on the fabric, for previews only: it changes no stitch, and when it is missing each program uses its own. `weight` stays the thread number, for programs that do not know `yarn`. Without `yarn` nothing changes.

### 6.4 Density
The spacings written in the objects are those of a No. 40 thread on a fabric of factor 1. The true spacing is

  true spacing = written spacing × fabric factor × thread factor

- **Fabric factor**, from the document's `fabric`: `cotton`, `polyester`, `cap` 1; `denim`, `knit`, `felt`, `pique`, `canvas` 1.05; `fleece`, `silk` 1.1; `leather` 1.15; `sheer` 1.2; `towel` 0.9.
- **Thread factor**, of the object's thread: its `nova.yarn.densityScale` if there is one; otherwise from its number N, the thread's `weight`, or the design's `options.threadWeight` for a thread without one, or 40: N = 40 (or 0) → 1, 75 → 0.5, 60 → 0.875, 30 → 1.25, 12 → 2 (a table, not the formula), any other N → √(40 / N), kept between 0.5 and 2. No rounding. `densityScale` is not kept between 0.5 and 2.

The factors apply to: a satin's `spacing` (at least 0.1 mm after the product), also the satin of `foam` and `layered3d`; a satin's `zigzagUnderlaySpacing` and the `underlayZigzagSpacing` of `layered3d` (at least 0.5 mm); an appliqué's `coverSpacing`; a fill's `rowSpacing` (at least 0.1 mm) and `endRowSpacing`; a density ramp's `dense` (at least 0.08 mm) and `sparse`.

They do not apply to: stitch lengths, running, zigzag and motif lines, cross stitch, meanders, compensation, underlay insets, the lengths and offsets of a variety (only the distance of its rows changes), the sparse passes an engine adds by itself. A fill's `underlaySpacing` is not scaled by the thread, `yarn` included; the fabric scales it by a factor of its own: true underlay spacing = `underlaySpacing` × (`cotton`, `polyester`, `denim`, `canvas` 1; `knit`, `cap`, `fleece` 0.8; `pique` 0.85; `towel` 0.7; `felt` 1.2; `sheer`, `leather`, `silk` 1.3), never under 0.3 mm. A satin's `zigzagUnderlaySpacing` follows the general rule above.

Example: `spacing` 0.4 with a No. 75 thread on cotton is sewn at 0.2 mm.

**Written for another thread.** An object's `nova.sewnFor` (`{ "weight", "yarn"? }`, `yarn` as a thread's) says the object's spacings are written for that thread, not for No. 40. Then the thread factor is: the factor of the object's thread, as without `sewnFor`, when it is over 1 (a thread thicker than No. 40, such as No. 30 or No. 12); otherwise the factor of the object's thread divided by the factor of `sewnFor` (computed the same way: its `yarn.densityScale`, else its `weight`), never over 1. The fabric factor and the minimums stay. Missing: as written for No. 40. It is on the object, and not on the lettering, so that it stays when a lettering is turned into shapes. Examples, on cotton, with `sewnFor` `{ "weight": 75 }`: sewn with a No. 75, factor 1; with a No. 60 or a No. 40, factor 1 (0.875 / 0.5 and 1 / 0.5, kept at 1); with a No. 30, 1.25; with a No. 12, 2; with a thread of `densityScale` 0.467, 0.467 / 0.5 = 0.934.
 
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
| `hoopRef`, `hoopKind` | The hoop as chosen in the writer's list (`id`, `name` and, for a hoop preset, `rev`; section 15); `hoopKind`: `"flat"` or `"cap"` (a cap frame changes sewing order and compensation). |
| `fabricPreset` | Identifier of the fabric preset used. |
| `optimizations` | What the path optimizer optimized, one entry per optimization, with the values it was made with. Each entry MAY have `fabric`: `{ "fabric", "preset" }`, the design's `fabric` and `nova.fabricPreset` (`{ "id", "rev" }` or `null`) when the result was applied. A program MAY warn that the optimization should be made again when they differ from the current ones; without `fabric`, no warning. Information only: the embroidery does not change. |
| `guides` | Ruler guides, information only: a list of `{ "axis", "at" }`. `axis` `"x"`: a vertical guide at x = `at`; `"y"`: a horizontal guide at y = `at`; `at` in mm in the design plane (section 4), any value. Order has no meaning; duplicates are allowed. The embroidery does not change, and changing hoop leaves `at` as it is. Showing and snapping are settings of the program, not of the file. Missing: no guides; a writer SHOULD NOT write an empty list. A reader skips a guide that is incomplete or wrong and keeps the others. |
| `mode` | `"studio"` or `"assisted"`: how the design was edited. |
| `edit`, `patchGroups`, `lesson` | Editor data (patch grids, lesson state). Readers that do not edit MAY ignore them, and MUST keep them. |
| `ext` | Third-party extension data (section 9). |
 
Object level (`objects[].nova`): `edited` — the names of parameters a person changed by hand (a preset must not overwrite them); `stitchPreset` — `{ "id", "rev" }` of the stitch preset the object's stitch comes from; `varietyPreset` — the same for its variety (section 15). `noOptimize` — true: a program that looks for a better sewing order MUST leave the object as it is, stitch for stitch, and MAY change what is sewn before and after it; unlike a locked object, it can be moved and edited. Written only when true; missing: false. `sewnFor` — the thread the object's spacings are written for (section 6.4). `letterPiece` — on a piece of a lettering's letter that was sewn by its recipe (section 16): `piece`, its place in the letter in the order of the font, from 0; and, only when the font has them, `start` and `end` (a position along the piece from 0 to 1, measured as the `t` of a letter point), `link` and `trimAfter` (the font's, after this piece). It says what the recipe changed, so that a program can sew the letter without the recipe, also without the font: it keeps the objects of the letter that have `letterPiece`, puts back the font's values, and drops the letter's other objects, which are the runs the recipe added (they do not have it). A program that makes the path again takes `letterPiece` away from the objects it writes. The objects that sew the stretches of one divided column (section 16) are one piece: they carry the same `letterPiece`, with `stretches`, how many objects sew that column (missing: 1), and to undo the recipe a program keeps one of them, without `span` and `visitOf`, as the whole column. It does so only if they are as many as `stretches` says (one deleted at the end of the column would otherwise look like an end left short), still cover the column (an end left short, section 16, counts as covered) and are the same in everything but `id`, `visitOf`, `span`, `link` and `trimAfter`: if a stretch was deleted, or changed on its own, the letter is left as it is. A program MAY write `letterPiece` also on a letter without a recipe whose path it changed on its own, for instance to follow the order and the ways of the font's author: the meaning and the rules are the same, with that path in place of the recipe. A letter with no `letterPiece` at all has nothing to undo, and is left as it is. If the pieces of a letter are not numbered 0, 1, 2… each once (the stretches of one column count once), the letter is left as it is; a last piece deleted from the design stays deleted, and if it carried the font's end, the program chooses the end. The object still carries all its parameters.

Lettering level (`objects[].text.nova`, the same on every object of a lettering). The fields say how the lettering was laid out, for a program that lays it out again; the objects are already in place. Three of them:

| Field | Meaning |
|---|---|
| `letterGap` | mm, 0 or more. The same distance between every two letters of a word: the shortest way from the thread of a letter to the thread of the letters before it. Beside a sign (an apostrophe, a hyphen) and across a space the font's own spacing stays; so it does on an arc or along a path, where the field does not count. Missing: the font's own spacing. |
| `trimOver` | mm, 0 or more. Between two objects sewn one after the other that belong to the same lettering (same `text.group`), a way over nothing longer than this is trimmed, and one up to this is not, in place of the design's own lengths. An object's own `trimAfter`, `link` and `minJump` win; a longer way that the sewing covers follows the design's rules. Missing: the design's lengths. |
| `trimOverRests` | `true`: `trimOver` is kept but does not count, because a path optimizer made the path with the design's lengths. A program that changes the lettering takes it away, and `trimOver` counts again. Missing: `false`. |

Unlike the others, `trimOver` changes what is sewn. A program that does not know it sews the design with the design's lengths: the same stitches in the objects, with trims in other places. A writer that wants the same trims everywhere MUST NOT rely on it alone, and writes `trimAfter` on the objects.
 
## 9. Unknown data and extensions
 
This is what makes NSD extensible and safe to share between programs.
 
1. A reader MUST accept fields it does not know, at any level, and MUST NOT fail on them.
2. A reader that writes the file back MUST keep unknown fields **untouched** (same value, same place).
3. A program that adds its own data MUST put it under a **namespaced key**: a reversed domain it controls, then a name, e.g. `"com.example.sequins"`. At document level the place is `nova.ext`; in an object, its `nova.ext` (a key directly in the object, as earlier files and the recognition engine write it, stays valid); at other levels (a thread) the key goes directly in that object. Plain keys without a dot are **reserved** for this specification.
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
- `zones`, `outline`, `fastening` (in a hoop, section 15): areas drawn over the hoop (safe, centre, sides at risk of distortion: cap frames), a sewable area that is neither a rectangle nor an ellipse, how the fabric is held (screw, magnetic, clamp).
- `weight`, `material`, `length`, `price` (in a thread chart and in its threads, section 15): the thread number, what it is made of, the spool's metres, what it costs.

Until these are specified, programs that need them use namespaced extensions (section 9).
 
## 13. Relation with NOVAstitch Designer
 
NOVAstitch Designer (GPL-3.0) is the reference implementation: it reads and writes NSD and its engine defines the reference meaning of stitch parameters. The specification and schema live in this separate repository so that any program, open or closed, can adopt the format.
 

## 14. Licence and authorship

Any NSD file (a design, a preset file) MAY say under which licence it is shared and whose it is, at document level:

| Field | Meaning |
|---|---|
| `license` | `{ "spdx", "text", "url" }`, at least one of `spdx` and `text`. `spdx`: an [SPDX licence expression](https://spdx.org/licenses/) (`"CC-BY-4.0"`, `"CC0-1.0"`, `"MIT OR Apache-2.0"`). `text`: free text, for a proprietary or custom licence, or a note on the SPDX one. `url`: where the full text is. |
| `author` | Who made the content, as it goes in a copyright notice: a person, a company or a group. |
| `year` | Year of the copyright notice. |

A missing `license` says nothing about the licence: it does not mean free to use. A program MUST keep these fields when it writes the file back, and SHOULD show them before a file is shared or a preset is installed. In a preset file, a preset's own `license`, `author` and `year` replace the document's for that preset.

## 15. Preset files

An NSD file can hold **presets** instead of a design: named settings to save, share between computers and people, and choose from in a program. The extension stays `.nsd`; only `content` says what the file holds.

```json
{
  "version": 1, "content": "presets", "threads": [], "objects": [],
  "author": "NOVAstitch Designer authors", "year": 2026, "license": { "spdx": "CC0-1.0" },
  "presets": [
    { "type": "stitch", "id": "org.example.presets.tatami-soft", "rev": 2,
      "name": "Tatami morbido", "names": { "en": "Soft tatami" },
      "data": { "type": "fill", "method": "tatami", "rowSpacing": 0.45, "staggers": 4 } }
  ],
  "nova": { "schemaVersion": 1, "app": { "name": "…", "version": "…" } }
}
```

`threads` and `objects` stay, empty, so a preset file is also a valid design and an older reader shows an empty design instead of failing. A reader meeting a `content` it does not know MUST NOT open the file as a design: it says the content is not supported and leaves the file untouched.

The same holds for `"presets"`:

- A program that knows this section but does not use presets, or none of the file's types, MUST NOT open the file as a design: it says that the file holds presets, and which, and leaves it untouched.
- A program checks `content` before anything else in the document, `nova.schemaVersion` included.
- A writer leaves `threads` and `objects` empty. A reader that finds objects in a preset file reads the presets, says that the rest is ignored, and does not write the file back.
- Programs made before this section open the file as an empty design. So that a person understands what it is, a writer SHOULD give the document a `name` that says it holds presets.

**A preset** (`presets[]`, at least one):

| Field | Required | Meaning |
|---|---|---|
| `type` | yes | What the preset is (below). |
| `id` | yes | Unique within the file (a reader that finds it twice keeps the first and says so). Stable identifier, chosen when the preset is made and never changed: a reversed domain and a name for a program's own presets, a UUID for a person's. |
| `rev` | yes | Revision, an integer that grows at every change. |
| `name` | yes | The name people see; `names`: the same in other languages (BCP 47 tag → name). |
| `data` | yes | The values, as the type says. |
| `description`, `author`, `year`, `license`, `origin` | no | `license`, `author`, `year` replace the document's (section 14). `origin`: where the preset first came from, information only. |
| `family` | no | Only for a `variety`: the family it is listed under ("Varieties" below). |

**Types.** Types of this specification, each with its schema in `schema/nsd.schema.json`:

| Type | `data` |
|---|---|
| `stitch` | Like an object's `stitch`: the stitch `type` and its parameters (a tatami, a satin…). The parameters given are the preset's; applying it leaves the others, and those listed in the object's `nova.edited`, as they are. |
| `variety` | The pattern of the needle points of a tatami (`type: "fill"`) or of the split stitches of a satin (`type: "satin"`), with the field names of `stitch`. Applying it **replaces the whole group** ("Varieties" below). |
| `optimizer` | The settings of the path optimizer, as `nova.optimizer`, without `preset`. A writer writes every value it knows, defaults included: a program's defaults may change. |
| `hoop` | A hoop, as the document's `hoop`, plus `kind` (`"flat"`, the default, or `"cap"`), `brand` and `code` ("Hoops" below). |
| `fabric` | A fabric: `base`, the document's `fabric` the engine uses (required); `elastic`; `overlap` between neighbouring fills (`flat`, `cap`, mm); the `satin`, `fill` and `running` parameters it sets; `satinContourFrom`; warning `limits`; `info` per language; `stabilizer`, `topping`, `needlePoint`. |
| `threadChart` | A thread chart: the colours of a maker's line, with their codes ("Thread charts" below). |

**Parameters a program does not know.** When a program installs a preset whose `data` holds parameters it does not know (another program's, or a newer version's), it SHOULD install what it knows and tell the person which parameters it left out, rather than refuse the preset. This is about installing a preset in a program's own list; a program that writes the preset file back still keeps everything (section 9).

New types (fabrics, machines…) are added with their schema and a line in `schema/README.md`; the envelope does not change and `schemaVersion` stays the same. Other programs' types use a namespaced name (section 9), e.g. `com.example.sequins`. A reader that does not know a type says so and keeps the preset untouched.

**Identity.** The name is for people, not for identity. A program compares a preset with its own by `id`, `rev` and a fingerprint: the SHA-256 of `data` in canonical form (keys sorted, numbers as this specification writes them), computed by the program, not stored.

For the fingerprint, a hoop's `data.name` is left out (it is a name), and so are the fields equal to the default the schema gives; writers SHOULD NOT write those in a hoop.

- Same `id`, same fingerprint: the preset is already there.
- Same `id`, another `rev`: another version of the same preset; the program asks whether to update or keep its own.
- Another `id`, same fingerprint: already there under another name, which the program says.
- Another `id`, same name as one of the person's: the program warns and asks whether to save it under another name or overwrite.

Whether a preset is a program's **base preset**, whose name is locked and which cannot be changed or overwritten, is decided by the program from its own ids, never by the file: a file cannot lock a name. A preset with the same name as a base preset is saved only under another name. Names are compared without regard to case and to spaces at the ends, in every language of `names`. A file's preset with the `id` of a base preset never replaces it: same fingerprint, it is already there; another, the program offers to save it as the person's own, with a new `id` and another name. To change a base preset, a person makes a copy: new `id` (a UUID), another name, `origin` the base preset's `id`.

A design that uses a stitch preset records it in the object's `nova.stitchPreset` (section 8).

**Hoops.** Applying a hoop preset sets the document's `hoop` (`name`, `width`, `height`, `shape`, `cornerRadius`, `outer`), `nova.hoopKind` from `kind`, and `nova.hoopRef: { "id", "name", "rev" }`. `width` × `height` are the sewable area, both above 0. A rounded hoop is a `"rect"` with `cornerRadius`, never another `shape`: a program that does not know the field sees a rectangle. The radius is at most half the shorter side; a reader that finds more uses that. With `"oval"` it is ignored.

**Varieties.** A variety's `data` has `type` and fields of `stitch` with the same names, units and limits as there (`FillParams` and `SatinParams` in the schema). Applying one replaces a whole group of the object's fields:

| `type` | Fields taken away | Fields a variety can set |
|---|---|---|
| `fill` | `lengthPattern`, `offsetPattern`, `lengthRange`, `offsetRange`, `carve` | the same, `maxStitchLength`, `carveSize` |
| `satin` | `splitLengthPattern`, `splitOffsetPattern`, `splitLengthRange`, `splitOffsetRange` | the same |

1. All the fields of the second column are taken away from the object's `stitch`, those in `nova.edited` too: the choice is the person's, and is made now. No other field is taken away.
2. The fields the variety gives are written. Without `maxStitchLength` or `carveSize` in the variety, the object keeps its own.
3. The fields changed are added to `nova.edited`, so that a fabric preset leaves them, and `nova.varietyPreset` records the variety.
4. Everything else (density, compensation, underlay, seed, bisatin) stays as it is.

A tatami variety has either a `carve` or sequences and ranges; for the lengths one of `maxStitchLength`, `lengthPattern`, `lengthRange`, for the shifts one of `offsetPattern`, `offsetRange`; the same for a satin's. A variety goes only on its own kind: a tatami without gradient or tartan, a satin without foam. Other stitch parameters found in a variety are not applied, and the program says so.

A variety MAY have `family`, next to `name` and outside `data`, so that two equal varieties stay equal whatever their family. Known values: `plain`, `weave`, `lines`, `geometric`, `animal`, `stone`, `plant`, `elements`, `metal`, `edge`, `figure`. It only says where people find it in a list: missing, or a value a reader does not know, means no family, never an error.

"No variety" ("Normal" in a program's list) is not a preset and is never in a file: it is only the emptying of the group, step 1, and takes `nova.varietyPreset` away.

**Thread charts.** One preset is one chart: a maker's line, not a single colour. Its `data`:

| Field | Required | Meaning |
|---|---|---|
| `brand` | yes | The maker, to group charts in lists. |
| `series` | no | The maker's line. |
| `threads` | yes | The colours, at least one, in the chart's order. |

Each of `threads` has the fields of a design's thread (section 6.3), with the same names: `name` and `color` (required), `code` as the maker writes it, always text (`"0003"`), left out when there is none. There is no `id`. `lab` (`[L, a, b]`) is a colour measured on the spool, information only. Names and codes may repeat within a chart: a reader keeps every entry. `color` is what a screen shows of the thread, an approximation.

When a person chooses a colour of a chart, the design's thread gets its `color`, `name` and `code`, and the preset's `name` as `brand` (`"Example Rayon"`, never one of its `names`: the thread says the same in every language). The design does not refer to the chart and holds no copy of it, and no later change to the chart changes the design. The thread's `weight` is not touched: it changes what is sewn.

**Presets inside a design, and which one wins.** What a file holds is said by `content` alone: a file with `presets` and `content` missing or `"design"` is a design. Its `presets` are copies of presets it refers to, and only those: in `nova.hoopRef`, `nova.fabricPreset`, `nova.optimizer.preset`, `nova.optimizations[].fabric.preset`, and in the objects' `nova.stitchPreset` and `nova.varietyPreset`. A writer leaves out, on saving, those nothing refers to any more, and base presets, which each program has; without any, there is no `presets`. Ids are unique here too.

The values written in the design are the truth: `hoop`, `stitch`, `nova.optimizer` and the others are what is sewn, and no preset changes them unless a person applies it. Opening the design installs nothing: the program MAY offer to add the presets to the person's list.

- To find a preset the design refers to, by `id`: first the design's `presets`, then the person's list, then the base presets. Not found: the design stays as it is, the reference too.
- To start something the design does not decide (a new design's hoop, a new object's variety, the optimizer's settings when the design has none): the preset the person chose as default, else the base preset. The default is a setting of the program, never in a file.

**Fabric presets and `nova.fabricPreset`.** Applying a fabric preset to a design sets `fabric` to the preset's `base`, puts its parameters into the objects (except those in an object's `nova.edited`), and records `nova.fabricPreset: { "id", "rev" }` with the preset's `id` and `rev`. The design keeps all the values, so it sews the same without the preset. A program that has a preset with that `id` and a higher `rev` may offer to apply the new values; with no such preset, it keeps `nova.fabricPreset` as it is. The `id` of a preset exported from a program is the one the program writes in `nova.fabricPreset`, so the two always match.

## 16. Font files

An NSD file can hold an **embroidery font**: letters already digitized, which a program puts into a design as a lettering. `content` is `"font"`; the extension stays `.nsd`.

```json
{
  "version": 1, "content": "font", "name": "Font: Example Blocks", "threads": [], "objects": [],
  "author": "…", "year": 2026, "license": { "spdx": "CC0-1.0" },
  "font": {
    "id": "3b0c8a1e-5f0d-4c59-8a57-6f2d1c9e4b70", "rev": 1, "name": "Example Blocks",
    "capHeight": 30, "threads": [{ "id": "k1", "name": "Black", "color": "#000000" }],
    "glyphs": [{ "name": "I", "advance": 11, "objects": [ … ], "route": { … } }]
  },
  "nova": { "schemaVersion": 1, "app": { "name": "…", "version": "…" } }
}
```

What section 15 says of `"presets"` holds for `"font"`: `threads` and `objects` of the document stay empty; a program that does not use fonts MUST NOT open the file as a design, says that it holds a font and leaves it untouched; `content` is checked before anything else. A writer SHOULD give the document a `name` that says it holds a font (`"Font: …"`), for programs made before section 15. `license`, `author` and `year` are the document's (section 14). The document's `presets` hold copies of the person's varieties the letters refer to (`nova.varietyPreset`), and only those.

**The font** (`font`):

| Field | Required | Meaning |
|---|---|---|
| `id`, `rev` | yes | As a preset's (section 15): stable identifier, revision that grows at every change. |
| `name` | yes | The name people see; `names`: the same in other languages (BCP 47 tag → name). |
| `description`, `keywords` | no | Text, and words to find the font. |
| `original`, `copyright` | no | The font it was drawn from: `{ "name", "url" }`, and its copyright lines (text). A file never holds the original's outlines. |
| `capHeight` | yes | Height of the capitals at 100 %, in mm: the recommended size. Every length of the font is at this size. |
| `minScale`, `maxScale` | no | How much smaller and larger it may be sewn (1 = 100 %, also when missing). Outside, a program warns. |
| `lineHeight` | no | Distance between the baselines of two lines, mm. |
| `space` | no | Advance of a space, mm. |
| `direction` | no | `"ltr"` (the default) or `"rtl"`. |
| `letterCase` | no | `"upper"` or `"lower"`: the font has only that case, and a text is converted to it. Missing: as typed. |
| `defaultGlyph` | no | Name of the letter used for a character the font does not have. Missing: such characters are left out. |
| `reversible` | no | A line of text may be sewn from its end to its start, to shorten the jumps. Default true. It uses `reverseGlyphs` when the font has them, else the same letters. |
| `guides` | no | Heights in mm above the baseline: `xHeight`, `ascender`, `descender`, `overshootTop`, `overshootBottom` (below). For editing, not for sewing. |
| `noOptimize` | no | true: the letters are best sewn as they are drawn. A program that makes a lettering with the font SHOULD set `noOptimize` (section 8) on its objects; the person can take it off. Who makes the font says it: a program does not guess it from the letters. Written only when true; missing: false. |
| `link` | no | From one letter to the next: `"trim"`, `"jump"` or `"join"`, as `text.nova.link`. Missing: the program decides. |
| `threads` | no | The threads of the letters, as a design's (section 6.3), with their `nova` block (`kind`, `yarn`). |
| `kerning` | no | Pairs `{ "left", "right", "value" }`: glyph names and mm; a value above zero brings the two letters closer. |
| `glyphs` | yes | The letters, at least one. `reverseGlyphs`: letters for a line sewn the other way (`reversible`). |
| `ext` | no | Other programs' data, under namespaced keys (section 9), e.g. `"org.inkstitch"` for the fields of an Ink/Stitch font folder that have no name here. |

**Coordinates.** A letter is drawn in its own plane: mm, x to the right, y downwards as in a design (section 4), the baseline at y = 0 and the letter starting at x = 0. Capitals reach y = −`capHeight`. The **height** of a guide is −y: positive above the baseline, negative below (a `descender` of −4.9 is 4.9 mm under it). `overshootTop` and `overshootBottom` are the heights reached by round letters (O, G). A `capHeight` found in `guides` is ignored: the font's own is the one.

**A letter** (`glyphs[]`):

| Field | Required | Meaning |
|---|---|---|
| `name` | yes | The character (`"A"`, `"ff"`), with a suffix for its position in a word (`.init`, `.medi`, `.fina`, `.isol`) and for variants (`.alt1`). Unique within `glyphs`. |
| `advance` | yes | How far the next letter starts, mm. |
| `objects` | yes | The **clean letter**: objects of this specification (section 6.2), with their whole `stitch`, without the runs that join one piece to the next. Ids unique within the letter. |
| `start`, `end` | no | Where the letter starts and ends, set by hand: a letter point (below). |
| `link` | no | As the font's, for this letter only. |
| `route` | no | The recipe: in which order and which way the pieces are sewn (below). |

**A letter point** is `{ "object", "t" }`: the id of one of the letter's objects and a position `t` along it, from 0 to 1, as a fraction of the length of a line that depends on the object:

- a two-rail satin: the **middle line**. The points of the two rails at the same fraction of their own length are paired and the middle of each pair taken; `t` is measured along the length of that line. Its direction is the first rail's; if the second rail runs the other way (turned round, its ends are nearer to the first rail's), it is turned round first. Rungs, `swapRails` and `reverse` do not count.
- a satin drawn as one line: that line, from its first node.
- a fill or a running stitch: the first path, from its first node; on a closed path the closing segment counts too.

Lengths are measured on the true curves (section 6.1), not on the polygon of the nodes. Because a letter point names the object and not a place, it follows the letter at every size.

**The recipe** (`route`), optional:

| Field | Required | Meaning |
|---|---|---|
| `for` | yes | `"sha256:"` and the SHA-256, in lowercase hexadecimal, of the letter it was made for (below). |
| `by` | no | Who made it: `{ "app", "algorithm" }`. Information only. |
| `steps` | yes | In sewing order. Every object of the letter appears in exactly one step, except a satin column sewn in stretches, which has one step for each (below). |

A step: `object` (the piece), `start` and `end` (points `[x, y]` of the letter, with the meaning of an object's `start` and `end`: they also give the direction), `via` (the running-stitch line sewn before the piece, from the end of the previous one: points of the letter, mm), `link` (`"jump"` or `"trim"`, before the piece, when the two do not touch, as the dot of an i). `span` (the stretch of a divided column, below).

A reader applies a recipe by putting `start` and `end` on the objects, adding the `via` runs and the jumps and trims: the result is an ordinary design. The recipe is **valid** only if all of these hold, otherwise it is **ignored as a whole**, never in part, and the program sews the clean letter by its own rule:

1. `for` is the fingerprint of the letter as it is in the file: the SHA-256 of the JSON object `{ "objects", "start", "end" }` of that letter (without `route`; a missing `start` or `end` is left out, never written as null), serialized as RFC 8785 (JSON Canonicalization Scheme), with the numbers as they are written in the file;
2. every step names an object of the letter, and every object has its step: one, without `span`; or, for a divided column, two or more, all with `span`; or, for a column that is only shortened, one with `span`, as below;
3. no step holds `span`, unless the reader applies it: a reader that does not know divided columns sews the clean letter. Other unknown fields of a step follow section 9.

**A divided column.** A recipe MAY sew a satin column in two or more stretches, with other pieces between them, so that the thread does not have to come back over the letter. The object stays whole in `objects`, and the fingerprint does not change: only the steps say where the column is divided. Each stretch is a step with the same `object` and a `span`:

| Field of `span` | Required | Meaning |
|---|---|---|
| `from`, `to` | yes | Points of the letter, taken onto the middle line of the column: where the stretch begins and ends, in the direction it is sewn. |
| `fromPairs`, `toPairs` | no | Whole numbers from 0 up: how many pairs of stitches (there and back) the stretch sews beyond `from` and beyond `to`. Missing: 0. |
| `fromAt`, `toAt` | no | SHOULD be written on a column that closes or crosses itself. Numbers from 0 to 1: which place of the column `from` and `to` are, when one point is on two of them (below). Both or neither. |

- Only a satin column with two rails, or drawn as one line, that is neither a two-colour satin nor over foam. A fill or a running stitch is not divided.
- The stretches meet: two that are next to each other along the column share the point between them, written with the same numbers, whichever way each is sewn. Together they cover the column from one end to the other, once, except an end left short (below). `fromPairs` and `toPairs` do not count for this.
- **One stretch alone.** A column with an end left short (below), or both, MAY be sewn whole for the rest: one step, with `span`. A single step with `span` that leaves no end short is not written: the step goes without it.
- **An end left short.** The first or the last end of the column MAY stay uncovered, where it lies over another piece or under one: `from` or `to` is then the point where the column comes out of that piece, and that side has at least 1 in its `fromPairs` or `toPairs` (2 is usual), the pairs that go into it at the font's own size. The line that comes in there grows with the letter and the distance between the stitches does not: when the letter is sewn larger, the reader multiplies that number by the size (1.4 for a letter 1.4 times the font's) and rounds it up; smaller, it keeps the number written. At a joint the number is the same at every size. Never at a joint, and never without those pairs: that is a hole, and the recipe is ignored.
- **The joint.** Two stretches that only meet may open when the fabric pulls. The stretch sewn first SHOULD go one pair further, under the one sewn later, with 1 in its `fromPairs` or `toPairs` on that side. The measure is in pairs and not in mm because the letter grows with its size and the distance between the stitches does not. However large the numbers, a stretch never goes beyond the ends of the column. No tie-in or tie-off at a joint, except where the thread is trimmed.
- **A column that closes (an O) or crosses itself (an 8).** There one point can be two places of the column. `fromAt` and `toAt` say which: the position along the middle line, as a part of its length, from 0 at the first pair of points of the rails to 1 at the last, in the direction of the rails (of the line, for a column drawn as one line). The point is what counts, and the position chooses among the places where the column passes by it; if none is within 0.1 mm of the point (measured in the letter as it is in the file, before any scaling) and within 0.05 of the position, the recipe is ignored. The stretch is sewn from `fromAt` to `toAt`, forward when `fromAt` is the smaller, and never goes over the place where the column closes: that place is 0 on one side and 1 on the other, and a stretch ends there. Two stretches that meet write the same number for the point they share, or 0 and 1 where the column closes. Without the two numbers each point is the nearest place, as in an object's `span`. On other columns a program does not write them.
- The step's `start` and `end` say where the needle goes in and out of the stretch, and may be other points than `from` and `to`: a little inside the column, or on its edge, where the running line before it (`via`) arrives or the one after it leaves. They do not change which part of the column is sewn.
- `underlay` and `sparse`, which an object's `span` has, are not written in a step. The first stretch sewn lays the underlay of the whole column, up to the point where an end is left short, and the others none.

A reader that applies it writes one object for each stretch, with the whole outline of the column, `visitOf` and `span`; `start` and `end` stay out of those objects: the stretch is the `span`'s, and it begins and ends on the side of the column where the line before it arrives and the one after it leaves. When the lettering moves or bends the letter, on an arc or along a path, the outline of the column and the points of its stretches are moved in the same way in all of those objects, so that the stretches still meet. If one condition does not hold, the recipe is ignored as a whole.

A program that changes a letter (an object, its `start` or `end`) and does not compute recipes leaves `route` as it is: the fingerprint no longer matches, and the recipe stops counting by itself. A program that computes recipes makes them again when it saves.

**Which start and end win.** In a design: the one set in the lettering (`text.nova.manual`), then the letter's `start` and `end` in the font, then the recipe's first `start` and last `end`. If the lettering moves a start or an end, the recipe of that letter does not count for that letter, and the program computes the path. Optimising a lettering ignores the recipes; whether it keeps the starts and ends set by hand is the program's choice.

**At another size.** Outlines, `advance`, `kerning`, `lineHeight`, `space`, the guides, the points of the recipe and the width of a satin drawn as one line grow with the letter. Density, compensation, stitch lengths, underlay distances, the lengths of a variety and the thresholds of trims and jumps stay in mm. A recipe stays valid at any size: its points are scaled with the letter.

**A lettering in a design** keeps, in each object's `text`, the font (`text.font`: for a font file, its `id`), the letter (`text.glyph`) and the letter number. In `text.nova.manual`, a start or end set by hand is a `LetterPoint`: `piece`, the number of the piece in the letter as the font lists it, counting from 0, and `t`, required; and `object`, optional, the id of that object in a font file. A writer writes `object` when the font is a font file, and `piece` always. A reader uses `object` if the installed font has an object with that id, else `piece`, else the font's own start or end.

**The file of the person who draws the font** is a font file too: the same `content`, with the outlines it was drawn from under the program's namespaced key. A program removes its own working data when it saves a font to share.
