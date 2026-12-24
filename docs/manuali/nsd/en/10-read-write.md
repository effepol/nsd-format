# 10. READING AND WRITING AN .NSD

## 10.1 Writing

(1) `version: 1`, and `nova` with `schemaVersion: 1` and `app`.
(2) The threads, with unique `id`s and `#rrggbb` colours.
(3) Hoop in mm, and fabric.
(4) The objects in sewing order, each with `id`, thread, paths and `stitch`.
(5) Numbers with at most 6 decimals, indented JSON, UTF-8.
(6) Validate against `schema/nsd.schema.json`.

## 10.2 Reading

(1) `content`: if it is not a design, stop here.
(2) `nova.schemaVersion`: if higher than your own, read-only.
(3) Keep the original JSON: it is needed to write back what you do not know.
(4) Read threads, hoop, objects. A missing field means its default.
(5) Keep a stitch type or a parameter you cannot reproduce, and tell the user.

A program without a stitch engine can still show shapes, colours, order and production data.

## 10.3 Writing back

Change the JSON that was read, do not generate a new one: it is the simplest way to lose
nothing. A test worth having: open a file with made-up fields at every level, save it without
touching anything, compare.

## 10.4 Validating

There are two schemas, JSON Schema 2020-12: `nsd.schema.json` is the entry point and refers to
`core.schema.json`. In Python:

```
import json
from jsonschema import Draft202012Validator
from referencing import Registry, Resource

schemas = [json.load(open(f"schema/{n}.schema.json")) for n in ("nsd", "core")]
registry = Registry().with_resources(
    (s["$id"], Resource.from_contents(s)) for s in schemas)
validator = Draft202012Validator(schemas[0], registry=registry)
for e in validator.iter_errors(json.load(open("design.nsd"))):
    print(e.json_path, e.message)
```

In Node, Ajv for 2020-12 works, with both schemas loaded. In the repository,
`python3 tools/validate.py` checks schemas and examples.

The schema checks the form of the data. It does not check that an object's thread exists, that
`id`s are unique or that the two rails of a satin have the same nodes: that is up to the
reader.
