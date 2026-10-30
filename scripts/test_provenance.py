import tempfile
import unittest
from pathlib import Path

from provenance import source_hashes


class ProvenanceTests(unittest.TestCase):
    def test_nested_engine_changes_are_recorded(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            nested = root / "crates/autumn_engine/src/environment/wind.rs"
            nested.parent.mkdir(parents=True)
            nested.write_text("before")
            (root / "Cargo.lock").write_text("lock")
            first = source_hashes(root)
            nested.write_text("after")
            second = source_hashes(root)
            key = nested.relative_to(root).as_posix()
            self.assertNotEqual(first[key], second[key])
            self.assertEqual(first["Cargo.lock"], second["Cargo.lock"])
            self.assertEqual(len(second), 2)


if __name__ == "__main__":
    unittest.main()
