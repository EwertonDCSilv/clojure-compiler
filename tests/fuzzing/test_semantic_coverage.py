"""Contracts for semantic expression production and parent-child coverage."""

import json
from pathlib import Path
import subprocess
import sys
import unittest

from generate import Form
from generate_semantic import call, terminal
from semantic_coverage import measure


SCRIPT = Path(__file__).with_name("semantic_coverage.py")


class SemanticCoverageTests(unittest.TestCase):
    def test_counts_expression_edges_and_excludes_syntax_wrappers(self):
        bindings = Form("vector", children=(terminal("x"), terminal("1")))
        inputs = Form("vector", children=(terminal("x"), terminal("2")))
        fold = call("transduce", call("map", terminal("inc")), terminal("+"), terminal("0"), inputs)
        case = call("let", bindings, call("if", call("zero?", terminal("x")), fold, terminal("3")))
        report = measure([(17, case)], 2)
        productions = {row["production"]: row for row in report["productions"]}
        pairs = {(row["parent"], row["child"]): row for row in report["pairs"]}
        self.assertEqual(len(productions), 8)
        self.assertEqual(len(pairs), 48)
        self.assertEqual(productions["literal"]["occurrences"], 3)
        self.assertEqual(productions["local"]["occurrences"], 2)
        self.assertEqual(productions["+"]["occurrences"], 0)
        self.assertIsNone(productions["+"]["first_index"])
        self.assertEqual(
            {pair for pair, row in pairs.items() if row["occurrences"]},
            {("let", "literal"), ("let", "if"), ("if", "local"), ("if", "transduce"),
             ("if", "literal"), ("transduce", "literal"), ("transduce", "local")},
        )
        self.assertEqual(pairs["if", "transduce"]["first_index"], 17)

    def test_cli_is_stable_and_replay_retains_the_original_index(self):
        command = [sys.executable, str(SCRIPT), "--seed", "19", "--max-depth", "0", "--case", "37"]
        first = subprocess.run(command, capture_output=True, timeout=5)
        self.assertEqual(first.returncode, 0, first.stderr)
        second = subprocess.run(command, capture_output=True, timeout=5, check=True)
        self.assertEqual(first.stdout, second.stdout)
        report = json.loads(first.stdout)
        self.assertEqual(report["semantic_version"], 1)
        self.assertEqual(report["first_index"], 37)
        self.assertEqual(report["case_count"], 1)
        self.assertEqual(len(report["productions"]), 6)
        self.assertEqual(len(report["pairs"]), 24)
        (observed,) = [row for row in report["productions"] if row["occurrences"]]
        self.assertEqual(observed, {"production": "literal", "occurrences": 1, "first_index": 37})
        self.assertTrue(all(row["occurrences"] == 0 for row in report["pairs"]))
