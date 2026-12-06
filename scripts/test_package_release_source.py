from pathlib import Path
import tarfile
import tempfile
import unittest
from unittest.mock import patch

from package_release_source import BUILD_FILES, package
from project_release_catalog import INDEX, MANIFEST


class ReleaseSourceTests(unittest.TestCase):
    @patch("package_release_source.release_inputs")
    def test_archive_has_only_the_build_inputs_and_reviewed_catalog(self, release_inputs):
        reviewed = {INDEX: b'{"sources":[],"entries":[]}\n', MANIFEST: b"fixture review\n"}
        release_inputs.return_value = reviewed
        with tempfile.TemporaryDirectory() as first, tempfile.TemporaryDirectory() as second:
            archive = package(Path(first))
            duplicate = package(Path(second))
            self.assertEqual(archive.read_bytes(), duplicate.read_bytes())
            with self.assertRaises(FileExistsError):
                package(Path(first))
            with tarfile.open(archive, "r:gz") as source:
                root = archive.name.removesuffix("-source.tar.gz") + "/"
                files = sorted([*BUILD_FILES, *(path.as_posix() for path in reviewed)])
                self.assertEqual(source.getnames(), [root + name for name in files])
                for member in source.getmembers():
                    self.assertTrue(member.isfile())
                    self.assertEqual((member.uid, member.gid, member.mtime), (0, 0, 0))
                for path, expected in reviewed.items():
                    data = source.extractfile(root + path.as_posix()).read()
                    self.assertEqual(data, expected)


if __name__ == "__main__":
    unittest.main()
