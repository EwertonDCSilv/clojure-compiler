"""Contracts for bounded scheduling of generated semantic cases."""

import json
from pathlib import Path
import subprocess
import sys
import unittest

from coverage_selection import Candidate, prioritize


SCRIPT = Path(__file__).with_name("coverage_selection.py")


class CoverageSelectionTests(unittest.TestCase):
    def test_prioritizes_new_pairs_then_productions_then_index(self):
        candidates = [
            Candidate(0, {"literal"}, set()),
            Candidate(3, {"let", "local"}, {("let", "local")}),
            Candidate(2, {"let", "local"}, {("let", "local")}),
            Candidate(1, {"literal", "+"}, {("+", "literal")}),
        ]
        self.assertEqual(prioritize(candidates, 4), [1, 2, 0, 3])

    def test_cli_preserves_budget_and_is_deterministic(self):
        command = [sys.executable, str(SCRIPT), "--semantic-version", "2",
                   "--seed", "42", "--guided-pool", "128", "--cases", "8"]
        result = subprocess.run(command, capture_output=True, timeout=10)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout, subprocess.check_output(command, timeout=10))
        report = json.loads(result.stdout)
        self.assertEqual(len(set(report["indices"])), 8)
        self.assertTrue(all(0 <= index < 128 for index in report["indices"]))
        self.assertGreater(report["guided"]["pairs"], report["prefix"]["pairs"])
        self.assertLessEqual(report["guided"]["pairs"], 48)

    def test_case_replay_cannot_select_a_pool(self):
        result = subprocess.run(
            [sys.executable, str(SCRIPT), "--case", "2", "--guided-pool", "16"],
            capture_output=True, timeout=10,
        )
        self.assertEqual(result.returncode, 2)
        self.assertIn(b"--case", result.stderr)
