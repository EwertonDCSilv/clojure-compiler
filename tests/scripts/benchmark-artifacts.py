#!/usr/bin/env python3
"""Contracts for retaining measured native executables in the benchmark runner (#657).

`benchmarks/cracking/run.sh` runs against a fake compiler whose "executables" are
shell scripts with per-build content, so the retained bytes can be compared with
the bytes that actually ran after the runner deleted its temporary directory.
"""

import csv
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

sys.dont_write_bytecode = True

ROOT = Path(__file__).resolve().parents[2]
RUNNER = ROOT / "benchmarks/cracking/run.sh"

# Writes an executable that records its own bytes into $RAN_DIR and prints the checksum.
FAKE_COMPILER = r"""#!/usr/bin/env bash
set -eu
source=$2 out=$4
printf '#!/usr/bin/env bash\n# built from %s\ncp -- "$0" "$RAN_DIR/$(basename "$0")"\necho 42\n' \
  "$(basename "$source")" > "$out"
chmod +x "$out"
"""


def sha256(path):
    """Hex SHA-256 of the file at `path`."""
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


class Retention(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.suite = self.root / "suite"
        (self.suite / "01-chapter").mkdir(parents=True)
        for name in ("a", "b"):
            (self.suite / f"01-chapter/{name}.clj").write_text(f"(ns {name})\n(benchmark 4)\n")
        (self.suite / "expected.tsv").write_text("01-chapter/a.clj\t42\n01-chapter/b.clj\t42\n")
        self.compiler = self.root / "clojure-native"
        self.compiler.write_text(FAKE_COMPILER)
        self.compiler.chmod(0o755)
        self.ran = self.root / "ran"
        self.ran.mkdir()
        self.store = self.root / "artifacts"

    def tearDown(self):
        self.tmp.cleanup()

    def run_suite(self, round_label="round-01", max_mb=None, retain=True, *extra):
        """Run the cracking runner over the fixture suite, retaining artifacts unless
        `retain` is false, and assert that it succeeds.
        """
        env = {"PATH": os.environ["PATH"], "HOME": str(self.root), "TMPDIR": "/tmp",
               "CLJN_BENCHMARK_SUITE_DIR": str(self.suite), "RAN_DIR": str(self.ran)}
        if retain:
            env.update(CLJN_BENCHMARK_ARTIFACT_DIR=str(self.store),
                       CLJN_BENCHMARK_ARTIFACT_ROUND=round_label)
        if max_mb is not None:
            env["CLJN_BENCHMARK_ARTIFACT_MAX_MB"] = str(max_mb)
        result = subprocess.run([str(RUNNER), "--compiler", str(self.compiler), "--scale", "25",
                                 *extra], cwd=ROOT, env=env, capture_output=True, text=True,
                                check=False)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        return result

    def manifest(self):
        """The rows of the artifact manifest."""
        with (self.store / "manifest.tsv").open(newline="") as handle:
            return list(csv.DictReader(handle, delimiter="\t"))

    def test_measured_bytes_survive_the_temporary_cleanup(self):
        self.run_suite()
        rows = self.manifest()
        self.assertEqual([r["benchmark"] for r in rows], ["01-chapter/a.clj", "01-chapter/b.clj"])
        for row in rows:
            ran = self.ran / row["benchmark"].replace("/", "_").removesuffix(".clj")
            self.assertEqual(sha256(ran), row["elf_sha256"])
            self.assertEqual((self.store / "elf" / row["elf_sha256"]).read_bytes(), ran.read_bytes())
            self.assertEqual(row["retention"], "retained")
            self.assertEqual(row["elf_bytes"], str(ran.stat().st_size))

    def test_a_row_records_the_build_inputs_and_profiles(self):
        self.run_suite(round_label="round-07")
        row = self.manifest()[0]
        source = self.suite / "01-chapter/a.clj"
        self.assertEqual(row["round"], "round-07")
        self.assertEqual(row["suite"], "suite")
        self.assertEqual((row["mode"], row["scale"]), ("extreme", "25"))
        self.assertEqual((row["opt_level"], row["ir_opt"], row["ir_experiment"]),
                         ("default", "none", "none"))
        self.assertEqual(row["runtime_c_profile"], "cc -O3")
        self.assertTrue(row["toolchain"])
        self.assertEqual(row["compiler_sha256"], sha256(self.compiler))
        self.assertEqual(row["source_sha256"], sha256(source))
        self.assertNotEqual(row["build_source_sha256"], row["source_sha256"])
        self.assertEqual(row["build_id"], "unavailable")
        self.assertIn("build ", row["command"])

    def test_identical_bytes_are_stored_once_across_rounds(self):
        self.run_suite("round-01")
        self.run_suite("round-02")
        rows = self.manifest()
        self.assertEqual([r["round"] for r in rows], ["round-01"] * 2 + ["round-02"] * 2)
        self.assertEqual([r["retention"] for r in rows[2:]], ["deduplicated"] * 2)
        self.assertEqual(len(list((self.store / "elf").iterdir())), 2)

    def test_an_exhausted_budget_is_recorded_instead_of_retained(self):
        self.run_suite(max_mb=0)
        rows = self.manifest()
        self.assertEqual({r["retention"] for r in rows}, {"omitted-budget"})
        self.assertEqual(list((self.store / "elf").iterdir()), [])

    def test_a_corrupt_retained_copy_fails_the_case(self):
        self.run_suite("round-01")
        stored = next((self.store / "elf").iterdir())
        stored.write_text("corrompido\n")
        env = {"PATH": os.environ["PATH"], "HOME": str(self.root),
               "CLJN_BENCHMARK_SUITE_DIR": str(self.suite), "RAN_DIR": str(self.ran),
               "CLJN_BENCHMARK_ARTIFACT_DIR": str(self.store),
               "CLJN_BENCHMARK_ARTIFACT_ROUND": "round-02"}
        result = subprocess.run([str(RUNNER), "--compiler", str(self.compiler), "--scale", "25"],
                                cwd=ROOT, env=env, capture_output=True, text=True, check=False)
        self.assertEqual(result.returncode, 1)
        self.assertIn("ARTIFACT_FAIL", result.stdout)

    def test_without_an_artifact_directory_nothing_is_retained(self):
        result = self.run_suite(retain=False)
        self.assertFalse(self.store.exists())
        self.assertEqual(result.stdout.count(",OK"), 2)


if __name__ == "__main__":
    unittest.main()
