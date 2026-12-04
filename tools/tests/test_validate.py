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
