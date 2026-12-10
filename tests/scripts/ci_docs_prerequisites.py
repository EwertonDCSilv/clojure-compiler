"""Documentation discovery errors must stop checks before Cargo is invoked."""

import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]
CHECK = ROOT / "scripts/check-docs.sh"


class DocumentationDiscovery(unittest.TestCase):
    """Run real contract checks with isolated discovery tools and a Cargo recorder."""

    def setUp(self):
        self.scratch = tempfile.TemporaryDirectory()
        self.addCleanup(self.scratch.cleanup)
        self.root = Path(self.scratch.name)
        self.bin = self.root / "bin"
        self.bin.mkdir()
        self.bash = shutil.which("bash")
        self.rg = shutil.which("rg")
        self.assertIsNotNone(self.bash)
        self.assertIsNotNone(self.rg)
        for name in ("dirname", "grep", "awk", "sort", "perl"):
            executable = shutil.which(name)
            self.assertIsNotNone(executable, name)
            (self.bin / name).symlink_to(executable)
        cargo = self.bin / "cargo"
        cargo.write_text('#!/bin/sh\nprintf "%s\\n" "$*" >> "$CARGO_CALLS"\n')
        cargo.chmod(0o755)
        self.calls = self.root / "cargo.calls"

    def run_check(self, failure):
        """Select missing, failing, or successful discovery without touching PATH globally."""
        if failure != "missing":
            rg = self.bin / "rg"
            rg.write_text('''#!/bin/sh
if [ "$FAIL_DISCOVERY" = all ] || {
    [ "$FAIL_DISCOVERY" = runtime ] && [ "$2" = src/compiler/clojure-codegen/runtime ];
}; then
    echo 'forced discovery failure' >&2
    exit 7
fi
exec "$REAL_RG" "$@"
''')
            rg.chmod(0o755)
        env = dict(os.environ, PATH=str(self.bin), CARGO_CALLS=str(self.calls),
                   REAL_RG=self.rg, FAIL_DISCOVERY=failure, LC_ALL="C")
        return subprocess.run([self.bash, str(CHECK)], cwd=ROOT,
                              env=env, capture_output=True, text=True, timeout=30)

    def test_missing_ripgrep_cannot_skip_documentation_checks(self):
        result = self.run_check("missing")
        self.assertEqual(result.returncode, 127, result.stderr)
        self.assertIn("rg: command not found", result.stderr)
        self.assertFalse(self.calls.exists(), result.stdout)

    def test_failed_rust_discovery_stops_before_cargo(self):
        result = self.run_check("all")
        self.assertEqual(result.returncode, 7, result.stderr)
        self.assertIn("forced discovery failure", result.stderr)
        self.assertFalse(self.calls.exists(), result.stdout)

    def test_failed_c_discovery_stops_before_cargo(self):
        result = self.run_check("runtime")
        self.assertEqual(result.returncode, 7, result.stderr)
        self.assertIn("forced discovery failure", result.stderr)
        self.assertFalse(self.calls.exists(), result.stdout)

    def test_successful_contract_checks_reach_rustdoc_and_doctests(self):
        result = self.run_check("none")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.calls.read_text().splitlines(), [
            "doc --locked --workspace --no-deps --document-private-items",
            "test --locked --workspace --doc",
        ])


if __name__ == "__main__":
    unittest.main()
