# NSD schema

JSON Schema (draft 2020-12) of the `.nsd` file. A file is valid when it validates
against `nsd.schema.json` (SPEC.md, section 2).

| File | `$id` | What |
|---|---|---|
| `nsd.schema.json` | `urn:nsd:schema:nsd` | Entry point: the `nova` block and the fields of the design file; references `core.schema.json` |
| `core.schema.json` | `urn:nsd:schema:core` | The design model: objects, paths, stitch types and their parameters |

## Origin

Both files come from the reference implementation, NOVAstitch Designer
(`effepol/novastitch-designer`), folder `schema/`, at commit
`b8c786afc9a01127f5a8e8223318db133449c84f` (`b8c786a`):

- `core.schema.json` is `filum-core.schema.json` there, generated from the
  Designer's model by its generator (`crates/schema-gen`);
- `nsd.schema.json` is written by hand there.

Only the identifiers were changed: `urn:novastitch:schema:filum-core` became
`urn:nsd:schema:core` (its `$id` and every `$ref` to it) and
`urn:novastitch:schema:nsd` became `urn:nsd:schema:nsd`. Everything else is
byte for byte the same, field descriptions included: where a description names
Filum or NOVAstitch Designer, it is the reference for what the parameter means
(SPEC.md, section 7).

Changes made here after the copy (each one to be taken over by NOVAstitch
Designer, alignment rule below):

- 04/12/2026: `nsd.schema.json` requires `version`, `threads`, `objects` and
  `nova`, and fixes `version` to `1`, as SPEC.md section 5 already says.
- 04/12/2026: the three descriptions in `nsd.schema.json` that named
  `filum-core` now name `core.schema.json`, the file of this repository.
- 06/12/2026: lettering, every letter as a branched group (NSD 1.0):
  `TextSpec` gets `letter` and `glyph` on every object of a lettering, and
  `nova` (`TextNova`: `ends`, `link`, `manual`, `split`), the same on all its
  objects. Every field is optional with a default, so `nova.schemaVersion`
  stays 1. They only serve to regenerate the lettering in a program; the file
  already holds the final objects, and readers keep fields they do not know.
- 06/12/2026: `TextSpec.letter` counts from 1, once through the whole text
  (all its lines), only stitched letters (no number for spaces and characters
  the font does not have), as NOVAstitch Designer numbers them; the keys of
  `nova.manual` use the same number. No file with `letter` existed yet.
- 06/12/2026: in `TextNova.manual` the start and the end of a letter are each
  optional, at least one of them is there (`char` stays required); a missing
  one is the default one (the font's, or the `ends` rule's).
- 06/12/2026: in `TextNova.manual` each `anyOf` alternative also declares the
  field it requires (`"properties": { "start": true }`, `{ "end": true }`), so
  strict validators (Ajv's `strictRequired`) accept the schema; what a file may
  hold does not change.
- 06/12/2026: `SplitGroup.underlay` (RD8): `"perPart"` (each piece's underlay
  just before its satin, the default) or `"first"` (all the group's underlays,
  in the order of the pieces, then all the satins). Optional with a default:
  `nova.schemaVersion` stays 1.
- 06/12/2026: `TextSpec.font` has a description: the font's key, `"user:<folder>"`
  for the user's fonts in the FONT folder, the font's id for the bundled ones;
  not the `name` in `font.json`. Description only: validity does not change.
- 07/12/2026: connection thresholds (NOVAstitch Designer, contract rev 1891),
  in `core.schema.json`, `MachineSettings`: the new `sewThrough` (a connection
  nobody chose, up to this long, is always sewn through; 3 mm by default) and
  `trimDistance` now 10 mm by default instead of 3. A file without
  `trimDistance` now means 10 mm (before: 3 mm); a value saved in a file is
  kept. Optional with a default: `nova.schemaVersion` stays 1.
- 07/12/2026 (pending, with module r of NOVAstitch Designer): the path
  optimizer's fields in `nova`: `optimizer` (the current settings and their
  preset) and `optimizations` (what was optimized, with a copy of the values,
  the algorithm's version, the status and, for letterings, the fills' starts
  and ends). The optimizer has no connection thresholds of its own: it uses
  `machine.sewThrough` and `machine.trimDistance`. Optional:
  `nova.schemaVersion` stays 1.
- 11/12/2026 (pending, with module r of NOVAstitch Designer): «Optimise
  running and triple stitch too» (contract rev 1981, 2064, 2078):
  `optimizeRuns`, a boolean, preset true, in `nova.optimizer` and in each
  optimization's values. Not required there: an optimization saved before has
  no such value and was made without running and triple stitch. Since
  contract rev 2164, 2165, lines with curves enter the route too.
  `nova.schemaVersion` stays 1.
- 11/12/2026 (pending, with module 0 of NOVAstitch Designer): the underlay
  of a column sewn in several visits is sewn once, all of it, by the first
  visit sewn (contract rev 2070). `SpanUnderlay` goes from `own`/`none` to
  three described values: `own` (designs saved before; no longer written),
  `none`, `column`. The default stays `own`, so older files sew as before.
  `core.schema.json` copied from novastitch-designer `3eaea6a`; descriptions
  of `SpanUnderlay`, `none` and `column` corrected on 11/12 (rev 2071-2073,
  `ccf7a7f`), values and default unchanged.
  `nova.schemaVersion` stays 1.
- 11/12/2026 (pending, with module r of NOVAstitch Designer): «Hidden
  passages along lines» (contract rev 2091, 2092, 2094): `hiddenAlongLines`,
  a boolean, preset true, in `nova.optimizer` and in each optimization's
  values: the thread may run hidden along a running or triple stitch line sewn
  later, even beyond `machine.sewThrough`. Since rev 2096, 2097 only along lines
  of the same colour (other colours: `hiddenAlongOtherLines`, below). Not
  required: an optimization saved before was made without it.
  `nsd.schema.json` copied from novastitch-designer `e70f0d8`, then `ec3f564`.
  `nova.schemaVersion` stays 1.
- 11/12/2026 (pending, with module r of NOVAstitch Designer): «Also along
  lines of other colours» (contract rev 2096, 2097): `hiddenAlongOtherLines`,
  a boolean, preset true, in `nova.optimizer` and in each optimization's
  values: the thread may also run hidden along a running or triple stitch line
  of another colour sewn later. Only with `hiddenAlongLines` on (with it off,
  it counts as false, and its value is kept). Not required: missing, true, so a
  design saved with `hiddenAlongLines` alone reads it for both.
  `nsd.schema.json` copied from novastitch-designer `ec3f564`.
  `nova.schemaVersion` stays 1.
- 11/12/2026 (pending, with module 0 of NOVAstitch Designer): the sparse
  passage over a column already sewn (contract rev 2085, 2093): `Span.sparse`,
  a boolean, in `core.schema.json`: from `from` to `to`, a sparse zigzag across
  the column instead of straight stitch; not a visit (no `visitOf`). Missing:
  false, so older files sew as before. `core.schema.json` copied from
  novastitch-designer `72fa9c8`. `nova.schemaVersion` stays 1.
- 11/12/2026 (pending): preset files and the licence of a document (SPEC
  sections 14 and 15, contract rev 2107-2109), in `nsd.schema.json`. Document
  level: `content` (`"design"`, missing: design, or `"presets"`; `"font"`
  reserved), `license` (`spdx` and/or `text`, `url`), `author`, `year`, and
  `presets` (required with `content: "presets"`, at least one). `Preset`:
  `type` (`stitch`, `optimizer`, `hoop`, `fabric`, or a namespaced type), `id`, `rev`,
  `name`, `names`, `description`, `author`, `year`, `license`, `origin`,
  `data` (checked by type: `StitchParams`, `OptimizerSettings`, `Hoop`).
  Object level: `nova.stitchPreset` `{id, rev}`. Then, before merging, the
  type `fabric` (`FabricPresetData`: `base` = the document's `fabric`,
  required, and the fields of NOVAstitch Designer's presets/fabric/<id>.json
  except the envelope); a design records the fabric preset applied in
  `nova.fabricPreset` `{id, rev}`, with the preset's own `id`. New example
  `examples/presets.nsd`. All optional for a design: `nova.schemaVersion`
  stays 1. `core.schema.json` unchanged.
- 08/12/2026 (pending, with module r of NOVAstitch Designer): the jump without
  a trim between shapes (contract rev 1906 / 1907), in `core.schema.json`,
  `MachineSettings`: `jumpUpTo` (a connection nobody chose, that would be
  trimmed, is a jump without a trim up to this long) and `jumpLockOver` (up to
  this long such a jump has no lock stitches; longer, it is locked). Both in
  mm, 0 = off, not written when 0: a file without them behaves as before.
  `nova.schemaVersion` stays 1.
  Taken out on 10/12 while the change was waiting, back on 11/12 (contract
  rev 2138); `core.schema.json` copied from novastitch-designer `32e3577`.
- 12/12/2026 (pending, with modules m and r of NOVAstitch Designer): the
  contour underlay of a «Split and direct» group, by id (contract rev 2150,
  2151): `SplitGroup.contourUnderlayId`, optional, the id of the object that
  is the group's contour underlay. «Optimise design» recognizes it from this
  field and not from its shape, which depended on the fabric of the day. If no
  object has this id, the field is ignored; without it, as before, no
  fallback. `nova.schemaVersion` stays 1.
- 15/12/2026 (pending, with module 0 of NOVAstitch Designer): satin corner
  styles (contract rev 2180-2186). `SatinParams.cornerStyle` (`CornerStyle`:
  `normal`, `mitred`, `capped`, `overlap`), the style of all the satin's sharp
  corners; missing: a file from before the field, whose style the program
  finds from the lines and writes at the first opening, so `normal` is written
  explicitly. `Node.corner` (`NodeCorner`: the same plus `free`, lines drawn by
  hand), on the corner node (first rail for a two-rail satin, the path for a
  centre-line satin), for a corner unlike `cornerStyle`; on a node that is not
  a sharp corner it is ignored. `core.schema.json` copied from
  novastitch-designer `4484a55`. `nova.schemaVersion` stays 1.
- 15/12/2026 (pending, with modules 0 and m of NOVAstitch Designer):
  `Object.along` (`Along`: `line`, `from`, `to`, `backward`; contract rev
  2185-2186), a passage of a running object under a line of straight stitch,
  whose needle points are the line's holes; a missing or unsuitable line is
  ignored and the object sews its own path. `core.schema.json` copied from
  novastitch-designer `f955b04`. And `SplitGroup.contourUnderlayIds`
  (contract rev 2187-2188), all the group's contour underlays in sewing
  order, in `nsd.schema.json`. Transition: each id is also in `linkIds`, so an
  older reader removes it when it rebuilds the group instead of sewing it
  twice. Next step: when `contourUnderlayId` is removed, the ids leave
  `linkIds` in the same change. `nova.schemaVersion` stays 1.
- 16/12/2026 (pending, with module 0 of NOVAstitch Designer): the fabric an
  optimization was made for (contract rev 2222, 2225), in `nsd.schema.json`,
  `Optimization.fabric`: `{ "fabric", "preset" }`, a copy of `fabric` (the
  core `Fabric`) and of `nova.fabricPreset` (`{ "id", "rev" }` or `null`)
  written when the result of «Optimise» is applied. A program may warn that the
  optimization should be made again after a change of fabric. Optional:
  missing, an optimization from before the field, no warning and no error;
  «De-optimise» removes it with the optimization. Information only.
  `core.schema.json` unchanged. `nova.schemaVersion` stays 1.
- 22/12/2026 (pending, with module 0 of NOVAstitch Designer): which node
  holds `Node.corner` (contract rev 2205), description only in
  `core.schema.json`: the node nearest to the corner's inner vertex, on the
  satin or on the source of a «Split and direct» group
  (`splitGroups[].source`). Generated by the Designer (PR #485, commit
  76f6bd6), copied byte for byte. No change to what is valid.
  `nova.schemaVersion` stays 1.
- 08/12/2026 (pending, with module r of NOVAstitch Designer): «De-optimise»
  (contract rev 1911). An optimization keeps `before.objects`, the user's
  sequence before it (the objects in scope, whole, in the user's order, with
  starts and ends), required except for a lettering; `objectIds` is everything
  the optimization put in the design (pieces, visits `-vN`, passages `-rpN`);
  `level` also takes `selection` and `color`, the latter with its `thread`.
  `nova.schemaVersion` stays 1.
- 08/12/2026 (pending, with modules 0 and r of NOVAstitch Designer): the satin
  sewn in stretches (contract rev 1908-1911), in `core.schema.json`, `Object`:
  `span` (`Span`: `from`, `to`, `underlay` own | none, default own), the
  stretch of the column a visit sews, and `visitOf`, the id of the satin the
  object is a visit of. Optional, not written when absent: an object without
  them is the whole column, as before. `nova.schemaVersion` stays 1.
- 08/12/2026 (pending, with module r of NOVAstitch Designer): the optimizer's
  thresholds (contract rev 1912), `Thresholds` (`overMax`, `sightMax`, `touch`,
  `nodeTol`, mm, at least 0, all four required inside): in `nova.optimizer`
  (the current ones, editable by the user) and in each optimization (the ones
  it was made with). Optional; base values from module r's calculation.
  `nova.schemaVersion` stays 1.
- 08/12/2026 (pending, with module r of NOVAstitch Designer): the user's order
  constraints (contract rev 1904), an object's `nova.order`
  (`OrderConstraint`): `before` and `after`, lists of object ids or
  `group:<value>` (`group` or, for the letters of a lettering, `text.group`),
  and `inColor` (`first` | `last` in its thread). Entries no
  longer in the design are removed on saving; visits and passages copy the
  order of the object they come from. Optional: `nova.schemaVersion` stays 1.
- 10/12/2026 (pending, with modules 0, a and r of NOVAstitch Designer):
  «De-optimise» and «Optimise again» of «Optimise design» (contract rev
  2026-2029). An optimization's `before` is now optional (before: required
  except for a lettering): a file without it stays valid, and «De-optimise»
  then only puts the satin columns back together. For level `design` its
  `objects` are the whole design before the optimization, a full copy (not a
  difference). `nova.schemaVersion` stays 1.

- 10/12/2026: hidden-stitch removal taken out of the standard (decision of
  the founder; NOVAstitch Designer no longer has it: it does not write it and,
  if it finds it, ignores it and sews everything). Removed from
  `core.schema.json`: in `DesignOptions` `removeOverlaps`, `overlapMargin`,
  `coverMinWidth`, `coverMaxSpacing`, `texturedCovers`, `appliqueCovers`,
  `minFragment`, `keepUnderlay`, `trimRunning`; in `Object` `hidden`; the
  definitions `HiddenRule` and `CoverMode`. SPEC.md section 4 no longer names
  overlaps among the options. Files that have these fields stay valid: they
  are unknown data now, and a program that writes the file back keeps them
  untouched (SPEC.md, section 9). `nova.schemaVersion` stays 1 (SPEC 1.0 is
  still a draft).
- 22/12/2026 (pending, with module q of NOVAstitch Designer): preset files
  completed (SPEC section 15, contract rev 2346-2348), in `nsd.schema.json`.
  - Hoop: `cornerRadius` and `outer` (`HoopExtra`, in the document's `hoop`
    and in hoop presets), **temporary in `nsd.schema.json` until the engine
    has the field**. `HoopExtra` only adds: `name`, `width`, `height` and
    `shape` stay the core's. Module 0 adds `corner_radius` to the engine's
    `Hoop` before 1.0, `core.schema.json` is generated again, and in the same
    commit `cornerRadius` leaves `nsd.schema.json`.
  - Hoop presets (`HoopPresetData`): also `kind`, `brand`, `code`.
    `nova.hoopRef` gets an optional `rev`.
  - New preset type `variety` (`VarietyPresetData`): its fields are references
    to the core's `FillParams` and `SatinParams`. `nova.varietyPreset` on an
    object.
  - `presets` also in a design: copies of the presets it refers to.
  - A preset file has no threads and no objects. `presets` is declared next to
    its `required`, so that strict validators (Ajv's `strictRequired`) accept
    the schema.

  All optional for a design: `nova.schemaVersion` stays 1. `core.schema.json`
  unchanged.

- 22/12/2026 (pending, with module m of NOVAstitch Designer): ruler guides
  (contract rev 2359), in `nsd.schema.json`, `nova.guides`: a list of
  `Guide` `{ "axis": "x" | "y", "at": mm }`, both required. Information only,
  no effect on the embroidery. Optional: missing, no guides. The key was
  already written by NOVAstitch Designer before it was in the standard; files
  from then have the same form. `core.schema.json` unchanged.
  `nova.schemaVersion` stays 1.

- 23/12/2026 (pending, with module q of NOVAstitch Designer): thread charts as
  presets (contract rev 2394), type `threadChart`, `ThreadChartData` and
  `ChartThread` in `nsd.schema.json`. One preset is one chart; its threads have
  the names of the core's `Thread`. A design does not refer to a chart. Nothing
  changes for a design: `core.schema.json` unchanged, `nova.schemaVersion`
  stays 1.
- 23/12/2026 (pending, with module q of NOVAstitch Designer): the family of a
  variety preset, `Preset.family` in `nsd.schema.json`: optional text next to
  `name`, outside `data`. Known values `plain`, `weave`, `lines`, `geometric`,
  `animal`, `stone`, `plant`, `elements`, `metal`, `edge`, `figure`; an unknown
  value or none is not an error. `core.schema.json` unchanged,
  `nova.schemaVersion` stays 1.
- 24/12/2026 (with NOVAstitch Designer, interface texts at `bc2c53f3`):
  descriptions only. The commands named in `nsd.schema.json` and here are
  written as the program shows them in English («Split and direct»,
  «Optimise design», «De-optimise», «Optimise again», «Optimise running and
  triple stitch too»); names the program does not show are no longer quoted
  as commands, the field is described instead. Field names do not change.
  `core.schema.json`: descriptions only, generated by the Designer (PR #567,
  commit `17529aef`, SHA-256 `96f7d605…b2b9c`), copied byte for byte.
  Nothing changes in what is valid; `nova.schemaVersion` stays 1.
- 24/12/2026 (with module 0 of NOVAstitch Designer): the engine has the radius of
  a hoop's rounded corners. `cornerRadius` is in the core's `Hoop`
  (`core.schema.json`) and leaves `HoopExtra` in `nsd.schema.json`, where only
  `outer` stays. The files do not change: same name, same place, same meaning;
  0 or missing means square corners. The same regeneration gives a
  `default` to the optional fields of the core that lacked one (among them
  `Hoop.shape` "rect" and `cornerRadius` 0): each is what the Designer reads
  when the field is missing, and a field that can be null means the same when
  null and when missing. Nothing changes in what is valid. Generated by the
  Designer (commit `1b763798`), copied byte for byte: `core.schema.json`
  SHA-256 `b52febc4…ddb2`. `nova.schemaVersion` stays 1.
- 25/12/2026 (with module q of NOVAstitch Designer): font files, SPEC §16.
  `content` gets `"font"` (no longer reserved): `Font`, `Glyph`, `GlyphPoint`
  (`{ object, t }`) and `GlyphRoute` (the recipe, with its fingerprint `for`:
  SHA-256 of `{ objects, start, end }` of the letter in RFC 8785, computed by
  `tools/jcs.py`) in `nsd.schema.json`; where a letter point falls:
  `tools/letterpoint.py`. In a design, `LetterPoint` gets
  `object`, optional, next to `piece`, still required. Example
  `examples/font.nsd` (CC0, from module q). Nothing changes for a design:
  `core.schema.json` unchanged, `nova.schemaVersion` stays 1.
- 25/12/2026 (with module q of NOVAstitch Designer, commit `d3e1c4c5`):
  `objects[].nova.letterPiece` (`LetterPiece`), optional: on a piece of a
  lettering's letter sewn by its recipe, its place in the letter and the
  font's start, end, link and trim (SPEC §8, §16). `nsd.schema.json` as in the
  Designer, SHA-256 `59a90c68…3823`; `core.schema.json` unchanged,
  `nova.schemaVersion` stays 1.
- 26/12/2026 (with NOVAstitch Designer): `objects[].text.nova` gets
  `letterGap`, `trimOver` and `trimOverRests`, all optional: the same distance
  between the letters, the lettering's own length for a trim, and that length
  at rest (SPEC §8). SPEC §8 also says that `letterPiece` may be on a letter
  without a recipe. `nsd.schema.json` SHA-256 `b52668bf…315b`;
  `core.schema.json` unchanged, `nova.schemaVersion` stays 1.
- 27/12/2026 (for NOVAstitch Designer): `font.noOptimize` and
  `objects[].nova.noOptimize`, both optional: a search for a better sewing
  order leaves the object as it is, and a lettering made with such a font
  starts that way (SPEC §8, §16). `nsd.schema.json` SHA-256
  `29e9aa34…e520`; `core.schema.json` unchanged, `nova.schemaVersion` stays 1.
- 29/12/2026 (asked by NOVAstitch Designer): `objects[].nova.ext`, optional,
  as the font's `ext`: other programs' data for one object, under namespaced
  keys (SPEC §9; e.g. the pen of the Designer). `core.schema.json` unchanged,
  `nova.schemaVersion` stays 1.
- 29/12/2026 (asked by NOVAstitch Designer, density model read in r-motore
  `62a2b4d8`): `threads[].nova.yarn` (`id`, `densityScale`, `width`),
  optional; SPEC §6.4 writes the density model down (fabric and thread
  factors, what they scale). Reference: `tools/density.py`; example
  `examples/yarn.nsd`. `core.schema.json` unchanged, `nova.schemaVersion`
  stays 1.
- 29/12/2026 (asked by NOVAstitch Designer for its 1.0): `visitStep`, optional,
  in `OptimizerSettings` (`nova.optimizer`) and `OptimizerParams`
  (`nova.optimizations[].params`): every how many mm along a satin column the
  optimizer may stop and come back, 1 to 5, missing 1. It changes no stitch.
  `core.schema.json` unchanged, `nova.schemaVersion` stays 1.
- 30/12/2026 (asked by NOVAstitch Designer): `objects[].nova.sewnFor`
  (`{ weight, yarn? }`, SPEC §6.4: the thread an object's spacings are
  written for; thread factor = own / sewnFor's, never over 1) and the font's
  `threads` with their `nova` block (`kind`, `yarn`), as a design's. `yarn` is
  now `$defs/Yarn`, shared by the three places. Examples: `examples/yarn.nsd`
  (an object with `sewnFor`), `examples/font.nsd` (a thread with `yarn`; the
  letters and their fingerprints unchanged). `core.schema.json` unchanged,
  `nova.schemaVersion` stays 1.
- 30/12/2026, correction asked by NOVAstitch Designer: with `sewnFor`, a thread
  thicker than No. 40 (factor over 1) keeps its own factor; otherwise the
  ratio, never over 1. Descriptions only; fields, examples and validity
  unchanged.

The examples `examples/Stemma.nsd` and `examples/completo.nsd` come from the
same folder and commit (`schema/examples/`), unchanged except for the fields
removed on 10/12/2026 (above).

- 26/12/2026 (draft, with modules q and r of NOVAstitch Designer, contract rev
  2646): a satin column divided in a letter's recipe (SPEC §16): several steps
  for one object, each with `span` (`from`, `to`, `fromPairs`, `toPairs`,
  `fromAt`, `toAt`). The same numbers in an object's `span` (`core.schema.json`,
  `Span`): pairs of stitches beyond the ends of the stretch, 0 when absent, and
  the place on a column that closes or crosses itself. A column that is only
  shortened at an end: one step with `span`. `letterPiece`: the
  stretches of one column are one piece, and `stretches` says how many they
  are. `nova.schemaVersion` stays 1.

## Licence

In this repository the schema and the examples are licensed under MIT
([LICENSE](../LICENSE)); the texts (SPEC.md, README.md, GOVERNANCE.md and the
`.md` documents) under CC BY 4.0 ([LICENSE-SPEC](../LICENSE-SPEC)). The
schema's origin is CC0 1.0 (public domain dedication in NOVAstitch Designer),
which allows it; since 11/12/2026 the `$comment` of `nsd.schema.json` says MIT
too, as the founder decided. The Designer program itself is
GPL-3.0-or-later: none of its code is in this repository.

## Alignment rule

This repository holds the canonical schema. A change to the model goes first
through a pull request on this repository; the generator stays in NOVAstitch
Designer, whose CI checks that the schema it generates is identical to the one
here at a fixed commit.

Check: `python3 tools/validate.py` validates the schemas and every example.
