import copy
import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import project_release_catalog as release


class ReleaseCatalogTests(unittest.TestCase):
    def setUp(self):
        source = {"id": "one", "name": "Publisher", "repository": "publisher/example", "revision": "1" * 40}
        self.variant = {"format": "portable", "path": "style/SKILL.md", "files": [
            {"path": "style/SKILL.md", "sha256": "f" * 64, "executable": False},
            {"path": "LICENSE", "sha256": "e" * 64, "executable": False, "relative_path": "LICENSE"},
        ]}
        entry = {"id": "one:style", "source": "one", "kind": "skill", "name": "Style",
                 "description": "Use café style.", "category": "Writing",
                 "variants": [self.variant, {**self.variant, "format": "claude_code"}]}
        self.catalog = {"sources": [source, {**source, "id": "two"}],
                        "entries": [entry, {**entry, "id": "two:other", "source": "two"}]}
        self.manifest = b"e60d627b95ae25768b239653093364831a281651b2cb9ca85812c860220ef7b2 one:style\n"

    def test_exact_review_retains_pins_and_attribution_without_siblings(self):
        result = release.project(self.catalog, self.manifest)
        self.assertEqual(result["sources"], self.catalog["sources"][:1])
        self.assertEqual(result["entries"], [{**self.catalog["entries"][0], "variants": [self.variant]}])
        self.assertEqual(len(self.catalog["entries"][0]["variants"]), 2)

    def test_missing_changed_and_ambiguous_reviews_block_projection(self):
        cases = [
            lambda c: c["entries"].pop(0),
            lambda c: c["entries"][0]["variants"][0]["files"][0].update(sha256="0" * 64),
            lambda c: c["entries"][0]["variants"][0]["files"][0].update(executable=True),
            lambda c: c["entries"][0]["variants"].append(self.variant),
            lambda c: c["entries"].append(c["entries"][0]),
        ]
        for edit in cases:
            with self.subTest(edit=edit):
                catalog = copy.deepcopy(self.catalog)
                edit(catalog)
                with self.assertRaises(ValueError):
                    release.project(catalog, self.manifest)
        with self.assertRaisesRegex(ValueError, "Duplicate reviewed variant"):
            release.project(self.catalog, self.manifest * 2)

    def test_release_review_covers_display_metadata_revision_and_arbitrary_fields(self):
        projected = {"sources": self.catalog["sources"][:1],
                     "entries": [{**self.catalog["entries"][0], "variants": [self.variant]}]}
        expected = {release.INDEX: release.json_bytes(projected, sort_keys=True) + b"\n",
                    release.MANIFEST: self.manifest}
        digests = {path: hashlib.sha256(data).hexdigest() for path, data in expected.items()}
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            release.stage_files(root, {release.INDEX: json.dumps(self.catalog).encode(),
                                       release.MANIFEST: self.manifest}, check=False)
            with patch.object(release, "ROOT", root), patch.object(release, "RELEASE_DIGESTS", digests):
                self.assertEqual(release.release_inputs(), expected)
                for edit in [lambda c: c["entries"][0].update(name="Renamed"),
                             lambda c: c["entries"][0].update(body="Unreviewed"),
                             lambda c: c["sources"][0].update(revision="2" * 40)]:
                    catalog = copy.deepcopy(self.catalog)
                    edit(catalog)
                    (root / release.INDEX).write_text(json.dumps(catalog), encoding="utf-8")
                    with self.assertRaisesRegex(ValueError, "release review digest mismatch"):
                        release.release_inputs()

    def test_conflicting_output_is_preserved_and_check_is_read_only(self):
        files = {release.INDEX: b"index", release.MANIFEST: b"manifest"}
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            with self.assertRaises(FileNotFoundError):
                release.stage_files(root, files, check=True)
            existing = root / release.MANIFEST
            existing.parent.mkdir(parents=True)
            existing.write_bytes(b"other")
            with self.assertRaisesRegex(ValueError, "staged bytes differ"):
                release.stage_files(root, files, check=False)
            self.assertFalse((root / release.INDEX).exists())
            self.assertEqual(existing.read_bytes(), b"other")


if __name__ == "__main__":
    unittest.main()
