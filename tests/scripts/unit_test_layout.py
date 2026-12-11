"""The unit-test layout guard accepts nested mirrors and still rejects broken ones."""

from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


GUARD = Path(__file__).resolve().with_name("check-unit-test-layout.sh")


class UnitTestLayout(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.guard = self.root / "tests/scripts/check-unit-test-layout.sh"
        self.guard.parent.mkdir(parents=True)
        shutil.copyfile(GUARD, self.guard)
        self.source = self.root / "src/compiler/example/src/nested/thing.rs"
        self.source.parent.mkdir(parents=True)
        self.test = self.root / "src/compiler/example/tests/unit/nested/thing/mod.rs"
        self.test.parent.mkdir(parents=True)
        self.test.write_text("//! Mirrored tests.\n")
        self.source.write_text('#[cfg(test)]\n#[path = "../../tests/unit/nested/thing/mod.rs"]\nmod tests;\n')

    def check(self):
        """Run the layout guard and return its result."""
        return subprocess.run(["bash", str(self.guard)], capture_output=True, text=True)

    def test_nested_mirror_is_accepted(self):
        result = self.check()
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_missing_nested_mirror_is_rejected(self):
        self.test.unlink()
        result = self.check()
        self.assertEqual(result.returncode, 1)
        self.assertIn("missing mirrored file", result.stderr)

    def test_inline_module_remains_rejected(self):
        self.source.write_text("#[cfg(test)]\nmod tests {}\n")
        result = self.check()
        self.assertEqual(result.returncode, 1)
        self.assertIn("inline or unpathed", result.stderr)
