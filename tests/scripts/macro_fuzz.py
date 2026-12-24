#!/usr/bin/env python3
"""Offline unit contracts for the macroexpansion fuzzer (#1202).

Covers the pure layers: rendering and sizing trees, deterministic generation
and case seeds, the program shape, output parsing, the divergence test and
shrinking with a stand-in predicate. Nothing here runs an engine.
"""

import importlib.util
from pathlib import Path
import random
import sys
import tempfile
import unittest

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "macro_fuzz"))

import engines  # noqa: E402
import grammar  # noqa: E402
import shrink  # noqa: E402
from grammar import hmap, lst, vec  # noqa: E402


def load_driver():
    """The `scripts/fuzz-macroexpand.py` module, whose name has a hyphen."""
    spec = importlib.util.spec_from_file_location("fuzz_macroexpand", ROOT / "scripts" / "fuzz-macroexpand.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


DRIVER = load_driver()


def contains(tree, atom):
    """Whether `atom` occurs in `tree`."""
    if isinstance(tree, str):
        return tree == atom
    return any(contains(item, atom) for item in tree.items)


class GrammarTest(unittest.TestCase):
    def test_render_prints_each_kind_with_its_delimiters(self):
        tree = lst("let", vec("a", "1"), hmap(":k", lst("inc", "a")))
        self.assertEqual(grammar.render(tree), "(let [a 1] {:k (inc a)})")
        self.assertEqual(grammar.size(tree), 10)

    def test_generation_is_deterministic_per_seed(self):
        first = DRIVER.expressions(7, 12, 4)
        self.assertEqual(first, DRIVER.expressions(7, 12, 4))
        self.assertNotEqual(first, DRIVER.expressions(8, 12, 4))

    def test_top_level_expressions_always_use_a_macro(self):
        generator = grammar.Generator(random.Random(3), 3)
        for _ in range(200):
            self.assertIsInstance(generator.expression(), grammar.Form)

    def test_depth_limit_bounds_the_tree(self):
        generator = grammar.Generator(random.Random(5), 1)
        self.assertTrue(all(grammar.size(generator.expression()) < 80 for _ in range(100)))

    def test_program_prints_each_result_under_its_id(self):
        source = grammar.program([lst("+", "1", "2"), "nil"])
        self.assertIn("(println 0 (fuzz-show (fn [] (+ 1 2))))", source)
        self.assertIn("(println 1 (fuzz-show (fn [] nil)))", source)
        self.assertIn('(catch Exception _ ":throws")', source)


class DriverTest(unittest.TestCase):
    def test_case_seeds_are_fixed_splitmix_values(self):
        self.assertEqual(DRIVER.case_seed(0, 0), DRIVER.case_seed(0, 0))
        self.assertNotEqual(DRIVER.case_seed(0, 0), DRIVER.case_seed(0, 1))
        self.assertEqual(DRIVER.case_seed(0, 0), 0xE220A8397B1DCDAF)

    def test_record_writes_a_draft_fixture(self):
        outcomes = {"jvm": engines.Outcome({0: "1"}), "aot": engines.Outcome({0: "2"}),
                    "bootstrap": engines.Outcome({}, "exit 1")}
        with tempfile.TemporaryDirectory() as out:
            directory = DRIVER.record(Path(out), "00ff-3", lst("inc", "0"), outcomes)
            self.assertEqual((directory / "expected.stdout").read_text(), "0 1\n")
            self.assertIn("aot: 2", (directory / "outcomes.txt").read_text())
            draft = (directory / "case.toml.draft").read_text()
            self.assertIn('id = "b.macros.fuzz_00ff_3"', draft)
            self.assertIn("bootstrap exit 1", draft)


class FakeEngines:
    """Engines whose AOT side prints nothing for any program holding `case`
    and the JVM side prints nothing for a program holding `nil`."""

    def run(self, source):
        jvm = {} if "nil" in source.split("(fn [] ", 1)[1] else {0: "1"}
        aot = {} if "case" in source else {0: "1"}
        return {"jvm": engines.Outcome(jvm), "aot": engines.Outcome(aot)}


class SignatureTest(unittest.TestCase):
    def test_same_divergence_rejects_a_reduction_that_breaks_another_engine(self):
        check = DRIVER.same_divergence(FakeEngines(), frozenset({"aot"}))
        self.assertTrue(check(lst("case", "1", "1", "2")))
        self.assertFalse(check(lst("case", "nil", "1", "2")))
        self.assertFalse(check(lst("inc", "1")))


class EnginesTest(unittest.TestCase):
    def test_parse_lines_keeps_only_id_lines(self):
        self.assertEqual(engines.parse_lines("0 1\nnoise\n12 [1 2]\n"), {0: "1", 12: "[1 2]"})

    def test_divergent_ids_count_a_missing_result(self):
        outcomes = {"jvm": engines.Outcome({0: "1", 1: "2", 2: "3"}),
                    "aot": engines.Outcome({0: "1", 1: "5"}, "exit 1")}
        self.assertEqual(engines.divergent_ids(outcomes, range(3)), [1, 2])

    def test_parse_lines_names_every_printed_function_alike(self):
        stdout = '0 #object[clojure.core$inc 0x1 "clojure.core$inc@1"]\n1 #<fn>\n2 [#<native inc>]\n'
        self.assertEqual(engines.parse_lines(stdout), {0: "#fn", 1: "#fn", 2: "[#fn]"})

    def test_absent_names_the_engines_without_a_result(self):
        outcomes = {"jvm": engines.Outcome({0: "1"}), "aot": engines.Outcome({}, "build exit 1")}
        self.assertEqual(engines.absent(outcomes, 0), frozenset({"aot"}))

    def test_names_skip_the_jvm_without_a_classpath(self):
        self.assertEqual(engines.Engines(Path("x"), None).names(), ["aot", "bootstrap"])
        self.assertEqual(engines.Engines(Path("x"), "cp").names(), ["jvm", "aot", "bootstrap"])


class ShrinkTest(unittest.TestCase):
    def test_candidates_are_one_step_reductions(self):
        found = list(shrink.candidates(lst("+", "1", lst("case", "x", "2"))))
        self.assertEqual(found[:2], ["0", "nil"])
        self.assertIn(lst("case", "x", "2"), found)
        self.assertIn(lst("+", "1"), found)
        self.assertIn(lst("+", "1", "0"), found)
        self.assertEqual(list(shrink.candidates("1")), [])

    def test_shrink_reaches_a_local_minimum_that_still_diverges(self):
        tree = lst("+", lst("let", vec("a", "1"), lst("case", "a", "1", "2", "3")), "4")
        smallest, spent = shrink.shrink(tree, lambda t: contains(t, "case"), budget=200)
        self.assertTrue(contains(smallest, "case"))
        self.assertLess(grammar.size(smallest), grammar.size(tree))
        self.assertGreater(spent, 0)
        reduced = [c for c in shrink.candidates(smallest) if grammar.size(c) < grammar.size(smallest)]
        self.assertFalse(any(contains(c, "case") for c in reduced))

    def test_candidates_never_shrink_to_a_list_head(self):
        found = list(shrink.candidates(lst("when", "true", lst("inc", "1"))))
        self.assertNotIn("when", found)
        self.assertNotIn("inc", found)

    def test_shrink_stops_at_the_budget(self):
        tree = lst("+", "1", lst("inc", "2"))
        smallest, spent = shrink.shrink(tree, lambda t: False, budget=2)
        self.assertEqual(smallest, tree)
        self.assertEqual(spent, 2)


if __name__ == "__main__":
    unittest.main()
