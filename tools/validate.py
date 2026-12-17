#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Validate the schemas and the sample files of the NSD repository.

Checks, in this order:

1. every ``*.schema.json`` in ``schema/`` and ``spec/recognition/schema/`` is a
   valid JSON Schema draft 2020-12;
2. the five intermediate examples and ``verita.json`` in ``spec/recognition/examples/`` validate
   against their schema;
3. every ``.nsd`` in ``examples/`` and ``spec/recognition/examples/esempio.nsd``
   validate against ``schema/nsd.schema.json``;
4. the recognition provenance of ``esempio.nsd`` (document and objects)
   validates against ``spec/recognition/schema/recognition.schema.json``.

Stops at the first invalid file: prints the file, the path of the field and
the error, and exits with 1. Exits with 0 when everything is valid.

While ``schema/`` does not exist yet (request RD1 pending), step 3 is skipped
with a notice; it switches on by itself as soon as ``schema/nsd.schema.json``
is in the repository.

Usage: python3 tools/validate.py [--root REPOSITORY_ROOT]
Requires: jsonschema, referencing.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

from jsonschema import Draft202012Validator
from jsonschema.exceptions import SchemaError
from referencing import Registry, Resource
from referencing.jsonschema import DRAFT202012

DRAFT_2020_12 = "https://json-schema.org/draft/2020-12/schema"

STANDARD_SCHEMA_DIR = Path("schema")
RECOGNITION_DIR = Path("spec/recognition")
RECOGNITION_SCHEMA_DIR = RECOGNITION_DIR / "schema"
RECOGNITION_EXAMPLES_DIR = RECOGNITION_DIR / "examples"
EXAMPLES_DIR = Path("examples")

STANDARD_NSD_SCHEMA = STANDARD_SCHEMA_DIR / "nsd.schema.json"
RECOGNITION_KEY = "io.github.effepol.recognition"
RECOGNITION_EXTENSION_ID = "urn:nsd:recognition:extension"

# Intermediate example -> schema file (CONTRATTO.md, section 2.1).
INTERMEDIATES = {
    "stitches.json": "stitches.schema.json",
    "verita.json": "verita.schema.json",
    "segments.json": "segments.schema.json",
    "regions.json": "regions.schema.json",
    "classified.json": "classified.schema.json",
    "shapes.json": "shapes.schema.json",
    "objects.json": "objects.schema.json",
}


class Invalid(Exception):
    """A file that is not valid. The message names the file, field and error."""


def rel(path: Path, root: Path) -> str:
    try:
        return path.relative_to(root).as_posix()
    except ValueError:
        return path.as_posix()


def field_path(parts) -> str:
    """JSON path of a field, e.g. ``$.objects[0].stitch.type``."""
    out = "$"
    for part in parts:
        out += f"[{part}]" if isinstance(part, int) else f".{part}"
    return out


def load_json(path: Path, root: Path):
    try:
        with path.open(encoding="utf-8") as f:
            return json.load(f)
    except (OSError, UnicodeDecodeError, json.JSONDecodeError) as e:
        raise Invalid(f"{rel(path, root)}: not readable as UTF-8 JSON: {e}") from e


def schema_files(root: Path) -> list[Path]:
    files = []
    for d in (STANDARD_SCHEMA_DIR, RECOGNITION_SCHEMA_DIR):
        files.extend(sorted((root / d).glob("*.schema.json")))
    return files


def check_schemas(root: Path) -> dict[str, dict]:
    """Step 1. Returns the schemas keyed by ``$id``."""
    by_id: dict[str, dict] = {}
    for path in schema_files(root):
        schema = load_json(path, root)
        name = rel(path, root)
        if not isinstance(schema, dict):
            raise Invalid(f"{name}: $: a schema must be a JSON object")
        if schema.get("$schema") != DRAFT_2020_12:
            raise Invalid(f"{name}: $.$schema: must be {DRAFT_2020_12!r}, found {schema.get('$schema')!r}")
        try:
            Draft202012Validator.check_schema(schema)
        except SchemaError as e:
            raise Invalid(f"{name}: {field_path(e.absolute_path)}: not a valid 2020-12 schema: {e.message}") from e
        sid = schema.get("$id")
        if not isinstance(sid, str) or not sid:
            raise Invalid(f"{name}: $.$id: missing")
        if sid in by_id:
            raise Invalid(f"{name}: $.$id: {sid!r} is used by two schemas")
        by_id[sid] = schema
        print(f"ok  schema   {name}")
    return by_id


def make_registry(by_id: dict[str, dict]) -> Registry:
    return Registry().with_resources(
        (sid, Resource.from_contents(s, default_specification=DRAFT202012)) for sid, s in by_id.items()
    )


def validate(instance, schema: dict, registry: Registry, name: str, prefix=()) -> None:
    validator = Draft202012Validator(schema, registry=registry)
    errors = sorted(validator.iter_errors(instance), key=lambda e: (list(e.absolute_path).__repr__(), e.message))
    if errors:
        e = errors[0]
        where = field_path(list(prefix) + list(e.absolute_path))
        more = f" (and {len(errors) - 1} more)" if len(errors) > 1 else ""
        raise Invalid(f"{name}: {where}: {e.message}{more}")


def check_intermediates(root: Path, by_id: dict[str, dict], registry: Registry) -> None:
    """Step 2."""
    for example, schema_name in INTERMEDIATES.items():
        path = root / RECOGNITION_EXAMPLES_DIR / example
        schema_path = root / RECOGNITION_SCHEMA_DIR / schema_name
        if not path.is_file():
            raise Invalid(f"{rel(path, root)}: missing")
        schema = load_json(schema_path, root)
        validate(load_json(path, root), schema, registry, rel(path, root))
        print(f"ok  example  {rel(path, root)}  ({schema_name})")


def nsd_files(root: Path) -> list[Path]:
    files = sorted((root / EXAMPLES_DIR).glob("*.nsd"))
    files.append(root / RECOGNITION_EXAMPLES_DIR / "esempio.nsd")
    return files


def check_nsd(root: Path, registry: Registry) -> None:
    """Step 3."""
    schema_path = root / STANDARD_NSD_SCHEMA
    if not schema_path.is_file():
        print(f"--  nsd      {STANDARD_NSD_SCHEMA.as_posix()} not in the repository yet (RD1): standard schema check skipped")
        return
    schema = load_json(schema_path, root)
    for path in nsd_files(root):
        if not path.is_file():
            raise Invalid(f"{rel(path, root)}: missing")
        validate(load_json(path, root), schema, registry, rel(path, root))
        print(f"ok  nsd      {rel(path, root)}")


def check_provenance(root: Path, registry: Registry) -> None:
    """Step 4."""
    path = root / RECOGNITION_EXAMPLES_DIR / "esempio.nsd"
    name = rel(path, root)
    doc = load_json(path, root)
    ext = doc.get("nova", {}).get("ext", {}) if isinstance(doc, dict) else {}
    if RECOGNITION_KEY not in ext:
        raise Invalid(f"{name}: $.nova.ext: missing key {RECOGNITION_KEY!r}")
    ref = lambda d: {"$ref": f"{RECOGNITION_EXTENSION_ID}#/$defs/{d}"}  # noqa: E731
    validate(ext[RECOGNITION_KEY], ref("document"), registry, name, ("nova", "ext", RECOGNITION_KEY))
    count = 0
    for i, obj in enumerate(doc.get("objects", [])):
        if isinstance(obj, dict) and RECOGNITION_KEY in obj:
            validate(obj[RECOGNITION_KEY], ref("object"), registry, name, ("objects", i, RECOGNITION_KEY))
            count += 1
    if count == 0:
        raise Invalid(f"{name}: $.objects: no object carries {RECOGNITION_KEY!r}")
    print(f"ok  prov.    {name}  (document + {count} objects)")


def run(root: Path) -> None:
    by_id = check_schemas(root)
    registry = make_registry(by_id)
    check_intermediates(root, by_id, registry)
    check_nsd(root, registry)
    check_provenance(root, registry)


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parent.parent,
                        help="repository root (default: the parent of tools/)")
    args = parser.parse_args(argv)
    root = args.root.resolve()
    try:
        run(root)
    except Invalid as e:
        print(f"INVALID  {e}", file=sys.stderr)
        return 1
    print("all valid")
    return 0


if __name__ == "__main__":
    sys.exit(main())
