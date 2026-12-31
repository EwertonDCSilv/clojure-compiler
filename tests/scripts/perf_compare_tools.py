#!/usr/bin/env python3
"""Offline unit contracts for the three-way benchmark comparison (#1174).

Covers `scripts/perf_compare` and `scripts/perf-compare-table.py` on small
recorded layouts written to a temporary directory: medians per case, runner
case names and checksums, master RSS from the headerless files, percent
changes, the gate D72 thresholds, row pairing with a missing side, and one
rendered table row. The chart script needs matplotlib and is not run here;
its per-row series helper is checked without drawing.
"""

import importlib.util
from pathlib import Path
import sys
import tempfile
import unittest

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import perf_compare as pc  # noqa: E402


def load_script(name: str, file: str):
    """Import `scripts/<file>` as module `name`."""
    spec = importlib.util.spec_from_file_location(name, ROOT / "scripts" / file)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


table = load_script("perf_compare_table", "perf-compare-table.py")
charts = load_script("perf_compare_charts", "perf-compare-charts.py")


def write(root: Path, relative: str, text: str) -> None:
    """Write `text` to `root/relative`, creating its directory."""
    path = root / relative
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


def candidate_dir(root: Path, scale: float) -> Path:
    """A candidate layout with one case per suite, every metric times `scale`."""
    write(root, "lisp/raw.tsv", "name\trep\tinstructions\ttask_clock_ms\twall_ms\tmax_rss_kb\n"
          + "".join(f"fib\t{r}\t{v * scale}\t{10 * scale}\t1\t{1024 * scale}\n" for r, v in ((1, 100), (2, 300), (3, 200))))
    write(root, "cormen/run-1.csv", "benchmark,max_rss_kb,checksum,status\n"
          f"ch/01-sort.clj,{2048 * scale},42,OK\n")
    write(root, "cormen/ins.tsv", f"name\trep\tinstructions\ttask_clock_ms\nch_01-sort\t1\t{1e6 * scale}\t{20 * scale}\n")
    write(root, "rw-1/raw.tsv", "case\tengine\tstatus\twall_ms\tinstructions\ttask_clock_ms\tmax_rss_kb\n"
          f"walk\tnative\tigual\t1\t{5e6 * scale}\t{30 * scale}\t{4096 * scale}\n"
          "walk\tjvm\tigual\t1\t1\t1\t1\n")
    return root


def master_dir(root: Path) -> Path:
    """A master A/B layout for lisp `fib`, Cormen `ch/01-sort` and rewrite-clj `walk`."""
    write(root, "lisp/ab-raw.tsv", "name\tside\tpair\tinstructions\ttask_clock_ms\n"
          "fib\tcontrol\t1\t400\t40\nfib\tcandidate\t1\t1\t1\n")
    write(root, "ref/rss.tsv", "fib\tcontrol\t0.1\t2048\nfib\tcandidate\t0.1\t1\n")
    write(root, "cormen-raw.csv", "benchmark,repetition,order,profile,wall_time_s,cpu_total_s,max_rss_kb,checksum,status\n"
          "ch/01-sort.clj,1,1,control,0.1,0.05,4096,42,OK\n")
    write(root, "rw/ab-raw.tsv", "name\tside\tpair\tinstructions\ttask_clock_ms\nwalk\tcontrol\t1\t1e7\t60\n")
    write(root, "ref/rw-rss.tsv", "walk\tcontrol\t8192\n")
    return root


class Loading(unittest.TestCase):
    """Recorded layouts become one median Case per case and suite."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def test_candidate_medians_names_and_checksums(self):
        suites = pc.load_candidate(candidate_dir(self.root / "c", 1))
        self.assertEqual(suites["lisp"]["fib"], {"ins": 200.0, "cpu": 10.0, "rss": 1024.0, "ok": "-"})
        self.assertEqual(suites["cormen"]["ch_01-sort"]["ok"], "42")
        self.assertEqual(suites["rewrite-clj"]["walk"]["ins"], 5e6)
        self.assertEqual(suites["cracking"], {})

    def test_master_control_side_and_headerless_rss(self):
        suites = pc.load_master(master_dir(self.root / "m"))
        self.assertEqual(suites["lisp"]["fib"], {"ins": 400.0, "cpu": 40.0, "rss": 2048.0})
        self.assertEqual(suites["cormen"]["ch_01-sort"]["cpu"], 50.0)
        self.assertEqual(suites["rewrite-clj"]["walk"]["rss"], 8192.0)
        self.assertEqual(suites["exercism"], {})


class Comparison(unittest.TestCase):
    """Percent changes, gate D72 and pairing."""

    def test_delta_is_blank_without_a_reference(self):
        self.assertAlmostEqual(pc.delta(110, 100), 10.0)
        self.assertIsNone(pc.delta(110, None))
        self.assertIsNone(pc.delta(None, 100))

    def test_gate_needs_both_the_percent_and_the_absolute_increase(self):
        base = {"ins": 1000.0, "cpu": 50.0, "rss": 4096.0, "ok": "42"}
        self.assertEqual(pc.gate_failures({"ins": 1005.0, "cpu": 52.0, "rss": 4300.0, "ok": "42"}, base), [])
        self.assertEqual(pc.gate_failures({"ins": 1006.0, "cpu": 54.0, "rss": 4400.0, "ok": "7"}, base),
                         ["ins", "cpu", "rss", "ok"])

    def test_rows_keep_a_case_without_master(self):
        rows = pc.pair_rows({}, {"lisp": {"fib": {"ins": 1.0}}}, {"lisp": {"fib": {"ins": 2.0}}})
        self.assertEqual([(r.suite, r.case, r.master) for r in rows], [("lisp", "fib", {})])

    def test_table_row_and_chart_series(self):
        row = pc.Row("lisp", "fib", {"ins": 4e8, "cpu": 40.0, "rss": 2048.0},
                     {"ins": 2e8, "cpu": 20.0, "rss": 1024.0, "ok": "-"},
                     {"ins": 1e8, "cpu": 30.0, "rss": 1024.0, "ok": "-"})
        self.assertEqual(table.table_row(row),
                         "| lisp | fib | 400.0 | 200.0 | 100.0 | -75.0% | -50.0% | 40.0 | 20.0 | 30.0 | -25.0% "
                         "| +50.0% | 2.0 | 1.0 | 1.0 | -50.0% | +0.0% | igual | reprova CPU |")
        self.assertEqual(charts.series([row], "ins", "base"), [-50.0])


if __name__ == "__main__":
    unittest.main()
