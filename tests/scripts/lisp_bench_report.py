#!/usr/bin/env python3
"""Offline unit contracts for the lisp-bench report (#1158).

Covers the catalog and raw-TSV parsers, the native/SBCL ratios, their
geometric means over the baseline and full program sets, and the rendered
table, from sample measurements; nothing here runs a benchmark.
"""

from pathlib import Path
import sys
import tempfile
import unittest

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "benchmarks" / "lisp"))

import report  # noqa: E402

CATALOG = """\
# name\tc\tbaseline\tdescription
fib\tyes\tyes\tFibonacci
hmap\tno\tyes\thash map
nbody\tyes\tno\tn-body
"""

RAW = """\
name\tengine\tinstructions\ttask_clock_ms\tmax_rss_kb
fib\tnative\t400\t40\t2048
fib\tsbcl\t100\t10\t30000
fib\tsbcl-typed\t50\t5\t30000
hmap\tnative\t100\t10\t4096
hmap\tsbcl\t100\t10\t30000
hmap\tsbcl-typed\t100\t10\t30000
nbody\tnative\t800\t80\t1024
nbody\tsbcl\t100\t10\t30000
"""


def write(directory: Path, name: str, text: str) -> Path:
    """Writes `text` to `directory/name` and returns the path."""
    path = directory / name
    path.write_text(text, encoding="utf-8")
    return path


class ReportTest(unittest.TestCase):
    """The report's parsers, ratios and table."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        directory = Path(self.tmp.name)
        self.programs = report.read_programs(write(directory, "programs.tsv", CATALOG))
        self.samples = report.read_samples(write(directory, "raw.tsv", RAW))

    def tearDown(self):
        self.tmp.cleanup()

    def test_catalog_skips_comments_and_reads_flags(self):
        self.assertEqual([p.name for p in self.programs], ["fib", "hmap", "nbody"])
        self.assertEqual([p.baseline for p in self.programs], [True, True, False])
        self.assertFalse(self.programs[1].has_c)

    def test_ratio_is_native_over_reference(self):
        self.assertEqual(report.ratio(self.samples, "fib", "sbcl", "instructions"), 4.0)
        self.assertEqual(report.ratio(self.samples, "fib", "sbcl-typed", "task_clock_ms"), 8.0)

    def test_missing_sample_gives_no_ratio(self):
        self.assertIsNone(report.ratio(self.samples, "nbody", "sbcl-typed", "instructions"))

    def test_geometric_mean_of_baseline_and_all(self):
        baseline = [p for p in self.programs if p.baseline]
        self.assertAlmostEqual(report.aggregate(self.samples, baseline, "sbcl", "instructions"), 2.0)
        self.assertAlmostEqual(report.aggregate(self.samples, self.programs, "sbcl", "instructions"), 32 ** (1 / 3))

    def test_aggregate_ignores_missing_ratios(self):
        self.assertAlmostEqual(
            report.aggregate(self.samples, self.programs, "sbcl-typed", "instructions"), 8 ** 0.5
        )

    def test_geometric_mean_of_nothing_is_absent(self):
        self.assertIsNone(report.geometric_mean([]))

    def test_render_has_rows_and_summary(self):
        text = report.render(self.samples, self.programs, {"revisão": "abc"})
        self.assertIn("- revisão: abc", text)
        self.assertIn("| `fib` | 4.00× | 8.00× | 4.00× | 8.00× | 2.0 |", text)
        self.assertIn("| `nbody` | 8.00× | — | 8.00× | — | 1.0 |", text)
        self.assertIn("| **2 da linha de base** | 2.00× |", text)
        self.assertIn("| **todos os 3** |", text)

    def test_render_omits_unmeasured_programs(self):
        measured = {k: v for k, v in self.samples.items() if k[0] != "hmap"}
        text = report.render(measured, self.programs, {})
        self.assertNotIn("`hmap`", text)
        self.assertIn("| **1 da linha de base** | 4.00× |", text)
        self.assertIn("| **todos os 2** |", text)


if __name__ == "__main__":
    unittest.main()
