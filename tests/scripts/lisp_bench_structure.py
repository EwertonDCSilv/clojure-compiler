#!/usr/bin/env python3
"""Offline unit contracts for the lisp-bench structural baseline (#492).

Synthetic `objdump` listings, `--ir-stats` JSON and link reports stand in
for compiled programs: a candidate that duplicates a materialization, a
call and a store, or loses a symbol, is rejected; an equal or smaller one
is accepted; `check` never rewrites the baseline.
"""

from pathlib import Path
import sys
import tempfile
import unittest

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "benchmarks" / "lisp"))

import structure  # noqa: E402

BODY = """\
    2000:\tlea    0x10(%rip),%rcx        # 9000 <gc_sp>
    2007:\tmov    %rbx,(%rcx)
    200a:\tlea    0x10(%rip),%rax        # 3000 <cljn_lt>
    2011:\tcall   *%rax
"""

LISTING = f"""
0000000000002000 <user__fib>:
{BODY}    2013:\tret

0000000000002100 <user__-main>:
    2100:\tcall   2000 <user__fib>
    2105:\tret

0000000000002200 <__lambda_3>:
    2200:\tret

0000000000002300 <clojure_core__first>:
    2300:\ttest   $0x1,%rdi
    2307:\tret

0000000000002400 <cljn_lt>:
    2400:\tret
"""

IR_STATS = '{"schema": "clojure-compiler-optimization-stats-v1", "root_stores": 4, "gc_sp_global_stores": 9}'
LINK = "# clojure-native link report v1: kind, name, reason, detail\nmodule\tcore\talways\nmodule\tio\tsymbol\tcljn_x\nmodule\tio\tsymbol\tcljn_y\n"
META = {"toolchain": "rustc 1.0", "target": "x86_64-unknown-linux-gnu", "options": "default"}
LIMITS = {"ins": 0.02, "gc_sp_stores": 0.0, "icall": 0.0, "icall_known": 0.0, "lea_gc": 0.0}


def rows(listing: str = LISTING, ir: str = IR_STATS):
    """The collected rows of program `fib` from the synthetic inputs."""
    return structure.collect("fib", listing, ir, LINK)


class CollectTest(unittest.TestCase):
    """Rows by scope: program functions, lambdas, core, IR and manifest."""

    def setUp(self):
        self.rows = rows()

    def test_program_functions_are_kept_one_by_one(self):
        self.assertEqual(self.rows[("fib", "fn", "user__fib", "gc_sp_stores")], 1)
        self.assertEqual(self.rows[("fib", "fn", "user__-main", "dcall")], 1)

    def test_lambdas_and_core_are_aggregated(self):
        self.assertEqual(self.rows[("fib", "lambda", "-", "ins")], 1)
        self.assertEqual(self.rows[("fib", "core", "-", "tag_tests")], 1)
        self.assertNotIn(("fib", "fn", "clojure_core__first", "ins"), self.rows)

    def test_runtime_symbols_are_excluded(self):
        self.assertFalse(any(key[2] == "cljn_lt" for key in self.rows))

    def test_ir_stats_and_manifest(self):
        self.assertEqual(self.rows[("fib", "ir", "-", "gc_sp_global_stores")], 9)
        self.assertNotIn(("fib", "ir", "-", "schema"), self.rows)
        self.assertEqual(self.rows[("fib", "manifest", "-", "runtime_modules")], 2)


class CheckTest(unittest.TestCase):
    """The comparison against the baseline."""

    def compare(self, current, meta=META):
        return structure.compare((META, rows()), (meta, current), LIMITS)

    def test_equal_candidate_is_accepted(self):
        self.assertTrue(self.compare(rows()).accepted)

    def test_duplicated_materialization_call_and_store_are_rejected(self):
        regressed = rows(LISTING.replace(BODY, BODY + BODY))
        result = self.compare(regressed)
        self.assertFalse(result.accepted)
        metrics = {key[3] for key, _, _ in result.regressions}
        self.assertTrue({"gc_sp_stores", "icall", "icall_known", "lea_gc", "ins"} <= metrics)

    def test_missing_symbol_is_rejected(self):
        result = self.compare(rows(LISTING.replace("<user__-main>", "<user__main2>")))
        self.assertFalse(result.accepted)
        self.assertIn("user__-main", {key[2] for key in result.missing})
        self.assertIn("user__main2", {key[2] for key in result.added})

    def test_increase_within_limit_is_accepted(self):
        current = dict(rows())
        key = ("fib", "core", "-", "ins")
        base = current[key]
        current[key] = base * 1.01
        self.assertTrue(self.compare(current).accepted)

    def test_metric_without_limit_must_not_grow(self):
        current = dict(rows())
        current[("fib", "ir", "-", "root_stores")] += 1
        self.assertFalse(self.compare(current).accepted)

    def test_smaller_candidate_is_accepted_and_reported(self):
        current = dict(rows())
        current[("fib", "fn", "user__fib", "gc_sp_stores")] = 0
        result = self.compare(current)
        self.assertTrue(result.accepted)
        self.assertEqual(len(result.improvements), 1)

    def test_informational_metric_never_rejects(self):
        current = dict(rows())
        current[("fib", "ir", "-", "gc_sp_global_stores")] += 5
        result = structure.compare((META, rows()), (META, current), {**LIMITS, "gc_sp_global_stores": None})
        self.assertTrue(result.accepted)
        self.assertEqual([key[3] for key, _, _ in result.informational], ["gc_sp_global_stores"])

    def test_incompatible_metadata_is_rejected(self):
        result = self.compare(rows(), {**META, "toolchain": "rustc 2.0"})
        self.assertFalse(result.accepted)
        self.assertEqual(result.mismatched, ["toolchain"])

    def test_commit_is_not_compared(self):
        self.assertTrue(self.compare(rows(), {**META, "commit": "abc"}).accepted)


class FilesTest(unittest.TestCase):
    """The TSV format and the CLI, which never rewrites the baseline."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def test_rows_round_trip(self):
        path = self.dir / "rows.tsv"
        structure.write_rows(path, META, rows())
        self.assertEqual(structure.read_rows(path), (META, rows()))

    def test_check_keeps_the_baseline_and_sets_the_exit_status(self):
        baseline, current, metrics = self.dir / "b.tsv", self.dir / "c.tsv", self.dir / "m.tsv"
        structure.write_rows(baseline, META, rows())
        metrics.write_text("# metric\torigin\tunit\tlimit\tdefinition\nins\tasm\tinstr\t0.02\tx\n", encoding="utf-8")
        before = baseline.read_bytes()
        structure.write_rows(current, META, rows())
        report = self.dir / "r.md"
        args = ["check", str(baseline), str(current), "--metrics", str(metrics), "--report", str(report)]
        self.assertEqual(structure.main(args), 0)
        structure.write_rows(current, META, rows(LISTING.replace(BODY, BODY + BODY)))
        self.assertEqual(structure.main(args), 1)
        self.assertEqual(baseline.read_bytes(), before)
        self.assertIn("Rejeitado", report.read_text(encoding="utf-8"))

    def test_metrics_table_reads_limits(self):
        path = self.dir / "m.tsv"
        path.write_text("# metric\torigin\tunit\tlimit\tdefinition\nins\tasm\tinstr\t0.02\tx\nicall\tasm\tcalls\t0\ty\ndcall\tasm\tcalls\t-\tz\n", encoding="utf-8")
        self.assertEqual(structure.read_limits(path), {"ins": 0.02, "icall": 0.0, "dcall": None})


if __name__ == "__main__":
    unittest.main()
