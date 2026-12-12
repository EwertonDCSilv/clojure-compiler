"""Structural and replay contracts for the deterministic reader generator."""

import hashlib
import json
import subprocess
import sys
import unittest
from pathlib import Path

import generate


class GeneratorTest(unittest.TestCase):
    def test_pcg32_matches_reference_vector(self):
        rng = generate.Pcg32(42, 54)
        expected = [0xA15C02B7, 0x7B47F409, 0xBA1D3330, 0x83D2F293, 0xBFA4784B]
        self.assertEqual([rng.next() for _ in expected], expected)

    def test_case_can_be_replayed_without_generating_earlier_cases(self):
        config = generate.Config(seed=42, max_depth=4, max_nodes=20, max_collection_size=3)
        cases = [generate.generate_case(config, index) for index in range(16)]
        self.assertGreater(len({case.source for case in cases}), 1)
        for index in reversed(range(16)):
            self.assertEqual(generate.generate_case(config, index), cases[index])

    def test_replay_id_changes_with_limits(self):
        first = generate.generate_case(generate.Config(max_depth=1), 0)
        second = generate.generate_case(generate.Config(max_depth=2), 0)
        self.assertNotEqual(first.record()["case_id"], second.record()["case_id"])

    def test_invalid_limits_are_rejected(self):
        for field, value in [("seed", -1), ("max_depth", 33), ("max_nodes", 0),
                             ("max_collection_size", 65)]:
            with self.subTest(field=field):
                with self.assertRaises(ValueError):
                    generate.Config(**{field: value})
        with self.assertRaises(ValueError):
            generate.generate_case(generate.Config(), -1)

    def test_structural_budgets_and_distinct_keys(self):
        for config in [
            generate.Config(seed=42, max_depth=0, max_nodes=1, max_collection_size=0),
            generate.Config(seed=42, max_depth=2, max_nodes=6, max_collection_size=2),
            generate.Config(seed=42, max_depth=6, max_nodes=70, max_collection_size=4),
        ]:
            for index in range(128):
                form = generate.generate_case(config, index).form
                self.assertLessEqual(self.check_form(form, config, 0), config.max_nodes)

    def test_v2_prefixes_can_nest_within_the_ast_budget(self):
        config = generate.Config(grammar_version=2, max_depth=3, max_nodes=12)
        productions = set()

        def visit(form):
            productions.add(form.production)
            for child in form.children:
                visit(child)

        for index in range(128):
            case = generate.generate_case(config, index)
            self.assertEqual(case.record()["grammar_version"], 2)
            self.assertEqual(case.record()["generator_version"], 2)
            self.assertLessEqual(self.check_form(case.form, config, 0), config.max_nodes)
            visit(case.form)
        self.assertTrue({"quote", "deref", "var-quote", "metadata-vector"} <= productions)

    def test_v2_cli_replay_does_not_change_v1(self):
        script = Path(__file__).with_name("generate.py")
        args = [sys.executable, str(script), "--seed", "42", "--case", "3"]
        v1 = subprocess.check_output(args)
        self.assertEqual(subprocess.check_output([*args, "--grammar-version", "1"]), v1)
        v2 = subprocess.check_output([*args, "--grammar-version", "2"])
        self.assertNotEqual(v1, v2)
        corpus = subprocess.check_output([
            sys.executable, str(script), "--seed", "42", "--grammar-version", "2", "--cases", "8",
        ])
        self.assertEqual(
            hashlib.sha256(corpus).hexdigest(),
            "e7639b8074d13f78989a3bee01459af30b85dd787086584863af4c93c5d9ac72",
        )
        self.assertEqual(v2, corpus.splitlines(keepends=True)[3])

    def test_fixed_arity_prefix_is_independent_of_collection_width(self):
        config = generate.Config(
            grammar_version=2, max_depth=1, max_nodes=2, max_collection_size=0,
        )
        prefixes = set()
        for index in range(64):
            form = generate.generate_case(config, index).form
            if form.production in {"quote", "deref", "var-quote"}:
                prefixes.add(form.production)
            self.assertLessEqual(self.check_form(form, config, 0), config.max_nodes)
        self.assertEqual(prefixes, {"quote", "deref", "var-quote"})

    def check_form(self, form, config, depth):
        self.assertLessEqual(depth, config.max_depth)
        if form.production == "map":
            self.assertEqual(len(form.children) % 2, 0)
            keys = form.children[::2]
            self.assertEqual(len(keys), len({key.text for key in keys}))
            self.assertLessEqual(len(keys), config.max_collection_size)
        elif form.production in {"quote", "deref", "var-quote"}:
            self.assertEqual(len(form.children), 1)
            if form.production == "var-quote":
                self.assertIn(form.children[0].text, ("symbol", "scope/name"))
        else:
            self.assertLessEqual(len(form.children), config.max_collection_size)
        if form.production == "set":
            self.assertEqual(len(form.children), len({child.text for child in form.children}))
        return 1 + sum(self.check_form(child, config, depth + 1) for child in form.children)

    def test_cli_replay_matches_corpus_bytes(self):
        script = Path(__file__).with_name("generate.py")
        args = [sys.executable, str(script), "--seed", "42"]
        corpus = subprocess.check_output([*args, "--cases", "8"]).splitlines(keepends=True)
        self.assertEqual(
            hashlib.sha256(b"".join(corpus)).hexdigest(),
            "2fed73f0c2a5b9b8ce765cee801a45a5425113f0e39c0fd4610b0772b92893b6",
        )
        self.assertEqual(subprocess.check_output([*args, "--case", "3"]), corpus[3])
        self.assertNotIn(b"\r", corpus[3])
        case = json.loads(corpus[3])
        self.assertEqual((case["grammar_version"], case["generator_version"]), (1, 1))
        self.assertEqual(case["index"], 3)
