"""Contracts for reducing only reproducible semantic value divergences."""

import unittest

from generate import Config, Form
from generate_semantic import call, generate_expression, terminal
from shrink_semantic import evaluate, shrink


def original_form():
    """Build an expression with a bound name and an arithmetic failure site."""
    bindings = Form("vector", children=(terminal("x"), terminal("9")))
    return call("let", bindings, call("+", terminal("x"), terminal("7")))


def failure(case):
    """Simulate a Native arithmetic bug that applies whenever addition remains."""
    expected = case["expected_value"]
    wrong = "(+ " in case["source"]
    return {
        "case": case,
        "result": "value-mismatch" if wrong else "equivalent",
        "native_value": expected + int(wrong),
        "jvm_value": expected,
    }


class SemanticShrinkerTests(unittest.TestCase):
    def test_reduction_recomputes_oracle_and_preserves_divergence(self):
        form = original_form()
        case = {"source": form.render(), "expected_value": 16, "case_id": "replay"}
        result = shrink(form, case, failure, 32)
        self.assertEqual(result, shrink(form, case, failure, 32))
        self.assertEqual(result["original"]["case"], case)
        self.assertEqual(result["reduced"]["case"], {"source": "(+ 0 0)", "expected_value": 0})
        self.assertEqual(result["reduced_form"], ["+", 0, 0])
        self.assertEqual(result["reduced"]["native_value"], 1)
        self.assertEqual(result["status"], "reduced")

    def test_attempt_limit_and_equivalent_input(self):
        form = original_form()
        case = {"source": form.render(), "expected_value": 16}
        result = shrink(form, case, failure, 1)
        self.assertEqual(result["attempts"], 1)
        self.assertEqual(result["status"], "unchanged")
        def matching(case):
            return {"case": case, "result": "equivalent"}

        report = shrink(form, case, matching, 32)
        self.assertEqual(report["attempts"], 0)
        self.assertEqual(report["status"], "not-value-divergence")

    def test_does_not_switch_the_engine_with_the_wrong_value(self):
        form = original_form()
        case = {"source": form.render(), "expected_value": 16}

        def swapped(candidate):
            expected = candidate["expected_value"]
            return {
                "case": candidate,
                "result": "value-mismatch",
                "native_value": expected + int(candidate is case),
                "jvm_value": expected + int(candidate is not case),
            }

        result = shrink(form, case, swapped, 32)
        self.assertEqual(result["status"], "unchanged")
        self.assertEqual(result["original"], result["reduced"])


    def test_reduction_oracle_matches_generated_lexical_expressions(self):
        config = Config(seed=19, max_depth=8, max_nodes=256)
        for version in (1, 2):
            for index in range(128):
                with self.subTest(version=version, index=index):
                    expression = generate_expression(config, index, version)
                    self.assertEqual(evaluate(expression.form, {}), expression.value)

    def test_reduction_oracle_rejects_unbound_names_in_dead_branches(self):
        expression = call("if", call("zero?", terminal("0")), terminal("1"), terminal("x"))
        with self.assertRaises(ValueError):
            evaluate(expression, {})


    def test_transducer_shrinks_to_empty_vector_and_preserves_failure(self):
        vector = Form("vector", children=(terminal("3"), terminal("-2")))
        form = call("transduce", call("map", terminal("inc")), terminal("+"), terminal("0"), vector)
        case = {"source": form.render(), "expected_value": 3}

        def observe(candidate):
            expected = candidate["expected_value"]
            wrong = candidate["source"].startswith("(transduce")
            return {"case": candidate, "result": "value-mismatch" if wrong else "equivalent",
                    "native_value": expected + int(wrong), "jvm_value": expected}

        result = shrink(form, case, observe, 16)
        self.assertEqual(result["status"], "reduced")
        self.assertEqual(result["reduced_form"], ["transduce", ["map", "inc"], "+", 0, {"vector": []}])
        self.assertEqual(result["reduced"]["case"]["expected_value"], 0)

    def test_rejection_shrink_preserves_engine_and_diagnostic(self):
        fold = call("transduce", call("map", terminal("inc")), terminal("+"), terminal("0"),
                    Form("vector", children=(terminal("7"),)))
        form = call("+", terminal("2"), fold)
        original = {"source": form.render(), "expected_value": 10}

        def observe(case):
            source = case["source"]
            rejected = "(transduce " in source
            return {
                "case": case, "result": "acceptance-mismatch" if rejected else "equivalent",
                "native": {
                    "status": "nonzero-exit" if rejected else "accepted",
                    "stderr": f"erro: símbolo não resolvido: transduce [0:{len(source)}..99]\n",
                },
                "jvm": {"status": "accepted", "stderr": ""},
                "jvm_value": case["expected_value"], "native_value": None,
            }

        report = shrink(form, original, observe, 32)
        self.assertEqual(report["status"], "reduced")
        self.assertEqual(report["reduced"]["case"]["source"], "(transduce (map inc) + 0 [])")
