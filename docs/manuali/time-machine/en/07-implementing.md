# 7. WRITING AN ENGINE

The reference is `spec/recognition/CONTRATTO.md`, which is in Italian; schemas and field
names are in English. This chapter gives the order to read it in and what is needed in
practice. Paths are those of `github.com/effepol/nsd-format`.

## 7.1 Where to start

(1) `SPEC.md` and `schema/`: the target format.
(2) Contract §1: DST, PES and JEF, field by field, with the variants found in real files.
(3) Contract §2: intermediate formats and rules. This is the core.
(4) `spec/recognition/examples/`: one minimal design in every intermediate format, from the DST to the `.nsd`.
(5) `engine/tests/`: the collection, the truth files, the PES and JEF files.

A single step can be replaced: it only has to write the same intermediate file. With
`--from` the engine starts again from there.

## 7.2 The intermediate formats

| File | Schema in spec/recognition/schema | Contents |
|---|---|---|
| stitches.json | stitches.schema.json | Records in mm, commands, blocks, trims |
| regions.json | regions.schema.json | Painted regions, density, direction |
| classified.json | classified.schema.json | Covers and service, confidence |
| shapes.json | shapes.schema.json | Outlines, rails, direction lines |
| objects.json | objects.schema.json | NSD objects with their provenance |

Coordinates in the intermediate files start from the first point of the DST, with y
downwards. Those of the `.nsd` start from the top-left corner of the hoop:
`transform.offset`, in the extension, says how far they moved.

## 7.3 The thresholds

The engine's decisions depend on thresholds, in `spec/recognition/config.default.json`,
grouped by step. The contract (§2.8, §2.9) says what each one is for and lists the
computing tolerances left in the code. A file with only the thresholds to change is merged
over the defaults:

```
{ "read": { "trimJumps": 4 }, "params": { "travelObjects": true } }
```

## 7.4 The command line

```
dst2nsd design.dst -o design.nsd
dst2nsd design.pes -o design.nsd --config thresholds.json --dump steps/
dst2nsd design.dst -o regions.json --stop-after regions
dst2nsd design.dst -o design.nsd --from steps/shapes.json
```

| `--mode` | `recognized` (default) or `commands`: only commands translated, every run a `manual` |
| `--config` | Thresholds to merge over the defaults |
| `--dump` | Folder for the intermediate files |
| `--stop-after` | Stops after `read`, `regions`, `classify`, `shape` or `params` |
| `--from` | Starts again from an intermediate file |
| `--force` | Overwrites the output |
| `--validate` | Checks the `.nsd` against the schemas before writing it. Needs a build with the `validate` feature |

Exit codes: 0 done, warnings included; 1 wrong usage; 2 unreadable file; 3 internal defect.

## 7.5 WebAssembly

```
import init, { recognize } from "nsd-recognize-wasm";

await init();
const { nsd, warnings, summary } = recognize(bytes, "design.dst");
```

`bytes` is a `Uint8Array`, `nsd` the text of the file. An optional third argument carries the
configuration as JSON. `recognizeWithIntermediates` also returns the intermediate files. The
module is meant for a Web Worker: no network, no threads. The package is attached to the
`engine-v…` releases.

## 7.6 The recognition extension

It is in `nova.ext["io.github.effepol.recognition"]` for the document, and under the same key
in every object. A program that does not know it keeps it and ignores it.

| Document | `engine`, `mode`, `source`, `config`, `hoop`, `transform`, `summary`, `warnings` |
| Object | `confidence`, `recognized`, `equivalent`, `records`, `absorbed`, `approximations`, `alternatives`, `deviation` |

`records` ties every object to the records of the original file: with it a program can show
the original stitches beside the object. The schema is `recognition.schema.json`.

## 7.7 The tests

| L | Reading |
| S, K | Runs, regions, covers |
| C | Classification |
| F | Shape |
| P | Parameters |
| W | Writing |
| G, X, A | Determinism and timing, command line, WebAssembly |
| B | The bench (chapter 6) |

The full list is in the contract, §4. A different engine does not have to pass the tests of
the intermediate steps: the ones that count for everyone are W and B.
