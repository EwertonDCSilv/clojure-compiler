#!/usr/bin/env python3
"""Offline unit contracts for the rewrite-clj benchmark (#1389).

The manifest must reject any change, loss or addition of a pinned input, a
reference output or a JVM jar, and the report must count the cases equal to
the reference and total each engine. Nothing here runs a compiler or a JVM.
"""

from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "benchmarks" / "rewrite-clj"))

import manifest  # noqa: E402
import report  # noqa: E402

RAW = """\
case\tengine\tstatus\twall_ms\tinstructions\ttask_clock_ms\tmax_rss_kb
extreme-unicode\tnative\tigual\t20\t50000000\t18.5\t5120
extreme-unicode\tjvm\tigual\t800\t9000000000\t1500.0\t200000
extreme-wide\tnative\tdiverge\t9000\t40000000000\t8900.0\t280000
extreme-wide\tjvm\tigual\t2500\t30000000000\t5000.0\t700000
"""


class ManifestTest(unittest.TestCase):
    """The pin of the inputs and jars."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name) / "bench"
        self.m2 = Path(self.tmp.name) / "m2"
        for path, text in {
            "cases.tsv": "extreme-unicode\t07_extreme\tunicode\n",
            "upstream/rewrite-clj/src/rewrite_clj/parser.clj": "(ns rewrite-clj.parser)\n",
            "vendor/clojure/zip.clj": "(ns clojure.zip)\n",
            "programs/07_extreme.clj": "(ns extreme)\n",
            "src/rct/support.clj": "(ns rct.support)\n",
            "expected/extreme-unicode.out": "ok\n",
        }.items():
            self.put(self.root / path, text)
        for jar in manifest.JARS:
            self.put(self.m2 / jar, jar)
        self.pin = manifest.build(self.root, self.m2, {"rewrite-clj.commit": "d6346fb"})

    def tearDown(self):
        self.tmp.cleanup()

    @staticmethod
    def put(path: Path, text: str) -> None:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def test_unchanged_inputs_pass(self):
        self.assertEqual(manifest.check(self.root, self.pin, self.m2), [])

    def test_changed_reference_output_fails(self):
        self.put(self.root / "expected/extreme-unicode.out", "changed\n")
        self.assertEqual(manifest.check(self.root, self.pin, None), ["arquivo alterado: expected/extreme-unicode.out"])

    def test_changed_upstream_source_fails(self):
        self.put(self.root / "upstream/rewrite-clj/src/rewrite_clj/parser.clj", "(ns other)\n")
        self.assertIn("arquivo alterado: upstream/rewrite-clj/src/rewrite_clj/parser.clj",
                      manifest.check(self.root, self.pin, None))

    def test_missing_and_unlisted_files_fail(self):
        (self.root / "programs/07_extreme.clj").unlink()
        self.put(self.root / "programs/08_new.clj", "(ns new)\n")
        self.assertEqual(manifest.check(self.root, self.pin, None),
                         ["arquivo ausente: programs/07_extreme.clj", "arquivo fora do manifesto: programs/08_new.clj"])

    def test_changed_jar_fails_only_when_checked(self):
        self.put(self.m2 / manifest.JARS[0], "other")
        self.assertEqual(manifest.check(self.root, self.pin, None), [])
        self.assertEqual(manifest.check(self.root, self.pin, self.m2), [f"jar alterado: {manifest.JARS[0]}"])

    def test_unknown_schema_fails(self):
        self.assertIn("esquema desconhecido: v0", manifest.check(self.root, {**self.pin, "schema": "v0"}, None))

    def test_results_are_not_pinned(self):
        self.put(self.root / "results/report.md", "# run\n")
        self.assertEqual(manifest.check(self.root, self.pin, None), [])

    def test_write_then_check_from_the_command_line(self):
        self.assertEqual(manifest.main(["write", str(self.root), "--m2", str(self.m2), "--meta", "rewrite-clj.commit=d6346fb"]), 0)
        self.assertEqual(manifest.main(["check", str(self.root), "--m2", str(self.m2)]), 0)
        self.put(self.root / "cases.tsv", "changed\n")
        self.assertEqual(manifest.main(["check", str(self.root)]), 1)


class ReportTest(unittest.TestCase):
    """The per-case table and the totals."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        path = Path(self.tmp.name) / "raw.tsv"
        path.write_text(RAW, encoding="utf-8")
        self.path = path
        self.rows = report.read_raw(path)

    def tearDown(self):
        self.tmp.cleanup()

    def test_case_row(self):
        self.assertEqual(report.case_row(self.rows, "extreme-unicode"),
                         "| `extreme-unicode` | igual | 20.0 | 0.05 | 5 | igual | 800.0 | — | — | 2.5% | — |")

    def test_totals_count_equal_cases(self):
        self.assertEqual(report.totals(self.rows, "native"), (2, 1, 9020.0))
        self.assertIsNone(report.totals(self.rows, "bb"))

    def test_summary_names_the_slowest_native_case(self):
        self.assertIn("- Pior caso nativo: `extreme-wide`, 9000 ms", report.summary_lines(self.rows))

    def test_divergence_fails_the_run(self):
        out = Path(self.tmp.name) / "report.md"
        self.assertEqual(report.main([str(self.path), str(out)]), 1)
        self.assertIn("- native: 1 de 2 iguais à referência; soma 9020 ms", out.read_text(encoding="utf-8"))


class HygieneTest(unittest.TestCase):
    """The pinned sources keep their whitespace; the maintained files do not."""

    def hygiene(self, relative: str, text: str) -> subprocess.CompletedProcess:
        """Runs the file-hygiene check on `relative`, written with `text` in a scratch tree."""
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / relative
            path.parent.mkdir(parents=True)
            path.write_text(text, encoding="utf-8")
            return subprocess.run(
                [str(ROOT / "scripts/check-file-hygiene.sh"), relative],
                cwd=directory,
                capture_output=True,
                text=True,
                check=False,
            )

    def test_pinned_sources_keep_their_original_whitespace(self):
        for relative in (
            "benchmarks/rewrite-clj/upstream/rewrite-clj/src/rewrite_clj/zip.cljc",
            "benchmarks/rewrite-clj/vendor/clojure/zip.clj",
            "benchmarks/rewrite-clj/expected/extreme-unicode.out",
        ):
            with self.subTest(relative):
                result = self.hygiene(relative, "(ns example)  \n")
                self.assertEqual(result.returncode, 0, result.stderr)

    def test_maintained_files_still_check_whitespace(self):
        for relative in (
            "benchmarks/rewrite-clj/upstream/README.md",
            "benchmarks/rewrite-clj/vendor/PATCHES.md",
            "benchmarks/rewrite-clj/programs/07_extreme.clj",
        ):
            with self.subTest(relative):
                result = self.hygiene(relative, "text  \n")
                self.assertIn("trailing whitespace", result.stderr)


if __name__ == "__main__":
    unittest.main()
