# SPDX-License-Identifier: MIT
"""The validator must reject invalid files, naming the file and the field.

Each test copies the repository files the validator reads into a temporary
folder, replaces one valid file with its invalid twin from ``invalid/`` and
runs the validator there.

Run from the repository root: python3 -m unittest discover -s tools/tests -v
"""

from __future__ import annotations

import contextlib
import io
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
INVALID = HERE / "invalid"

sys.path.insert(0, str(ROOT / "tools"))
import validate  # noqa: E402

HAS_STANDARD_SCHEMA = (ROOT / "schema" / "nsd.schema.json").is_file()


class ValidatorTest(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.root = Path(self._tmp.name)
        for d in ("schema", "examples", "spec/recognition/schema", "spec/recognition/examples"):
            if (ROOT / d).is_dir():
                shutil.copytree(ROOT / d, self.root / d)

    def tearDown(self):
        self._tmp.cleanup()

    def run_validator(self):
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = validate.main(["--root", str(self.root)])
        return code, err.getvalue()

    def replace(self, invalid_name, target):
        shutil.copyfile(INVALID / invalid_name, self.root / target)

    def test_repository_is_valid(self):
        code, err = self.run_validator()
        self.assertEqual(code, 0, err)

    def test_rejects_invalid_intermediate(self):
        self.replace("stitches.json", "spec/recognition/examples/stitches.json")
        code, err = self.run_validator()
        self.assertEqual(code, 1)
        self.assertIn("spec/recognition/examples/stitches.json", err)
        self.assertIn("$.frame", err)

    def test_rejects_invalid_provenance(self):
        self.replace("esempio.nsd", "spec/recognition/examples/esempio.nsd")
        code, err = self.run_validator()
        self.assertEqual(code, 1)
        self.assertIn("spec/recognition/examples/esempio.nsd", err)
        self.assertIn("$.objects[0].io.github.effepol.recognition.confidence", err)

    @unittest.skipUnless(HAS_STANDARD_SCHEMA, "schema/nsd.schema.json not in the repository yet (RD1)")
    def test_rejects_invalid_nsd(self):
        self.replace("minimal.nsd", "examples/minimal.nsd")
        code, err = self.run_validator()
        self.assertEqual(code, 1)
        self.assertIn("examples/minimal.nsd", err)
        self.assertIn("$.version", err)

    @unittest.skipUnless(HAS_STANDARD_SCHEMA, "schema/nsd.schema.json not in the repository yet (RD1)")
    def test_rejects_nsd_without_required_fields(self):
        # SPEC §5: version (always 1), nova, threads and objects are required.
        cases = {
            "{}": "$",
            '{"version": 2, "threads": [], "objects": [], "nova": {"schemaVersion": 1}}': "$.version",
            '{"version": 1, "objects": [], "nova": {"schemaVersion": 1}}': "$",
            '{"version": 1, "threads": [], "objects": []}': "$",
            '{"version": 1, "threads": [], "objects": [], "nova": {}}': "$.nova",
        }
        for text, path in cases.items():
            with self.subTest(text=text):
                (self.root / "examples/minimal.nsd").write_text(text + "\n", encoding="utf-8")
                code, err = self.run_validator()
                self.assertEqual(code, 1, text)
                self.assertIn("examples/minimal.nsd", err)
                self.assertIn(path, err)

    # Lettering, every letter as a branched group (decision of 06/12): the
    # fields that only regenerate the lettering in a program; optional.
    LETTERING = {
        "version": 1,
        "threads": [{"id": "t1", "name": "Black", "color": "#000000", "brand": "", "code": ""}],
        "objects": [
            {
                "id": "o1",
                "thread": "t1",
                "paths": [],
                "stitch": {"type": "satin"},
                "text": {
                    "group": "g1",
                    "content": "AB",
                    "font": "block",
                    "size": 10,
                    "letter": 1,
                    "glyph": "A",
                    "nova": {
                        "ends": "near",
                        "link": "trim",
                        "manual": {"1": {"char": "A", "start": {"piece": 0, "t": 0}, "end": {"piece": 2, "t": 1}}},
                        "split": True,
                    },
                },
            }
        ],
        "nova": {"schemaVersion": 1},
    }

    @unittest.skipUnless(HAS_STANDARD_SCHEMA, "schema/nsd.schema.json not in the repository yet (RD1)")
    def test_lettering_fields(self):
        import copy
        import json

        target = self.root / "examples/minimal.nsd"

        def check(doc):
            target.write_text(json.dumps(doc) + "\n", encoding="utf-8")
            return self.run_validator()

        code, err = check(self.LETTERING)
        self.assertEqual(code, 0, err)
        # every field is optional: a lettering without them stays valid
        bare = copy.deepcopy(self.LETTERING)
        for k in ("letter", "glyph", "nova"):
            del bare["objects"][0]["text"][k]
        code, err = check(bare)
        self.assertEqual(code, 0, err)
        # link may be left out: the font or the program decides
        no_link = copy.deepcopy(self.LETTERING)
        del no_link["objects"][0]["text"]["nova"]["link"]
        code, err = check(no_link)
        self.assertEqual(code, 0, err)
        # manual: start and end each optional, at least one of them; the missing one is the default
        for ends in ({"start": {"piece": 0, "t": 0.5}}, {"end": {"piece": 1, "t": 1}}, {"start": {"piece": 0, "t": 0}, "end": {"piece": 2, "t": 1}}):
            with self.subTest(manual=ends):
                doc = copy.deepcopy(self.LETTERING)
                doc["objects"][0]["text"]["nova"]["manual"] = {"1": {"char": "A", **ends}}
                code, err = check(doc)
                self.assertEqual(code, 0, err)

        # the distance between the letters, the lettering's own length for a trim, and that length at rest
        for more in ({"letterGap": 0}, {"letterGap": 1.2}, {"trimOver": 5}, {"trimOver": 5, "trimOverRests": True}):
            with self.subTest(nova=more):
                doc = copy.deepcopy(self.LETTERING)
                doc["objects"][0]["text"]["nova"].update(more)
                code, err = check(doc)
                self.assertEqual(code, 0, err)

        text = "$.objects[0].text"
        cases = [
            ("nova.letterGap", -1, f"{text}.nova.letterGap"),
            ("nova.trimOver", -0.5, f"{text}.nova.trimOver"),
            ("nova.trimOver", "5", f"{text}.nova.trimOver"),
            ("nova.trimOverRests", 1, f"{text}.nova.trimOverRests"),
            ("letter", 0, f"{text}.letter"),
            ("letter", -1, f"{text}.letter"),
            ("letter", 1.5, f"{text}.letter"),
            ("glyph", 3, f"{text}.glyph"),
            ("nova.ends", "middle", f"{text}.nova.ends"),
            ("nova.link", "stop", f"{text}.nova.link"),
            ("nova.split", "yes", f"{text}.nova.split"),
            ("nova.manual", {"first": {"char": "A", "start": {"piece": 0, "t": 0}, "end": {"piece": 0, "t": 1}}}, f"{text}.nova.manual"),
            ("nova.manual", {"0": {"char": "A", "start": {"piece": 0, "t": 1.5}, "end": {"piece": 0, "t": 1}}}, f"{text}.nova.manual.0.start.t"),
            ("nova.manual", {"0": {"char": "A", "start": {"piece": -1, "t": 0}, "end": {"piece": 0, "t": 1}}}, f"{text}.nova.manual.0.start.piece"),
            ("nova.manual", {"1": {"char": "A"}}, f"{text}.nova.manual.1"),
            ("nova.manual", {"1": {"char": "A", "start": {"piece": 0, "t": 2}}}, f"{text}.nova.manual.1.start.t"),
            ("nova.manual", {"1": {"char": "A", "end": {"piece": -1, "t": 0}}}, f"{text}.nova.manual.1.end.piece"),
            ("nova.manual", {"1": {"start": {"piece": 0, "t": 0}}}, f"{text}.nova.manual.1"),
        ]
        for field, value, path in cases:
            with self.subTest(field=field, value=value):
                doc = copy.deepcopy(self.LETTERING)
                where = doc["objects"][0]["text"]
                *parents, last = field.split(".")
                for p in parents:
                    where = where[p]
                where[last] = value
                code, err = check(doc)
                self.assertEqual(code, 1, f"{field} = {value!r} must be refused")
                self.assertIn("examples/minimal.nsd", err)
                self.assertIn(path, err)

    # «Dividi e dirigi» (RD8, decision of 06/12): the group's underlay order
    SPLIT = {
        "version": 1,
        "threads": [{"id": "t1", "name": "Black", "color": "#000000", "brand": "", "code": ""}],
        "objects": [],
        "nova": {
            "schemaVersion": 1,
            "splitGroups": [
                {
                    "id": "g1",
                    "source": {"id": "o1", "thread": "t1", "paths": []},
                    "cuts": [],
                    "rungs": [],
                    "start": None,
                    "end": None,
                    "stitch": {},
                    "pieceIds": [],
                    "linkIds": [],
                }
            ],
        },
    }

    @unittest.skipUnless(HAS_STANDARD_SCHEMA, "schema/nsd.schema.json not in the repository yet (RD1)")
    def test_split_group_underlay(self):
        import copy
        import json

        target = self.root / "examples/minimal.nsd"

        def check(underlay):
            doc = copy.deepcopy(self.SPLIT)
            if underlay is not None:
                doc["nova"]["splitGroups"][0]["underlay"] = underlay
            target.write_text(json.dumps(doc) + "\n", encoding="utf-8")
            return self.run_validator()

        for value in (None, "perPart", "first"):
            with self.subTest(underlay=value):
                code, err = check(value)
                self.assertEqual(code, 0, err)
        for value in ("last", "", 1, True):
            with self.subTest(underlay=value):
                code, err = check(value)
                self.assertEqual(code, 1, f"underlay = {value!r} must be refused")
                self.assertIn("examples/minimal.nsd", err)
                self.assertIn("$.nova.splitGroups[0].underlay", err)

    # Satin corner styles (contract rev 2180-2186).
    def test_satin_corners(self):
        import copy
        import json

        target = self.root / "examples/minimal.nsd"
        design = json.loads((ROOT / "examples" / "minimal.nsd").read_text(encoding="utf-8"))
        satin = copy.deepcopy(design["objects"][0])
        satin["stitch"] = {"type": "satin", "width": 2}
        satin["paths"] = [{"closed": False, "nodes": [{"p": [10, 10]}, {"p": [30, 10]}, {"p": [30, 30]}]}]

        def check(style=None, corner=None):
            doc = copy.deepcopy(design)
            obj = copy.deepcopy(satin)
            if style is not None:
                obj["stitch"]["cornerStyle"] = style
            if corner is not None:
                obj["paths"][0]["nodes"][1]["corner"] = corner
            doc["objects"] = [obj]
            target.write_text(json.dumps(doc) + "\n", encoding="utf-8")
            return self.run_validator()

        valid = [("missing: a file from before the field", None, None)]
        valid += [(f"cornerStyle {v}", v, None) for v in ("normal", "mitred", "capped", "overlap")]
        valid += [(f"node corner {v}", "normal", v) for v in ("mitred", "capped", "overlap", "free")]
        for what, style, corner in valid:
            with self.subTest(valid=what):
                code, err = check(style, corner)
                self.assertEqual(code, 0, err)
        for what, style, corner, where in (
            ("cornerStyle free: only per node", "free", None, "$.objects[0].stitch"),
            ("cornerStyle round", "round", None, "$.objects[0].stitch"),
            ("node corner round", "normal", "round", "$.objects[0].paths[0].nodes[1]"),
            ("node corner a number", "normal", 1, "$.objects[0].paths[0].nodes[1]"),
        ):
            with self.subTest(refused=what):
                code, err = check(style, corner)
                self.assertEqual(code, 1, f"{what} must be refused")
                self.assertIn(where, err)

    # The group's contour underlay, by id (contract rev 2150, 2151).
    @unittest.skipUnless(HAS_STANDARD_SCHEMA, "schema/nsd.schema.json not in the repository yet (RD1)")
    def test_split_group_contour_underlay_id(self):
        import copy
        import json

        target = self.root / "examples/minimal.nsd"

        def check(value, present=True):
            doc = copy.deepcopy(self.SPLIT)
            if present:
                doc["nova"]["splitGroups"][0]["contourUnderlayId"] = value
            target.write_text(json.dumps(doc) + "\n", encoding="utf-8")
            return self.run_validator()

        for what, value, present in (("missing: as before", None, False), ("an object id", "o7", True), ("an id no object has: valid, the program ignores it", "gone", True)):
            with self.subTest(valid=what):
                code, err = check(value, present)
                self.assertEqual(code, 0, err)
        for value in ("", 7, None, ["o7"]):
            with self.subTest(refused=value):
                code, err = check(value)
                self.assertEqual(code, 1, f"contourUnderlayId = {value!r} must be refused")
                self.assertIn("$.nova.splitGroups[0].contourUnderlayId", err)

    # All the contour underlays of a group (contract rev 2187-2188).
    @unittest.skipUnless(HAS_STANDARD_SCHEMA, "schema/nsd.schema.json not in the repository yet (RD1)")
    def test_split_group_contour_underlay_ids(self):
        import copy
        import json

        target = self.root / "examples/minimal.nsd"

        def check(fields):
            doc = copy.deepcopy(self.SPLIT)
            doc["nova"]["splitGroups"][0].update(fields)
            target.write_text(json.dumps(doc) + "\n", encoding="utf-8")
            return self.run_validator()

        for what, fields in (
            ("missing", {}),
            ("one id, also in linkIds", {"contourUnderlayIds": ["u1"], "linkIds": ["u1"]}),
            ("several ids", {"contourUnderlayIds": ["u1", "u2"], "linkIds": ["u1", "u2"]}),
            ("with the old field, equal to the first", {"contourUnderlayId": "u1", "contourUnderlayIds": ["u1", "u2"]}),
        ):
            with self.subTest(valid=what):
                code, err = check(fields)
                self.assertEqual(code, 0, err)
        for what, value in (("empty list", []), ("repeated id", ["u1", "u1"]), ("empty string", [""]), ("not a list", "u1")):
            with self.subTest(refused=what):
                code, err = check({"contourUnderlayIds": value})
                self.assertEqual(code, 1, f"{what} must be refused")
                self.assertIn("$.nova.splitGroups[0].contourUnderlayIds", err)

    # A running passage along a line (contract rev 2185-2186).
    def test_object_along(self):
        import copy
        import json

        target = self.root / "examples/minimal.nsd"
        design = json.loads((ROOT / "examples" / "minimal.nsd").read_text(encoding="utf-8"))
        run = copy.deepcopy(design["objects"][0])
        run["stitch"] = {"type": "running"}

        def check(along):
            doc = copy.deepcopy(design)
            obj = copy.deepcopy(run)
            if along is not None:
                obj["along"] = along
            doc["objects"] = [obj]
            target.write_text(json.dumps(doc) + "\n", encoding="utf-8")
            return self.run_validator()

        for what, along in (
            ("missing", None),
            ("from A to B", {"line": "o9", "from": [1, 2], "to": [5, 2]}),
            ("backward on a closed line", {"line": "o9", "from": [1, 2], "to": [5, 2], "backward": True}),
            ("a line no object has: valid, ignored by readers", {"line": "gone", "from": [0, 0], "to": [1, 0]}),
        ):
            with self.subTest(valid=what):
                code, err = check(along)
                self.assertEqual(code, 0, err)
        for what, along in (
            ("without line", {"from": [0, 0], "to": [1, 0]}),
            ("without to", {"line": "o9", "from": [0, 0]}),
            ("a point with three numbers", {"line": "o9", "from": [0, 0, 0], "to": [1, 0]}),
            ("backward not a boolean", {"line": "o9", "from": [0, 0], "to": [1, 0], "backward": "yes"}),
        ):
            with self.subTest(refused=what):
                code, err = check(along)
                self.assertEqual(code, 1, f"{what} must be refused")
                self.assertIn("$.objects[0]", err)

    # Connection thresholds (decision of 07/12, contract rev 1891 of NOVAstitch
    # Designer): machine.sewThrough 3 mm, machine.trimDistance 10 mm by default.
    # The family of a variety preset (module q, 23/12).
    @unittest.skipUnless(HAS_STANDARD_SCHEMA, "schema/nsd.schema.json not in the repository yet (RD1)")
    def test_variety_family(self):
        import copy
        import json

        target = self.root / "examples/minimal.nsd"
        base = json.loads((ROOT / "examples" / "presets.nsd").read_text(encoding="utf-8"))
        at = next(i for i, p in enumerate(base["presets"]) if p["type"] == "variety")

        def check(family):
            doc = copy.deepcopy(base)
            doc["presets"][at].pop("family", None)
            if family is not None:
                doc["presets"][at]["family"] = family
            target.write_text(json.dumps(doc) + "\n", encoding="utf-8")
            return self.run_validator()

        for what, family in (("missing", None), ("known", "geometric"), ("unknown to this reader", "sparkle")):
            with self.subTest(valid=what):
                code, err = check(family)
                self.assertEqual(code, 0, err)
        for what, family in (("a number", 3), ("empty", ""), ("a list", ["plain"])):
            with self.subTest(refused=what):
                code, err = check(family)
                self.assertEqual(code, 1, f"{what} must be refused")

    @unittest.skipUnless(HAS_STANDARD_SCHEMA, "schema/nsd.schema.json not in the repository yet (RD1)")
    def test_connection_thresholds(self):
        import json

        core = json.loads((ROOT / "schema" / "core.schema.json").read_text(encoding="utf-8"))
        machine = core["$defs"]["MachineSettings"]
        self.assertEqual(machine["properties"]["sewThrough"]["type"], "number")
        self.assertEqual(machine["properties"]["sewThrough"]["default"], 3.0)
        self.assertEqual(machine["properties"]["trimDistance"]["default"], 10.0)
        defaults = core["properties"]["machine"]["default"]
        self.assertEqual((defaults["sewThrough"], defaults["trimDistance"]), (3.0, 10.0))

        target = self.root / "examples/minimal.nsd"
        doc = {"version": 1, "threads": [], "objects": [], "nova": {"schemaVersion": 1}}
        for machine_value, valid in (({}, True), ({"sewThrough": 2.5, "trimDistance": 10}, True), ({"sewThrough": "3"}, False)):
            with self.subTest(machine=machine_value):
                target.write_text(json.dumps({**doc, "machine": machine_value}) + "\n", encoding="utf-8")
                code, err = self.run_validator()
                self.assertEqual(code, 0 if valid else 1, err)
                if not valid:
                    self.assertIn("$.machine.sewThrough", err)
    # The jump without a trim between shapes (NOVAstitch Designer contract rev 1906/1907):
    # two machine settings, both off (0) unless set.
    def test_jump_without_trim(self):
        import json

        core = json.loads((ROOT / "schema" / "core.schema.json").read_text(encoding="utf-8"))
        machine = core["$defs"]["MachineSettings"]
        for name in ("jumpUpTo", "jumpLockOver"):
            with self.subTest(field=name):
                self.assertIn(name, machine["properties"])
                self.assertEqual(machine["properties"][name]["type"], "number")
                self.assertIn("0", machine["properties"][name]["description"])  # 0 = off, not written
                self.assertNotIn(name, machine.get("required", []))

        target = self.root / "examples/minimal.nsd"
        doc = {"version": 1, "threads": [], "objects": [], "nova": {"schemaVersion": 1}}
        for machine_value, valid in (({}, True), ({"jumpUpTo": 6, "jumpLockOver": 2.5}, True), ({"jumpUpTo": "6"}, False)):
            with self.subTest(machine=machine_value):
                target.write_text(json.dumps({**doc, "machine": machine_value}) + "\n", encoding="utf-8")
                code, err = self.run_validator()
                self.assertEqual(code, 0 if valid else 1, err)
                if not valid:
                    self.assertIn("$.machine.jumpUpTo", err)

    # The satin sewn in stretches (NOVAstitch Designer contract rev 1908-1911): a visit is an
    # object with span (the stretch of the column) and visitOf (the satin it is a visit of).
    def test_satin_stretches(self):
        import json

        core = json.loads((ROOT / "schema" / "core.schema.json").read_text(encoding="utf-8"))
        obj = core["$defs"]["Object"]
        self.assertIn("span", obj["properties"])
        self.assertIn("visitOf", obj["properties"])
        self.assertNotIn("span", obj.get("required", []))
        self.assertNotIn("visitOf", obj.get("required", []))
        self.assertEqual(core["$defs"]["Span"]["required"], ["from", "to"])
        self.assertEqual(core["$defs"]["Span"]["properties"]["sparse"]["type"], "boolean")  # rev 2085/2093, optional
        self.assertEqual([v["const"] for v in core["$defs"]["SpanUnderlay"]["oneOf"]], ["own", "none", "column"])  # rev 2070

        target = self.root / "examples/minimal.nsd"
        visit = {"id": "o1-v1", "name": "A", "thread": "t1", "visible": True, "locked": False, "trimAfter": False,
                 "stopAfter": False, "paths": [], "stitch": {"type": "satin"}, "visitOf": "o1"}
        doc = {"version": 1, "threads": [{"id": "t1", "name": "Black", "color": "#000000", "brand": "", "code": ""}],
               "nova": {"schemaVersion": 1}}
        cases = [
            ("a visit with its stretch", {"span": {"from": [0, 0], "to": [5, 0], "underlay": "none"}}, True, None),
            ("a stretch with the underlay left out (own)", {"span": {"from": [0, 0], "to": [5, 0]}}, True, None),
            ("the first visit sews the whole column's underlay (rev 2070)", {"span": {"from": [0, 0], "to": [5, 0], "underlay": "column"}}, True, None),
            ("no span: the whole column", {"visitOf": None}, True, None),
            ("a sparse passage over the column, not a visit (rev 2085/2093)", {"visitOf": None, "span": {"from": [0, 0], "to": [5, 0], "sparse": True}}, True, None),
            ("sparse off", {"span": {"from": [0, 0], "to": [5, 0], "sparse": False}}, True, None),
            ("sparse not a boolean", {"span": {"from": [0, 0], "to": [5, 0], "sparse": "yes"}}, False, "$.objects[0].span"),
            ("an unknown underlay", {"span": {"from": [0, 0], "to": [5, 0], "underlay": "half"}}, False, "$.objects[0].span"),
            ("a stretch without its end", {"span": {"from": [0, 0]}}, False, "$.objects[0].span"),
            ("a point with three numbers", {"span": {"from": [0, 0, 0], "to": [5, 0]}}, False, "$.objects[0].span"),
            ("visitOf not a string", {"visitOf": 3}, False, "$.objects[0].visitOf"),
            ("a pair over the stretch before, two into the piece at the other end (rev 2646)", {"span": {"from": [0, 0], "to": [5, 0], "fromPairs": 1, "toPairs": 2}}, True, None),
            ("a pair less", {"span": {"from": [0, 0], "to": [5, 0], "toPairs": -1}}, False, "$.objects[0].span"),
            ("the places on a closed column", {"span": {"from": [0, 0], "to": [5, 0], "fromAt": 0.7, "toAt": 1}}, True, None),
            ("a place beyond the column", {"span": {"from": [0, 0], "to": [5, 0], "fromAt": 0.7, "toAt": 1.3}}, False, "$.objects[0].span"),
            ("half a pair", {"span": {"from": [0, 0], "to": [5, 0], "fromPairs": 0.5}}, False, "$.objects[0].span"),
        ]
        for what, changes, valid, where in cases:
            with self.subTest(case=what):
                o = {**visit, **changes}
                o = {k: v for k, v in o.items() if v is not None}
                target.write_text(json.dumps({**doc, "objects": [o]}) + "\n", encoding="utf-8")
                code, err = self.run_validator()
                self.assertEqual(code, 0 if valid else 1, f"{what}: {err}")
                if where:
                    self.assertIn(where, err)

    # Preset files and the licence of a document (SPEC §14, §15; contract rev 2107-2109).
    def test_presets_and_licence(self):
        import copy
        import json

        target = self.root / "examples/minimal.nsd"
        base = json.loads((ROOT / "examples" / "presets.nsd").read_text(encoding="utf-8"))

        def check(doc):
            target.write_text(json.dumps(doc) + "\n", encoding="utf-8")
            return self.run_validator()

        def edit(fn):
            doc = copy.deepcopy(base)
            fn(doc)
            return doc

        design = json.loads((ROOT / "examples" / "minimal.nsd").read_text(encoding="utf-8"))
        valid = [
            ("the example", base),
            ("a design with no content field, as before", design),
            ("a design with content design and a licence", {**design, "content": "design", "license": {"spdx": "CC-BY-4.0"}, "author": "NOVAstitch Designer authors", "year": 2026}),
            ("a proprietary licence, text only", {**design, "license": {"text": "All rights reserved. Use only for the customer's own garments."}}),
            ("a preset of another program", edit(lambda d: d["presets"].append({"type": "com.example.sequins", "id": "x-1", "rev": 0, "name": "Paillettes 5 mm", "data": {"size": 5}}))),
            ("one preset only, no licence anywhere", edit(lambda d: (d.pop("license"), d.__setitem__("presets", d["presets"][:1])))),
            ("a fabric preset with the base only", edit(lambda d: d["presets"].__setitem__(4, {**d["presets"][4], "data": {"base": "knit"}}))),
            ("a design that records its fabric preset", {**design, "fabric": "cap", "nova": {**design["nova"], "fabricPreset": {"id": "org.example.presets.cap-structured", "rev": 1}}}),
            ("an object that comes from a stitch preset", {**design, "objects": [{**design["objects"][0], "nova": {"stitchPreset": {"id": "org.example.presets.tatami-soft", "rev": 2}, "edited": ["stitch.rowSpacing"]}}]}),
            ("a carving as a variety", edit(lambda d: d["presets"][5].__setitem__("data", {"type": "fill", "carve": "waves", "carveSize": 9}))),
            ("a random variety", edit(lambda d: d["presets"][5].__setitem__("data", {"type": "fill", "lengthRange": [3, 4], "offsetRange": [0, 1]}))),
            ("a satin variety", edit(lambda d: d["presets"][5].__setitem__("data", {"type": "satin", "splitLengthPattern": [4, 2]}))),
            ("a design with a rounded hoop and the presets it refers to", {**design, "hoop": base["presets"][6]["data"], "presets": base["presets"][5:7], "objects": [{**design["objects"][0], "nova": {"varietyPreset": {"id": "org.example.presets.brickwork", "rev": 1}}}], "nova": {**design["nova"], "hoopRef": {"id": "org.example.presets.hoop-rounded", "name": "Rounded hoop 200 × 140", "rev": 1}}}),
        ]
        for what, doc in valid:
            with self.subTest(valid=what):
                code, err = check(doc)
                self.assertEqual(code, 0, f"{what}: {err}")

        refused = [
            ("content presets without presets", edit(lambda d: d.pop("presets")), "$"),
            ("an empty list of presets", edit(lambda d: d.__setitem__("presets", [])), "$.presets"),
            ("content font without a font", edit(lambda d: d.__setitem__("content", "font")), "$"),
            ("a preset without id", edit(lambda d: d["presets"][0].pop("id")), "$.presets[0]"),
            ("a preset without rev", edit(lambda d: d["presets"][0].pop("rev")), "$.presets[0]"),
            ("a preset without data", edit(lambda d: d["presets"][0].pop("data")), "$.presets[0]"),
            ("a negative rev", edit(lambda d: d["presets"][0].__setitem__("rev", -1)), "$.presets[0].rev"),
            ("a plain type the specification does not have", edit(lambda d: d["presets"][0].__setitem__("type", "machine")), "$.presets[0].type"),
            ("a stitch preset with a wrong parameter", edit(lambda d: d["presets"][0]["data"].__setitem__("rowSpacing", "0.45")), "$.presets[0].data"),
            ("a stitch preset without the stitch type", edit(lambda d: d["presets"][0]["data"].pop("type")), "$.presets[0].data"),
            ("an optimizer preset with a wrong value", edit(lambda d: d["presets"][2]["data"].__setitem__("optimizeRuns", "no")), "$.presets[2].data"),
            ("a hoop preset without width", edit(lambda d: d["presets"][3]["data"].pop("width")), "$.presets[3].data"),
            ("a fabric preset without base", edit(lambda d: d["presets"][4]["data"].pop("base")), "$.presets[4].data"),
            ("a fabric that does not exist", edit(lambda d: d["presets"][4]["data"].__setitem__("base", "wool")), "$.presets[4].data"),
            ("a fabric overlap without the cap value", edit(lambda d: d["presets"][4]["data"]["overlap"].pop("cap")), "$.presets[4].data"),
            ("a fabric preset with a wrong satin parameter", edit(lambda d: d["presets"][4]["data"]["satin"].__setitem__("pullComp", "0")), "$.presets[4].data"),
            ("an unknown stabiliser", edit(lambda d: d["presets"][4]["data"]["stabilizer"].__setitem__("type", "glue")), "$.presets[4].data"),
            ("an unknown topping", edit(lambda d: d["presets"][4]["data"].__setitem__("topping", "film")), "$.presets[4].data"),
            ("an empty licence", edit(lambda d: d.__setitem__("license", {})), "$.license"),
            ("a preset's empty licence", edit(lambda d: d["presets"][1].__setitem__("license", {"url": "https://example.org"})), "$.presets[1].license"),
            ("a year in words", edit(lambda d: d.__setitem__("year", "2026")), "$.year"),
            ("an empty author", edit(lambda d: d.__setitem__("author", "")), "$.author"),
            ("a stitch preset reference without rev", {**design, "objects": [{**design["objects"][0], "nova": {"stitchPreset": {"id": "p"}}}]}, "$.objects[0].nova.stitchPreset"),
            ("a preset file with objects", edit(lambda d: d.__setitem__("objects", design["objects"])), "$.objects"),
            ("a negative corner radius", edit(lambda d: d["presets"][6]["data"].__setitem__("cornerRadius", -1)), "$.presets[6].data"),
            ("a rounded hoop as another shape", edit(lambda d: d["presets"][6]["data"].__setitem__("shape", "rounded")), "$.presets[6].data"),
            ("an unknown kind of hoop", edit(lambda d: d["presets"][7]["data"].__setitem__("kind", "hat")), "$.presets[7].data"),
            ("a variety of another stitch", edit(lambda d: d["presets"][5]["data"].__setitem__("type", "running")), "$.presets[5].data"),
            ("a variety that says nothing", edit(lambda d: d["presets"][5].__setitem__("data", {"type": "fill", "maxStitchLength": 4})), "$.presets[5].data"),
            ("a variety with carve none", edit(lambda d: d["presets"][5].__setitem__("data", {"type": "fill", "carve": "none"})), "$.presets[5].data"),
            ("a variety with a carving and a sequence", edit(lambda d: d["presets"][5]["data"].__setitem__("carve", "waves")), "$.presets[5].data"),
            ("a variety with a sequence and a range of shifts", edit(lambda d: d["presets"][5]["data"].__setitem__("offsetRange", [0, 1])), "$.presets[5].data"),
            ("a thread chart without threads", edit(lambda d: d["presets"][8]["data"].__setitem__("threads", [])), "$.presets[8].data"),
            ("a thread chart without its maker", edit(lambda d: d["presets"][8]["data"].pop("brand")), "$.presets[8].data"),
            ("a chart's thread without a colour", edit(lambda d: d["presets"][8]["data"]["threads"][0].pop("color")), "$.presets[8].data"),
            ("a chart's colour that is not #rrggbb", edit(lambda d: d["presets"][8]["data"]["threads"][0].__setitem__("color", "red")), "$.presets[8].data"),
            ("a chart's code as a number", edit(lambda d: d["presets"][8]["data"]["threads"][0].__setitem__("code", 10)), "$.presets[8].data"),
            ("a variety reference without rev", {**design, "objects": [{**design["objects"][0], "nova": {"varietyPreset": {"id": "p"}}}]}, "$.objects[0].nova.varietyPreset"),
        ]
        for what, doc, where in refused:
            with self.subTest(refused=what):
                code, err = check(doc)
                self.assertEqual(code, 1, f"{what} must be refused")
                self.assertIn(where, err)

    # The path optimizer (module r of NOVAstitch Designer, contract rev 1888):
    # the current settings (nova.optimizer) and what was optimized (nova.optimizations).
    OPTIMIZED = {
        "version": 1,
        "threads": [{"id": "t1", "name": "Black", "color": "#000000", "brand": "", "code": ""}],
        "objects": [],
        "nova": {
            "schemaVersion": 1,
            "optimizer": {
                "preset": {"id": "novastitch.r", "rev": 2},
                "hiddenRuns": True,
                "runLength": 2.5,
                "fillMargin": 1,
                "manualSE": "ask",
                "afterEdit": "ask",
                "colorOrder": "keep",
            },
            "optimizations": [
                {
                    "id": "opt1",
                    "level": "group",
                    "objectIds": ["o1", "o2"],
                    "group": "g1",
                    "algorithm": "r/1",
                    "params": {
                        "hiddenRuns": True,
                        "runLength": 2.5,
                        "fillMargin": 1,
                        "coverMinWidth": 1.5,
                        "manualSE": "ask",
                        "afterEdit": "ask",
                        "colorOrder": "keep",
                    },
                    "status": "optimized",
                    "dontAsk": False,
                    "text": {"fillEnds": [{"letter": 1, "piece": 0, "start": 0.25, "end": 0.75}, {"letter": 3, "piece": 1, "start": 0}]},
                }
            ],
        },
    }

    # «De-ottimizza» (NOVAstitch Designer contract rev 1911): the user's sequence before the
    # optimization, kept in the file; the scopes group, selection, color (with its thread), design.
    ORIGINAL = {"id": "o1", "name": "A", "thread": "t1", "visible": True, "locked": False, "trimAfter": False,
                "stopAfter": False, "paths": [], "stitch": {"type": "satin"}, "start": [0, 0], "end": [10, 0]}

    @unittest.skipUnless(HAS_STANDARD_SCHEMA, "schema/nsd.schema.json not in the repository yet (RD1)")
    def test_deoptimize(self):
        import copy
        import json

        target = self.root / "examples/minimal.nsd"
        base = copy.deepcopy(self.OPTIMIZED["nova"]["optimizations"][0])
        del base["text"]
        base["objectIds"] = ["o1-v1", "o1-rp1", "o1-v2"]
        base["before"] = {"objects": [self.ORIGINAL]}

        def check(**changes):
            opt = copy.deepcopy(base)
            for k, v in changes.items():
                if v is None:
                    del opt[k]
                else:
                    opt[k] = v
            doc = copy.deepcopy(self.OPTIMIZED)
            doc["nova"]["optimizations"] = [opt]
            target.write_text(json.dumps(doc) + "\n", encoding="utf-8")
            return self.run_validator()

        nova = json.loads((ROOT / "schema" / "nsd.schema.json").read_text(encoding="utf-8"))
        optimization = nova["$defs"]["Optimization"]
        self.assertEqual(optimization["properties"]["level"]["enum"], ["group", "selection", "color", "design"])
        self.assertIn("before", optimization["properties"])
        self.assertIn("thread", optimization["properties"])

        o = "$.nova.optimizations[0]"
        valid = [
            ("a group with the objects before", {}),
            ("a selection", {"level": "selection", "group": None}),
            ("a color, with its thread", {"level": "color", "thread": "t1", "group": None}),
            ("the whole design", {"level": "design", "group": None}),
            ("a lettering without before (made again from its text)", {"before": None, "text": {"fillEnds": []}}),
            ("nothing in scope before (all optional fields of an object kept as they are)", {"before": {"objects": []}}),
            ("no before, not a lettering: valid, De-optimize only puts the columns back together (rev 2026-2029)", {"before": None}),
            ("the whole design, without before", {"level": "design", "group": None, "before": None}),
        ]
        for what, changes in valid:
            with self.subTest(valid=what):
                code, err = check(**changes)
                self.assertEqual(code, 0, f"{what}: {err}")
        refused = [
            ("a color without its thread", {"level": "color"}, o),
            ("an unknown scope", {"level": "everything"}, f"{o}.level"),
            ("before without objects", {"before": {}}, f"{o}.before"),
            ("before.objects not a list", {"before": {"objects": self.ORIGINAL}}, f"{o}.before.objects"),
            ("an object in before without its id", {"before": {"objects": [{k: v for k, v in self.ORIGINAL.items() if k != "id"}]}}, f"{o}.before.objects[0]"),
            ("a thread not a string", {"level": "color", "thread": 1}, f"{o}.thread"),
        ]
        for what, changes, where in refused:
            with self.subTest(refused=what):
                code, err = check(**changes)
                self.assertEqual(code, 1, f"{what} must be refused")
                self.assertIn(where, err)

    # The optimizer's thresholds (contract rev 1912, approved 08/12): the values used, in the
    # optimization done, and the current ones, in nova.optimizer; all editable by the user (rev 1880).
    THRESHOLDS = {"overMax": 1.0, "sightMax": 3.0, "touch": 0.9, "nodeTol": 0.01}

    @unittest.skipUnless(HAS_STANDARD_SCHEMA, "schema/nsd.schema.json not in the repository yet (RD1)")
    def test_optimizer_thresholds(self):
        import copy
        import json

        nova = json.loads((ROOT / "schema" / "nsd.schema.json").read_text(encoding="utf-8"))
        thresholds = nova["$defs"]["Thresholds"]
        self.assertEqual(thresholds["required"], ["overMax", "sightMax", "touch", "nodeTol"])
        for name in thresholds["required"]:
            self.assertEqual((thresholds["properties"][name]["type"], thresholds["properties"][name]["minimum"]), ("number", 0))
        self.assertNotIn("thresholds", nova["$defs"]["Optimization"]["required"])

        target = self.root / "examples/minimal.nsd"

        def check(optimizer=None, optimization=None):
            doc = copy.deepcopy(self.OPTIMIZED)
            if optimizer is not None:
                doc["nova"]["optimizer"]["thresholds"] = optimizer
            if optimization is not None:
                doc["nova"]["optimizations"][0]["thresholds"] = optimization
            target.write_text(json.dumps(doc) + "\n", encoding="utf-8")
            return self.run_validator()

        code, err = check(self.THRESHOLDS, self.THRESHOLDS)
        self.assertEqual(code, 0, err)
        code, err = check(self.THRESHOLDS | {"overMax": 0})
        self.assertEqual(code, 0, err)
        o = "$.nova.optimizations[0].thresholds"
        z = "$.nova.optimizer.thresholds"
        refused = [
            ("a negative value", None, self.THRESHOLDS | {"overMax": -1}, f"{o}.overMax"),
            ("a value as text", None, self.THRESHOLDS | {"sightMax": "3"}, f"{o}.sightMax"),
            ("one missing", None, {k: v for k, v in self.THRESHOLDS.items() if k != "touch"}, o),
            ("one missing in the current settings", {k: v for k, v in self.THRESHOLDS.items() if k != "nodeTol"}, None, z),
            ("a negative current value", self.THRESHOLDS | {"nodeTol": -0.01}, None, f"{z}.nodeTol"),
        ]
        for what, optimizer, optimization, where in refused:
            with self.subTest(refused=what):
                code, err = check(optimizer, optimization)
                self.assertEqual(code, 1, f"{what} must be refused")
                self.assertIn(where, err)

    # The fabric an optimization was made for (contract rev 2222, 2225).
    # Ruler guides (contract rev 2359).
    @unittest.skipUnless(HAS_STANDARD_SCHEMA, "schema/nsd.schema.json not in the repository yet (RD1)")
    def test_sewn_for_and_font_yarn(self):
        # SPEC §6.4 objects[].nova.sewnFor; §16 a font's threads with nova.yarn
        import copy
        import json

        import density

        design = json.loads((ROOT / "examples" / "yarn.nsd").read_text(encoding="utf-8"))
        font = json.loads((ROOT / "examples" / "font.nsd").read_text(encoding="utf-8"))
        target = self.root / "examples/minimal.nsd"

        o75 = {"nova": {"sewnFor": {"weight": 75}}}
        self.assertEqual(density.thread_factor({"weight": 75}, design, o75), 1.0)
        self.assertEqual(density.thread_factor({"weight": 60}, design, o75), 1.0)  # the ratio, kept at 1
        self.assertEqual(density.thread_factor({"weight": 40}, design, o75), 1.0)
        self.assertEqual(density.thread_factor({"weight": 30}, design, o75), 1.25)  # thicker than 40: its own factor
        self.assertEqual(density.thread_factor({"weight": 12}, design, o75), 2.0)
        self.assertAlmostEqual(density.thread_factor({"nova": {"yarn": {"id": "serafil", "densityScale": 0.467}}}, design, o75), 0.934)
        self.assertAlmostEqual(density.thread_factor({"weight": 75}, design, {"nova": {"sewnFor": {"weight": 60}}}), 0.5 / 0.875)
        y = {"nova": {"sewnFor": {"weight": 75, "yarn": {"id": "a", "densityScale": 0.4}}}}
        self.assertAlmostEqual(density.thread_factor({"weight": 75}, design, y), 1.0)  # 0.5 / 0.4, kept at 1
        self.assertAlmostEqual(density.thread_factor({"nova": {"yarn": {"id": "b", "densityScale": 0.3}}}, design, y), 0.75)
        self.assertEqual(density.thread_factor({"weight": 75}, design, {}), 0.5)  # missing: as today

        def check(doc):
            target.write_text(json.dumps(doc) + "\n", encoding="utf-8")
            return self.run_validator()

        def sewn(value):
            doc = copy.deepcopy(design)
            doc["objects"][-1]["nova"]["sewnFor"] = value
            return doc

        def font_yarn(value):
            doc = copy.deepcopy(font)
            doc["font"]["threads"][0]["nova"]["yarn"] = value
            return doc

        for what, doc in (
            ("the yarn example", design),
            ("sewnFor with weight only", sewn({"weight": 75})),
            ("the font example, a thread with yarn", font),
            ("a font thread with kind", edit_font_kind := copy.deepcopy(font)),
        ):
            if what == "a font thread with kind":
                doc["font"]["threads"][0]["nova"]["kind"] = "metallic"
            with self.subTest(valid=what):
                code, err = check(doc)
                self.assertEqual(code, 0, err)
        for what, doc, word in (
            ("sewnFor without weight", sewn({"yarn": {"id": "a", "densityScale": 0.4}}), "sewnFor"),
            ("sewnFor weight as text", sewn({"weight": "75"}), "weight"),
            ("sewnFor with a yarn without densityScale", sewn({"weight": 75, "yarn": {"id": "a"}}), "yarn"),
            ("a font thread with a yarn over 4", font_yarn({"id": "a", "densityScale": 5}), "yarn"),
            ("a font thread with a yarn without id", font_yarn({"densityScale": 1}), "yarn"),
            ("a font thread with an unknown kind", (lambda d: (d["font"]["threads"][0]["nova"].__setitem__("kind", "glow"), d)[1])(copy.deepcopy(font)), "kind"),
        ):
            with self.subTest(refused=what):
                code, err = check(doc)
                self.assertEqual(code, 1, f"{what} must be refused")
                self.assertIn(word, err)

    @unittest.skipUnless(HAS_STANDARD_SCHEMA, "schema/nsd.schema.json not in the repository yet (RD1)")
    def test_thread_yarn(self):
        # SPEC §6.3 threads[].nova.yarn and §6.4 the density model
        import copy
        import json

        import density

        base = json.loads((ROOT / "examples" / "yarn.nsd").read_text(encoding="utf-8"))
        target = self.root / "examples/minimal.nsd"

        # the factors of §6.4
        t = {t["id"]: t for t in base["threads"]}
        self.assertEqual(density.thread_factor(t["t2"], base), 0.475)  # yarn wins over weight 75
        self.assertEqual(density.thread_factor({"weight": 75}, base), 0.5)
        self.assertEqual(density.thread_factor({"weight": 60}, base), 0.875)
        self.assertEqual(density.thread_factor({"weight": 0}, base), 1.0)
        self.assertAlmostEqual(density.thread_factor({"weight": 50}, base), (40 / 50) ** 0.5)
        self.assertEqual(density.thread_factor({"weight": 200}, base), 0.5)  # kept between 0.5 and 2
        self.assertEqual(density.thread_factor({"weight": 5}, base), 2.0)
        self.assertEqual(density.thread_factor({}, {"options": {"threadWeight": 30}}), 1.25)
        self.assertEqual(density.thread_factor({"weight": 40}, {"options": {"threadWeight": 30}}), 1.0)
        self.assertEqual(density.thread_factor({}, {}), 1.0)
        self.assertEqual(density.thread_factor({"nova": {"yarn": {"id": "x", "densityScale": 3}}}, base), 3.0)
        # 0.4 written, No. 75, cotton: sewn at 0.2
        self.assertAlmostEqual(0.4 * density.fabric_factor(base) * density.thread_factor({"weight": 75}, base), 0.2)
        self.assertEqual(density.fabric_factor({"fabric": "towel"}), 0.9)
        # a fill's underlay: the fabric's own factor, not the thread's, at least 0.3 mm
        self.assertAlmostEqual(density.fill_underlay_spacing(2.0, {"fabric": "silk"}), 2.6)
        self.assertEqual(density.fill_underlay_spacing(0.4, {"fabric": "towel"}), 0.3)
        self.assertEqual(len(density.UNDERLAY_FABRIC), len(density.FABRIC))

        def check(yarn):
            doc = copy.deepcopy(base)
            doc["threads"][1]["nova"]["yarn"] = yarn
            target.write_text(json.dumps(doc) + "\n", encoding="utf-8")
            return self.run_validator()

        for what, yarn in (
            ("without width", {"id": "a", "densityScale": 1}),
            ("at the maximum", {"id": "a", "densityScale": 4, "width": 0.4}),
        ):
            with self.subTest(valid=what):
                code, err = check(yarn)
                self.assertEqual(code, 0, err)
        for what, yarn in (
            ("without id", {"densityScale": 1}),
            ("an empty id", {"id": "", "densityScale": 1}),
            ("without densityScale", {"id": "a"}),
            ("a densityScale of 0", {"id": "a", "densityScale": 0}),
            ("a densityScale over 4", {"id": "a", "densityScale": 4.5}),
            ("a width of 0", {"id": "a", "densityScale": 1, "width": 0}),
            ("a densityScale as text", {"id": "a", "densityScale": "0.5"}),
        ):
            with self.subTest(refused=what):
                code, err = check(yarn)
                self.assertEqual(code, 1, f"{what} must be refused")
                self.assertIn("yarn", err)

    @unittest.skipUnless(HAS_STANDARD_SCHEMA, "schema/nsd.schema.json not in the repository yet (RD1)")
    def test_nova_guides(self):
        import copy
        import json

        target = self.root / "examples/minimal.nsd"

        def check(guides):
            doc = copy.deepcopy(self.SPLIT)
            doc["nova"].pop("splitGroups", None)
            if guides is not None:
                doc["nova"]["guides"] = guides
            target.write_text(json.dumps(doc) + "\n", encoding="utf-8")
            return self.run_validator()

        for what, guides in (
            ("missing", None),
            ("two guides", [{"axis": "x", "at": 50}, {"axis": "y", "at": 25.5}]),
            ("outside the hoop, negative, twice", [{"axis": "x", "at": -3.25}, {"axis": "x", "at": -3.25}, {"axis": "y", "at": 900}]),
        ):
            with self.subTest(valid=what):
                code, err = check(guides)
                self.assertEqual(code, 0, err)
        for what, guides in (
            ("axis z", [{"axis": "z", "at": 1}]),
            ("without at", [{"axis": "x"}]),
            ("without axis", [{"at": 1}]),
            ("at as text", [{"axis": "y", "at": "10"}]),
            ("not a list", {"axis": "x", "at": 1}),
        ):
            with self.subTest(refused=what):
                code, err = check(guides)
                self.assertEqual(code, 1, f"{what} must be refused")
                self.assertIn("examples/minimal.nsd", err)

    @unittest.skipUnless(HAS_STANDARD_SCHEMA, "schema/nsd.schema.json not in the repository yet (RD1)")
    def test_object_ext(self):
        # SPEC §9: another program's data on an object, in objects[].nova.ext
        import copy
        import json

        target = self.root / "examples/minimal.nsd"
        base = json.loads((ROOT / "examples" / "minimal.nsd").read_text(encoding="utf-8"))

        def check(ext):
            doc = copy.deepcopy(base)
            doc["objects"][0].setdefault("nova", {})["ext"] = ext
            target.write_text(json.dumps(doc) + "\n", encoding="utf-8")
            return self.run_validator()

        code, err = check({"app.novastitch.designer.pen": {"middle": [[0, 0], [10, 0]], "widths": [2, 3]}})
        self.assertEqual(code, 0, err)
        code, err = check({})
        self.assertEqual(code, 0, err)
        code, err = check({"pen": {}})
        self.assertEqual(code, 1, "a plain key in nova.ext must be refused")
        self.assertIn("ext", err)
        code, err = check([1])
        self.assertEqual(code, 1, "nova.ext must be an object")

    @unittest.skipUnless(HAS_STANDARD_SCHEMA, "schema/nsd.schema.json not in the repository yet (RD1)")
    def test_letter_piece(self):
        # SPEC §8, objects[].nova.letterPiece: what a font's recipe changed on a piece
        import copy
        import json

        target = self.root / "examples/minimal.nsd"

        def check(piece):
            doc = copy.deepcopy(self.LETTERING)
            doc["objects"][0].setdefault("nova", {})["letterPiece"] = piece
            target.write_text(json.dumps(doc) + "\n", encoding="utf-8")
            return self.run_validator()

        for what, piece in (
            ("only the place", {"piece": 0}),
            ("with the font's start, end, link and trim", {"piece": 2, "start": 0, "end": 1, "link": "join", "trimAfter": True}),
            ("a start inside the piece", {"piece": 1, "start": 0.375}),
            ("one of two stretches of a divided column", {"piece": 0, "stretches": 2}),
        ):
            with self.subTest(valid=what):
                code, err = check(piece)
                self.assertEqual(code, 0, err)
        for what, piece in (
            ("without piece", {"start": 0}),
            ("a negative place", {"piece": -1}),
            ("a place as text", {"piece": "0"}),
            ("a start beyond the piece", {"piece": 0, "start": 1.5}),
            ("an end before it", {"piece": 0, "end": -0.1}),
            ("an unknown link", {"piece": 0, "link": "glue"}),
            ("trimAfter as text", {"piece": 0, "trimAfter": "yes"}),
            ("a piece in no stretch", {"piece": 0, "stretches": 0}),
        ):
            with self.subTest(refused=what):
                code, err = check(piece)
                self.assertEqual(code, 1, f"{what} must be refused")
                self.assertIn("letterPiece", err)

    @unittest.skipUnless(HAS_STANDARD_SCHEMA, "schema/nsd.schema.json not in the repository yet (RD1)")
    def test_visit_step(self):
        # nova.optimizer.visitStep and optimizations[].params.visitStep: 1 to 5 mm, missing 1
        import copy
        import json

        target = self.root / "examples/minimal.nsd"

        def check(where, value):
            doc = copy.deepcopy(self.OPTIMIZED)
            if where == "settings":
                doc["nova"].setdefault("optimizer", {})["visitStep"] = value
            else:
                doc["nova"]["optimizations"][0]["params"]["visitStep"] = value
            target.write_text(json.dumps(doc) + "\n", encoding="utf-8")
            return self.run_validator()

        for where in ("settings", "params"):
            for value in (1, 2.5, 5):
                with self.subTest(valid=(where, value)):
                    code, err = check(where, value)
                    self.assertEqual(code, 0, err)
            for value in (0.5, 5.5, 0, "2"):
                with self.subTest(refused=(where, value)):
                    code, err = check(where, value)
                    self.assertEqual(code, 1, f"visitStep {value!r} in {where} must be refused")
                    self.assertIn("visitStep", err)

    @unittest.skipUnless(HAS_STANDARD_SCHEMA, "schema/nsd.schema.json not in the repository yet (RD1)")
    def test_optimization_fabric(self):
        import copy
        import json

        target = self.root / "examples/minimal.nsd"

        def check(fabric):
            doc = copy.deepcopy(self.OPTIMIZED)
            if fabric is not None:
                doc["nova"]["optimizations"][0]["fabric"] = fabric
            target.write_text(json.dumps(doc) + "\n", encoding="utf-8")
            return self.run_validator()

        for what, fabric in (
            ("missing: made before the field", None),
            ("no fabric preset", {"fabric": "cotton", "preset": None}),
            ("with a fabric preset", {"fabric": "denim", "preset": {"id": "f-3b1c", "rev": 2}}),
        ):
            with self.subTest(valid=what):
                code, err = check(fabric)
                self.assertEqual(code, 0, err)
        o = "$.nova.optimizations[0].fabric"
        for what, fabric in (
            ("a fabric the core does not know", {"fabric": "wool", "preset": None}),
            ("without preset", {"fabric": "cotton"}),
            ("without fabric", {"preset": None}),
            ("preset as a string", {"fabric": "cotton", "preset": "f-3b1c"}),
            ("preset without rev", {"fabric": "cotton", "preset": {"id": "f-3b1c"}}),
            ("not an object", "cotton"),
        ):
            with self.subTest(refused=what):
                code, err = check(fabric)
                self.assertEqual(code, 1, f"{what} must be refused")
                self.assertIn(o, err)

    # The user's order constraints (contract rev 1904, form approved 08/12): on an object's nova
    # block, the objects or groups it is sewn before or after, and first or last in its color.
    @unittest.skipUnless(HAS_STANDARD_SCHEMA, "schema/nsd.schema.json not in the repository yet (RD1)")
    def test_no_optimize(self):
        # SPEC §16 font.noOptimize, §8 objects[].nova.noOptimize: true or false, nothing else
        import copy
        import json

        target = self.root / "examples/minimal.nsd"
        font = json.loads((ROOT / "examples" / "font.nsd").read_text(encoding="utf-8"))
        design = copy.deepcopy(self.LETTERING)

        def mark_font(doc, value):
            doc["font"]["noOptimize"] = value

        def mark_object(doc, value):
            doc["objects"][0].setdefault("nova", {})["noOptimize"] = value

        for base, mark, path in ((font, mark_font, "$.font.noOptimize"), (design, mark_object, "$.objects[0].nova.noOptimize")):
            for value, ok in ((True, True), (False, True), ("yes", False), (1, False)):
                with self.subTest(path=path, value=value):
                    doc = copy.deepcopy(base)
                    mark(doc, value)
                    target.write_text(json.dumps(doc) + "\n", encoding="utf-8")
                    code, err = self.run_validator()
                    self.assertEqual(code, 0 if ok else 1, err)
                    if not ok:
                        self.assertIn(path, err)

    def test_order_constraints(self):
        import json

        nova = json.loads((ROOT / "schema" / "nsd.schema.json").read_text(encoding="utf-8"))
        order = nova["$defs"]["NovaObject"]["properties"]["order"]
        order = nova["$defs"][order["$ref"].split("/")[-1]] if "$ref" in order else order
        self.assertEqual(sorted(order["properties"]), ["after", "before", "inColor"])
        self.assertEqual(order["properties"]["inColor"]["enum"], ["first", "last"])
        self.assertNotIn("required", order)
        self.assertIn("text.group", order["description"])  # a lettering is a group too (rev 1904: «this group of letters last in this color»)

        target = self.root / "examples/minimal.nsd"
        obj = {"id": "o1", "name": "A", "thread": "t1", "visible": True, "locked": False, "trimAfter": False,
               "stopAfter": False, "paths": [], "stitch": {"type": "running"}}
        doc = {"version": 1, "threads": [{"id": "t1", "name": "Black", "color": "#000000", "brand": "", "code": ""}],
               "nova": {"schemaVersion": 1}}
        w = "$.objects[0].nova.order"
        cases = [
            ("before an object and a group", {"before": ["o2", "group:g1"]}, True, None),
            ("after, and last in its color", {"after": ["o3"], "inColor": "last"}, True, None),
            ("only first in its color", {"inColor": "first"}, True, None),
            ("empty: no constraint", {}, True, None),
            ("an unknown place in the color", {"inColor": "middle"}, False, f"{w}.inColor"),
            ("before not a list", {"before": "o2"}, False, f"{w}.before"),
            ("an entry not a string", {"after": [2]}, False, f"{w}.after[0]"),
            ("an empty entry", {"before": [""]}, False, f"{w}.before[0]"),
        ]
        for what, value, valid, where in cases:
            with self.subTest(case=what):
                target.write_text(json.dumps({**doc, "objects": [{**obj, "nova": {"order": value}}]}) + "\n", encoding="utf-8")
                code, err = self.run_validator()
                self.assertEqual(code, 0 if valid else 1, f"{what}: {err}")
                if where:
                    self.assertIn(where, err)

    @unittest.skipUnless(HAS_STANDARD_SCHEMA, "schema/nsd.schema.json not in the repository yet (RD1)")
    def test_optimizer_fields(self):
        import copy
        import json

        target = self.root / "examples/minimal.nsd"

        def check(doc):
            target.write_text(json.dumps(doc) + "\n", encoding="utf-8")
            return self.run_validator()

        def edit(path, value, delete=False):
            doc = copy.deepcopy(self.OPTIMIZED)
            where = doc
            *parents, last = path
            for p in parents:
                where = where[p]
            if delete:
                del where[last]
            else:
                where[last] = value
            return doc

        # valid: everything; nothing (both fields are optional); the optional parts left out
        code, err = check(self.OPTIMIZED)
        self.assertEqual(code, 0, err)
        valid = [
            ("no optimizer", edit(["nova", "optimizer"], None, delete=True)),
            ("no optimizations", edit(["nova", "optimizations"], None, delete=True)),
            ("optimizer empty (the preset's values)", edit(["nova", "optimizer"], {})),
            ("whole design, no group, no text", edit(["nova", "optimizations"], [{k: v for k, v in self.OPTIMIZED["nova"]["optimizations"][0].items() if k not in ("group", "text", "dontAsk")} | {"level": "design", "before": {"objects": []}}])),
            ("following the user's edits", edit(["nova", "optimizations", 0, "status"], "following")),
            ("a fill end with start only", edit(["nova", "optimizations", 0, "text", "fillEnds"], [{"letter": 2, "piece": 0, "start": 1}])),
            ("running and triple stitch left out of the route (rev 2078)", edit(["nova", "optimizer", "optimizeRuns"], False)),
            ("an optimization made before optimizeRuns", edit(["nova", "optimizations", 0, "params", "optimizeRuns"], None, delete=True) if "optimizeRuns" in self.OPTIMIZED["nova"]["optimizations"][0]["params"] else copy.deepcopy(self.OPTIMIZED)),
            ("optimizeRuns in an optimization's params", edit(["nova", "optimizations", 0, "params", "optimizeRuns"], False)),
            ("no hidden passages along lines (rev 2091-2094)", edit(["nova", "optimizer", "hiddenAlongLines"], False)),
            ("hiddenAlongLines in an optimization's params", edit(["nova", "optimizations", 0, "params", "hiddenAlongLines"], True)),
            ("not along lines of other colours (rev 2096, 2097)", edit(["nova", "optimizer", "hiddenAlongOtherLines"], False)),
            ("hiddenAlongOtherLines kept with hiddenAlongLines off", edit(["nova", "optimizer"], {"hiddenAlongLines": False, "hiddenAlongOtherLines": True})),
            ("hiddenAlongOtherLines in an optimization's params", edit(["nova", "optimizations", 0, "params", "hiddenAlongOtherLines"], False)),
        ]
        for what, doc in valid:
            with self.subTest(valid=what):
                code, err = check(doc)
                self.assertEqual(code, 0, f"{what}: {err}")

        o = "$.nova.optimizations[0]"
        refused = [
            (["nova", "optimizations", 0, "level"], "letter", f"{o}.level"),
            (["nova", "optimizations", 0, "status"], "done", f"{o}.status"),
            (["nova", "optimizations", 0, "algorithm"], "", f"{o}.algorithm"),
            (["nova", "optimizations", 0, "objectIds"], "o1", f"{o}.objectIds"),
            (["nova", "optimizations", 0, "dontAsk"], "no", f"{o}.dontAsk"),
            (["nova", "optimizations", 0, "params", "runLength"], 0, f"{o}.params.runLength"),
            (["nova", "optimizations", 0, "params", "manualSE"], "maybe", f"{o}.params.manualSE"),
            (["nova", "optimizations", 0, "params", "afterEdit"], "never", f"{o}.params.afterEdit"),
            (["nova", "optimizations", 0, "params", "colorOrder"], "any", f"{o}.params.colorOrder"),
            (["nova", "optimizations", 0, "params", "hiddenRuns"], "yes", f"{o}.params.hiddenRuns"),
            (["nova", "optimizations", 0, "params", "optimizeRuns"], "yes", f"{o}.params.optimizeRuns"),
            (["nova", "optimizer", "optimizeRuns"], "yes", "$.nova.optimizer.optimizeRuns"),
            (["nova", "optimizations", 0, "params", "hiddenAlongLines"], "yes", f"{o}.params.hiddenAlongLines"),
            (["nova", "optimizer", "hiddenAlongLines"], 1, "$.nova.optimizer.hiddenAlongLines"),
            (["nova", "optimizer", "hiddenAlongOtherLines"], "no", "$.nova.optimizer.hiddenAlongOtherLines"),
            (["nova", "optimizations", 0, "params", "hiddenAlongOtherLines"], 0, f"{o}.params.hiddenAlongOtherLines"),
            (["nova", "optimizations", 0, "text", "fillEnds", 0, "letter"], 0, f"{o}.text.fillEnds[0].letter"),
            (["nova", "optimizations", 0, "text", "fillEnds", 0, "piece"], -1, f"{o}.text.fillEnds[0].piece"),
            (["nova", "optimizations", 0, "text", "fillEnds", 0, "start"], 1.5, f"{o}.text.fillEnds[0].start"),
            (["nova", "optimizer", "manualSE"], "maybe", "$.nova.optimizer.manualSE"),
            (["nova", "optimizer", "runLength"], "2.5", "$.nova.optimizer.runLength"),
            (["nova", "optimizer", "preset"], {"id": "novastitch"}, "$.nova.optimizer.preset"),
        ]
        for path, value, where in refused:
            with self.subTest(refused=".".join(map(str, path)), value=value):
                code, err = check(edit(path, value))
                self.assertEqual(code, 1, f"{path} = {value!r} must be refused")
                self.assertIn(where, err)
        # an optimization keeps the values it was made with: every parameter is there
        for field in ("id", "level", "objectIds", "algorithm", "params", "status"):
            with self.subTest(missing=field):
                code, err = check(edit(["nova", "optimizations", 0, field], None, delete=True))
                self.assertEqual(code, 1, f"an optimization without {field} must be refused")
        code, err = check(edit(["nova", "optimizations", 0, "params", "fillMargin"], None, delete=True))
        self.assertEqual(code, 1, "params without fillMargin must be refused")
        # the optimizer has no thresholds of its own (decision of 07/12, 18:14): it uses
        # machine.sewThrough and machine.trimDistance, so linkMax is not one of its fields
        schema = json.loads((ROOT / "schema" / "nsd.schema.json").read_text(encoding="utf-8"))
        params = schema["$defs"]["OptimizerParams"]
        self.assertEqual(sorted(params["required"]), sorted(["hiddenRuns", "runLength", "fillMargin", "coverMinWidth", "manualSE", "afterEdit", "colorOrder"]))
        self.assertNotIn("linkMax", params["properties"])
        self.assertIn("optimizeRuns", params["properties"])  # rev 2078, optional: older optimizations stay valid
        self.assertIn("optimizeRuns", schema["$defs"]["OptimizerSettings"]["properties"])
        for name in ("optimizeRuns", "hiddenAlongLines", "hiddenAlongOtherLines"):  # absent: an older optimization, still valid
            self.assertNotIn(name, params["required"])
        self.assertIn("hiddenAlongLines", params["properties"])  # rev 2091-2094
        self.assertIn("hiddenAlongLines", schema["$defs"]["OptimizerSettings"]["properties"])
        self.assertNotIn("hiddenAlongLines", self.OPTIMIZED["nova"]["optimizations"][0]["params"])  # so OPTIMIZED checks it absent
        self.assertIn("hiddenAlongOtherLines", params["properties"])  # rev 2096, 2097
        self.assertIs(params["properties"]["hiddenAlongOtherLines"]["default"], True)
        self.assertIn("hiddenAlongOtherLines", schema["$defs"]["OptimizerSettings"]["properties"])
        self.assertNotIn("hiddenAlongOtherLines", self.OPTIMIZED["nova"]["optimizations"][0]["params"])
        self.assertNotIn("hiddenAlongOtherLines", self.OPTIMIZED["nova"].get("optimizer", {}))
        self.assertNotIn("linkMax", schema["$defs"]["OptimizerSettings"]["properties"])

    @unittest.skipUnless(HAS_STANDARD_SCHEMA, "schema/nsd.schema.json not in the repository yet (RD1)")
    @unittest.skipUnless(HAS_STANDARD_SCHEMA, "schema/nsd.schema.json not in the repository yet (RD1)")
    def test_font_files(self):
        # SPEC §16: content "font", the letters, letter points and recipes
        import copy
        import json

        import jcs

        target = self.root / "examples/minimal.nsd"
        base = json.loads((ROOT / "examples" / "font.nsd").read_text(encoding="utf-8"))

        def check(doc):
            target.write_text(json.dumps(doc) + "\n", encoding="utf-8")
            return self.run_validator()

        def edit(fn):
            doc = copy.deepcopy(base)
            fn(doc)
            return doc

        names = [g["name"] for g in base["font"]["glyphs"]]
        I, T = names.index("I"), names.index("T")
        # the example's recipes are made for its letters, start and end included
        for g in base["font"]["glyphs"]:
            with self.subTest(fingerprint=g["name"]):
                self.assertEqual(g["route"]["for"], jcs.glyph_fingerprint(g))
        # moving a start by hand makes the recipe stale: it no longer counts
        moved = copy.deepcopy(base["font"]["glyphs"][I])
        moved["start"]["t"] = 0.25 if moved["start"]["t"] != 0.25 else 0.75
        self.assertNotEqual(moved["route"]["for"], jcs.glyph_fingerprint(moved))
        # t on a curved two-rail satin is measured on the middle line, not on the first rail
        import math

        import letterpoint

        c = next(g for g in base["font"]["glyphs"] if g["name"] == "C")
        bowl = next(o for o in c["objects"] if o["id"] == c["start"]["object"])
        self.assertEqual(c["start"]["t"], 0.5)
        self.assertLess(math.dist(letterpoint.point(bowl, 0.5), [3.525, -14.011]), 0.01)
        rail = {**bowl, "stitch": {"type": "running"}}
        self.assertGreater(math.dist(letterpoint.point(rail, 0.5), [3.525, -14.011]), 2.5)
        # a missing start or end is left out, never null
        bare = {k: v for k, v in base["font"]["glyphs"][I].items() if k not in ("start", "end")}
        self.assertEqual(jcs.glyph_fingerprint(bare), jcs.glyph_fingerprint({**bare, "start": None}))
        self.assertEqual(jcs.canonical({"b": 30.0, "a": [0.333333, -27.25, 1e-7]}), b'{"a":[0.333333,-27.25,1e-7],"b":30}')

        design = json.loads((ROOT / "examples" / "minimal.nsd").read_text(encoding="utf-8"))
        lettering = copy.deepcopy(self.LETTERING)
        lettering["objects"][0]["text"]["nova"]["manual"] = {"1": {"char": "T", "start": {"piece": 0, "object": "T-stem", "t": 1}}}

        # the first column of the T in two, the other piece between them: the stretches meet
        def divide(d, **changes):
            steps = d["font"]["glyphs"][T]["route"]["steps"]
            one = steps[0]
            mid = [(a + b) / 2 for a, b in zip(one["start"], one["end"])]
            first = {**one, "end": mid, "span": {"from": one["start"], "to": mid}}
            last = {"object": one["object"], "start": mid, "end": one["end"],
                    "span": {"from": mid, "to": one["end"], "fromPairs": 1, **changes}}
            steps[:] = [first, *steps[1:], last]

        def shorten(d):
            one = d["font"]["glyphs"][T]["route"]["steps"][0]
            short = [a + (b - a) * 0.8 for a, b in zip(one["start"], one["end"])]
            one["span"] = {"from": one["start"], "to": short, "toPairs": 2}

        valid = [
            ("the example", base),
            ("a font with only what is required", edit(lambda d: d.__setitem__("font", {"id": "org.example.fonts.mini", "rev": 0, "name": "Mini", "capHeight": 10, "glyphs": [{"name": "I", "advance": 3, "objects": []}]}))),
            ("another program's data under its key", edit(lambda d: d["font"].__setitem__("ext", {"org.inkstitch": {"min_scale": 0.5, "scale_cross_stitch_pattern": False}}))),
            ("guides below the baseline are negative", edit(lambda d: d["font"]["guides"].update({"descender": -4.9, "xHeight": 21}))),
            ("kerning, a link and letters for the other way", edit(lambda d: d["font"].update({"kerning": [{"left": "T", "right": "I", "value": 1.5}], "link": "join", "reversible": True, "reverseGlyphs": copy.deepcopy(d["font"]["glyphs"])}))),
            ("a step with a jump", edit(lambda d: d["font"]["glyphs"][T]["route"]["steps"][1].update({"link": "jump"}))),
            ("a lettering with the object of a font file next to piece", lettering),
            ("a column sewn in two stretches, the second one pair over the first (rev 2646)", edit(divide)),
            ("the places of a stretch on a closed column", edit(lambda d: divide(d, fromAt=0.5, toAt=1))),
            ("a column only shortened: one step, two pairs into the piece at its end", edit(shorten)),
            ("the needle goes in and out beside the stretch's ends", edit(lambda d: (divide(d), d["font"]["glyphs"][T]["route"]["steps"][0].update(start=[0.5, 0.25], end=[1.5, 4.0])))),
        ]
        for what, doc in valid:
            with self.subTest(valid=what):
                code, err = check(doc)
                self.assertEqual(code, 0, f"{what}: {err}")

        g0 = f"$.font.glyphs[{I}]"
        refused = [
            ("content font without a font", edit(lambda d: d.pop("font")), "$"),
            ("a font with objects in the document", edit(lambda d: d.__setitem__("objects", copy.deepcopy(design["objects"]))), "$.objects"),
            ("a font without capHeight", edit(lambda d: d["font"].pop("capHeight")), "$.font"),
            ("a font without letters", edit(lambda d: d["font"].__setitem__("glyphs", [])), "$.font.glyphs"),
            ("a capHeight of 0", edit(lambda d: d["font"].__setitem__("capHeight", 0)), "$.font.capHeight"),
            ("an unknown case", edit(lambda d: d["font"].__setitem__("letterCase", "title")), "$.font.letterCase"),
            ("an unknown direction", edit(lambda d: d["font"].__setitem__("direction", "ttb")), "$.font.direction"),
            ("a plain key in ext", edit(lambda d: d["font"].__setitem__("ext", {"inkstitch": {}})), "$.font.ext"),
            ("a kerning pair without value", edit(lambda d: d["font"].__setitem__("kerning", [{"left": "T", "right": "I"}])), "$.font.kerning[0]"),
            ("a letter without advance", edit(lambda d: d["font"]["glyphs"][I].pop("advance")), g0),
            ("a letter point without object", edit(lambda d: d["font"]["glyphs"][I]["start"].pop("object")), f"{g0}.start"),
            ("a letter point beyond the end", edit(lambda d: d["font"]["glyphs"][I]["end"].__setitem__("t", 1.2)), f"{g0}.end.t"),
            ("a letter point as a piece number", edit(lambda d: d["font"]["glyphs"][I].__setitem__("start", {"piece": 0, "t": 0})), f"{g0}.start"),
            ("a recipe without for", edit(lambda d: d["font"]["glyphs"][I]["route"].pop("for")), f"{g0}.route"),
            ("a fingerprint that is not sha256", edit(lambda d: d["font"]["glyphs"][I]["route"].__setitem__("for", "md5:00")), f"{g0}.route.for"),
            ("a stretch without its end", edit(lambda d: (divide(d), d["font"]["glyphs"][T]["route"]["steps"][0]["span"].pop("to"))), f"$.font.glyphs[{T}].route.steps[0].span"),
            ("a pair less at a joint", edit(lambda d: divide(d, fromPairs=-1)), f"$.font.glyphs[{T}].route.steps[2].span.fromPairs"),
            ("a place beyond the column", edit(lambda d: divide(d, fromAt=0.5, toAt=1.3)), f"$.font.glyphs[{T}].route.steps[2].span.toAt"),
            ("one place without the other", edit(lambda d: divide(d, fromAt=0.5)), f"$.font.glyphs[{T}].route.steps[2].span"),
            ("a joint in half pairs", edit(lambda d: divide(d, fromPairs=0.5)), f"$.font.glyphs[{T}].route.steps[2].span.fromPairs"),
            ("the underlay in a step", edit(lambda d: divide(d, underlay="none")), f"$.font.glyphs[{T}].route.steps[2].span"),
            ("a sparse stretch in a step", edit(lambda d: divide(d, sparse=False)), f"$.font.glyphs[{T}].route.steps[2].span"),
            ("a recipe without steps", edit(lambda d: d["font"]["glyphs"][I]["route"].__setitem__("steps", [])), f"{g0}.route.steps"),
            ("a step without end", edit(lambda d: d["font"]["glyphs"][I]["route"]["steps"][0].pop("end")), f"{g0}.route.steps[0]"),
            ("a step with a join", edit(lambda d: d["font"]["glyphs"][I]["route"]["steps"][0].__setitem__("link", "join")), f"{g0}.route.steps[0].link"),
            ("a letter object that is not an object", edit(lambda d: d["font"]["glyphs"][I]["objects"].append(3)), f"{g0}.objects[1]"),
        ]
        for what, doc, path in refused:
            with self.subTest(refused=what):
                code, err = check(doc)
                self.assertEqual(code, 1, f"{what} must be refused")
                self.assertIn(path, err)
        # in a design, object of a letter point is text, piece stays required
        for what, point, path in [
            ("an empty object id", {"piece": 0, "object": "", "t": 0}, "$.objects[0].text.nova.manual.1.start.object"),
            ("object without piece", {"object": "T-stem", "t": 0}, "$.objects[0].text.nova.manual.1.start"),
        ]:
            with self.subTest(refused=what):
                doc = copy.deepcopy(self.LETTERING)
                doc["objects"][0]["text"]["nova"]["manual"] = {"1": {"char": "T", "start": point}}
                code, err = check(doc)
                self.assertEqual(code, 1, f"{what} must be refused")
                self.assertIn(path, err)

    def test_required_names_declared_fields(self):
        # Strict validators (Ajv's strictRequired) refuse a "required" whose fields
        # are not declared in "properties" of the same schema object: in every
        # anyOf / oneOf / allOf alternative, each required field is declared there.
        import json

        problems = []

        def walk(node, where):
            if isinstance(node, dict):
                for key in ("anyOf", "oneOf", "allOf"):
                    for i, alt in enumerate(node.get(key, []) if isinstance(node.get(key), list) else []):
                        if isinstance(alt, dict) and "required" in alt:
                            declared = alt.get("properties", {})
                            for field in alt["required"]:
                                if field not in declared:
                                    problems.append(f"{where}/{key}/{i}: required {field!r} not in its properties")
                for k, v in node.items():
                    walk(v, f"{where}/{k}")
            elif isinstance(node, list):
                for i, v in enumerate(node):
                    walk(v, f"{where}/{i}")

        for name in ("nsd.schema.json", "core.schema.json"):
            walk(json.loads((ROOT / "schema" / name).read_text(encoding="utf-8")), name + "#")
        self.assertEqual(problems, [])

    def test_rejects_invalid_schema(self):
        (self.root / "spec/recognition/schema/broken.schema.json").write_text(
            '{"$schema": "https://json-schema.org/draft/2020-12/schema", "$id": "urn:test:broken", "type": 12}\n',
            encoding="utf-8",
        )
        code, err = self.run_validator()
        self.assertEqual(code, 1)
        self.assertIn("spec/recognition/schema/broken.schema.json", err)
        self.assertIn("$.type", err)


if __name__ == "__main__":
    unittest.main()
