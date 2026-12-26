#!/usr/bin/env python3
"""Offline unit contracts for the lisp-bench A/B gate (#1159).

A synthetic candidate slower in one case must be rejected and an equal one
accepted; the milestone targets (D16) are checked in instructions against
SBCL generic, and time is reported without deciding (D15). Nothing here
runs a benchmark.
"""

from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "benchmarks" / "lisp"))

import gate  # noqa: E402
import report  # noqa: E402

PROGRAMS = [
    report.Program("fib", True, True, "Fibonacci"),
    report.Program("hmap", False, True, "hash map"),
    report.Program("nbody", True, False, "n-body"),
]

MILESTONES = """\
# milestone\tgeomean\tworst
ML0\t-\t-
ML1\t5.14\t25.7
ML2\t-\t-
ML5\t2.14\t3.43
"""


def raw_rows(candidate_factor: dict[str, float], time_factor: float = 1.0) -> str:
    """A raw A/B TSV with three pairs per program: control at a fixed count
    with 0.1% jitter, the candidate scaled by `candidate_factor`, and one
    SBCL sample at a quarter of the control count."""
    base = {"fib": 400_000, "hmap": 100_000, "nbody": 800_000}
    lines = ["name\tside\tpair\tinstructions\ttask_clock_ms"]
    for name, count in base.items():
        factor = candidate_factor.get(name, 1.0)
        for pair, jitter in enumerate((1.0, 1.001, 0.999), start=1):
            lines.append(f"{name}\tcontrol\t{pair}\t{count * jitter:.0f}\t{count / 1e4 * jitter:.3f}")
            lines.append(
                f"{name}\tcandidate\t{pair}\t{count * factor * jitter:.0f}\t"
                f"{count / 1e4 * time_factor * jitter:.3f}"
            )
        lines.append(f"{name}\tsbcl\t1\t{count / 4:.0f}\t{count / 4e4:.3f}")
    return "\n".join(lines) + "\n"


class GateTest(unittest.TestCase):
    """The per-case verdicts, the milestone check and the exit status."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name)
        self.milestones = gate.read_milestones(self.write("milestones.tsv", MILESTONES))

    def tearDown(self):
        self.tmp.cleanup()

    def write(self, name: str, text: str) -> Path:
        path = self.dir / name
        path.write_text(text, encoding="utf-8")
        return path

    def samples(self, factors: dict[str, float], time_factor: float = 1.0):
        return gate.read_ab(self.write("raw.tsv", raw_rows(factors, time_factor)))

    def test_equal_candidate_is_accepted(self):
        verdict = gate.evaluate(self.samples({}), PROGRAMS, None, self.milestones)
        self.assertTrue(verdict.accepted)
        self.assertEqual(verdict.regressions, [])

    def test_candidate_slower_in_one_case_is_rejected(self):
        verdict = gate.evaluate(self.samples({"hmap": 1.05}), PROGRAMS, None, self.milestones)
        self.assertFalse(verdict.accepted)
        self.assertEqual(verdict.regressions, ["hmap"])

    def test_change_within_noise_is_accepted(self):
        verdict = gate.evaluate(self.samples({"fib": 1.0015}), PROGRAMS, None, self.milestones)
        self.assertTrue(verdict.accepted)

    def test_faster_candidate_is_accepted(self):
        verdict = gate.evaluate(self.samples({"nbody": 0.8}), PROGRAMS, None, self.milestones)
        self.assertTrue(verdict.accepted)

    def test_slower_time_alone_does_not_reject(self):
        verdict = gate.evaluate(self.samples({}, time_factor=1.5), PROGRAMS, None, self.milestones)
        self.assertTrue(verdict.accepted)
        self.assertIn("fib", verdict.time_regressions)

    def test_paired_ratio_interval(self):
        cases = gate.case_ratios(self.samples({"fib": 1.1}), "fib", "instructions")
        self.assertAlmostEqual(cases.median, 1.1, places=6)
        self.assertLessEqual(cases.low, cases.median)
        self.assertGreaterEqual(cases.high, cases.median)

    def test_milestone_met_in_instructions(self):
        verdict = gate.evaluate(self.samples({}), PROGRAMS, "ML1", self.milestones)
        self.assertTrue(verdict.milestone_met)
        self.assertAlmostEqual(verdict.sbcl_geomean, 4.0, places=2)

    def test_milestone_missed_rejects(self):
        verdict = gate.evaluate(self.samples({}), PROGRAMS, "ML5", self.milestones)
        self.assertFalse(verdict.milestone_met)
        self.assertFalse(verdict.accepted)

    def test_no_worse_milestone_uses_control(self):
        slower = gate.evaluate(self.samples({"fib": 1.01, "hmap": 1.01}), PROGRAMS, "ML2", self.milestones)
        self.assertFalse(slower.milestone_met)
        equal = gate.evaluate(self.samples({}), PROGRAMS, "ML2", self.milestones)
        self.assertTrue(equal.milestone_met)

    def test_partial_baseline_cannot_meet_a_milestone(self):
        samples = {k: v for k, v in self.samples({}).items() if k[0] != "hmap"}
        verdict = gate.evaluate(samples, PROGRAMS, "ML1", self.milestones)
        self.assertFalse(verdict.milestone_met)
        self.assertEqual(verdict.baseline_missing, ["hmap"])
        self.assertIn("não conferido", "\n".join(gate.milestone_lines(verdict)))

    def test_suite_without_sbcl_or_baseline_omits_the_milestone_lines(self):
        others = [report.Program(p.name, p.has_c, False, p.description) for p in PROGRAMS]
        samples = {k: v for k, v in self.samples({}).items() if k[1] != "sbcl"}
        verdict = gate.evaluate(samples, others, None, self.milestones)
        self.assertEqual(gate.milestone_lines(verdict), [])

    def test_unknown_milestone_is_an_error(self):
        with self.assertRaises(KeyError):
            gate.evaluate(self.samples({}), PROGRAMS, "ML9", self.milestones)

    def test_report_names_the_verdict_and_embeds_cormen(self):
        verdict = gate.evaluate(self.samples({"hmap": 1.05}), PROGRAMS, "ML1", self.milestones)
        text = gate.render(verdict, {"controle": "abc"}, "## Cormen\n\nok\n")
        self.assertIn("**Rejeitado**", text)
        self.assertIn("| `hmap` | 1.050× |", text)
        self.assertIn("## Cormen", text)

    def test_main_exit_status(self):
        programs = self.write("programs.tsv", "fib\tyes\tyes\tF\nhmap\tno\tyes\tH\nnbody\tyes\tno\tN\n")
        milestones = self.write("m.tsv", MILESTONES)
        out = self.dir / "ab.md"
        equal = self.write("eq.tsv", raw_rows({}))
        slower = self.write("slow.tsv", raw_rows({"hmap": 1.05}))
        args = [str(programs), str(out), "--milestones", str(milestones)]
        self.assertEqual(gate.main([str(equal), *args]), 0)
        self.assertEqual(gate.main([str(slower), *args]), 1)
        self.assertIn("Rejeitado", out.read_text(encoding="utf-8"))
        self.assertTrue(out.read_text(encoding="utf-8").startswith("# lisp-bench A/B"))
        gate.main([str(equal), *args, "--suite", "rewrite-clj"])
        self.assertTrue(out.read_text(encoding="utf-8").startswith("# rewrite-clj A/B: **Aceito**"))


class CompareScriptTest(unittest.TestCase):
    """compare.sh refuses a self-comparison unless it is an explicit A/A."""

    SCRIPT = ROOT / "benchmarks" / "lisp" / "compare.sh"

    def run_script(self, *args):
        return subprocess.run([str(self.SCRIPT), *args], capture_output=True, text=True, timeout=30)

    def test_same_compiler_and_flags_is_refused(self):
        done = self.run_script("--control-compiler", "/bin/true", "--candidate-compiler", "/bin/true")
        self.assertEqual(done.returncode, 2)
        self.assertIn("--aa", done.stderr)

    def test_candidate_defaults_to_the_repository_build(self):
        done = self.run_script("--help")
        self.assertIn("--candidate-compiler PATH  compilador candidato (padrão target/release/clojure-native)", done.stdout)


if __name__ == "__main__":
    unittest.main()
