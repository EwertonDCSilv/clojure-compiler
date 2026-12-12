"""Executable contracts for bounded and replayable integer expressions."""

import json
from pathlib import Path
import subprocess
import sys
import unittest

from generate import Pcg32
from generate_semantic import Generator


SCRIPT = Path(__file__).with_name("generate_semantic.py")


def generate(*arguments):
    """Invoke the public generator and preserve its byte-level replay evidence."""
    return subprocess.run(
        [sys.executable, str(SCRIPT), *arguments], capture_output=True, timeout=10,
    )


def syntax_extent(form):
    """Count rendered forms and nesting independently of the generator's accounting."""
    if not form.children:
        return 1, 0
    children = [syntax_extent(child) for child in form.children]
    return 1 + sum(nodes for nodes, _ in children), 1 + max(depth for _, depth in children)


class SemanticGeneratorTests(unittest.TestCase):
    def test_replay_and_integer_contract(self):
        corpus = generate("--seed", "17", "--cases", "96")
        self.assertEqual(corpus.returncode, 0, corpus.stderr)
        lines = corpus.stdout.splitlines(keepends=True)
        self.assertEqual(len(lines), 96)
        records = [json.loads(line) for line in lines]
        self.assertEqual(len({record["case_id"] for record in records}), 96)
        self.assertTrue(all(type(record["expected_value"]) is int for record in records))
        for production in ("(let ", "(if ", "(+ ", "(- "):
            self.assertTrue(any(production in record["source"] for record in records))
        replay = generate("--seed", "17", "--case", "23")
        self.assertEqual(replay.returncode, 0, replay.stderr)
        self.assertEqual(replay.stdout, lines[23])

    def test_root_limits_produce_literals(self):
        for arguments in (("--max-depth", "0"), ("--max-nodes", "1")):
            with self.subTest(arguments=arguments):
                corpus = generate("--cases", "12", *arguments)
                self.assertEqual(corpus.returncode, 0, corpus.stderr)
                for line in corpus.stdout.splitlines():
                    record = json.loads(line)
                    self.assertEqual(int(record["source"]), record["expected_value"])

    def test_invalid_bounds_are_usage_errors(self):
        for arguments in (("--max-nodes", "0"), ("--case", "-1"), ("--cases", "0")):
            with self.subTest(arguments=arguments):
                result = generate(*arguments)
                self.assertEqual(result.returncode, 2, result.stderr)
                self.assertIn(b"must be between", result.stderr)
                self.assertEqual(result.stdout, b"")


    def test_nested_syntax_respects_both_limits(self):
        for max_depth in (1, 2, 5):
            for budget in (4, 6, 7, 17):
                for index in range(48):
                    with self.subTest(max_depth=max_depth, budget=budget, index=index):
                        expression = Generator(Pcg32(17, index)).expression(max_depth, budget, {})
                        nodes, depth = syntax_extent(expression.form)
                        self.assertEqual(expression.nodes, nodes)
                        self.assertLessEqual(nodes, budget)
                        self.assertLessEqual(depth, max_depth)
