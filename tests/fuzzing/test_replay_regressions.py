"""Contracts for the versioned integer regression corpus."""

import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from generate import Config
from generate_semantic import case_record, generate_expression
from replay_regressions import assess, read_cases


SCRIPT = Path(__file__).with_name("replay_regressions.py")


class RegressionCorpusTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.corpus = Path(temporary.name) / "regressions.json"
        config = Config()
        original = case_record(config, 0, generate_expression(config, 0))
        self.entry = {
            "id": "lexical-addition", "issue": 779, "origin": original,
            "form": ["let", {"vector": ["x", 3]}, ["+", "x", 0]],
            "expected_value": 3,
        }

    def save(self, entries, version=1):
        self.corpus.write_text(json.dumps({"version": version, "cases": entries}))

    def test_decodes_closed_form_and_keeps_original_replay(self):
        self.save([self.entry])
        (case,) = read_cases(self.corpus)
        self.assertEqual(case["source"], "(let [x 3] (+ x 0))")
        self.assertEqual(case["expected_value"], 3)
        self.assertEqual(case["origin"], self.entry["origin"])

    def test_rejects_duplicate_ids_unbound_forms_and_oracle_drift(self):
        for entries, reason in (
            ([self.entry, self.entry], "duplicado"),
            ([{**self.entry, "form": ["+", "x", 0]}], "expressão inteira"),
            ([{**self.entry, "form": ["println", 3]}], "expressão inteira"),
            ([{**self.entry, "expected_value": 4}], "valor esperado"),
            ([{**self.entry, "origin": {**self.entry["origin"], "source": "0"}}], "origem"),
        ):
            with self.subTest(reason=reason):
                self.save(entries)
                with self.assertRaisesRegex(ValueError, reason):
                    read_cases(self.corpus)

    def test_offline_check_and_single_case_selection(self):
        self.save([self.entry])
        command = [sys.executable, str(SCRIPT), "--corpus", str(self.corpus), "--check", "--case"]
        success = subprocess.run([*command, "lexical-addition"], capture_output=True, timeout=5)
        self.assertEqual(success.returncode, 0, success.stderr)
        missing = subprocess.run([*command, "missing"], capture_output=True, timeout=5)
        self.assertEqual(missing.returncode, 2)
        self.assertIn(b"missing", missing.stderr)
        self.save([self.entry], version=True)
        with self.assertRaisesRegex(ValueError, "versão"):
            read_cases(self.corpus)


    def test_v2_transducer_fixture_requires_v2_origin(self):
        form = ["transduce", ["map", "inc"], "+", 0, {"vector": [3, -2]}]
        entry = {**self.entry, "form": form}
        self.save([entry])
        with self.assertRaisesRegex(ValueError, "expressão inteira"):
            read_cases(self.corpus)
        config = Config()
        entry["origin"] = case_record(config, 0, generate_expression(config, 0, 2), 2)
        self.save([entry])
        (case,) = read_cases(self.corpus)
        self.assertEqual(case["source"], "(transduce (map inc) + 0 [3 -2])")
        self.assertEqual(case["expected_value"], 3)


    def test_known_rejection_must_still_match_its_diagnostic(self):
        expected = {"engine": "native", "diagnostic": "unresolved"}
        case = {"expected_value": 3, "known_rejection": expected}
        report = {
            "case": case, "result": "acceptance-mismatch",
            "native": {"status": "nonzero-exit", "stderr": "unresolved [0:1..2]"},
            "jvm": {"status": "accepted", "stderr": ""}, "jvm_value": 3, "native_value": None,
        }
        self.assertEqual(assess(report)["result"], "known-rejection")
        self.assertEqual(assess({**report, "jvm_value": 4})["result"], "known-rejection-changed")
        self.assertEqual(assess({**report, "result": "equivalent"})["result"], "known-rejection-resolved")

    def test_compiled_rejection_is_bound_to_a_phase(self):
        signature = {"engine": "native", "stage": "build", "diagnostic": "unresolved"}
        self.save([{**self.entry, "native_mode": "build", "known_rejection": signature}])
        (case,) = read_cases(self.corpus)
        report = {
            "case": case, "result": "acceptance-mismatch", "native_stage": "build",
            "native": {"status": "nonzero-exit", "stderr": "unresolved"},
            "jvm": {"status": "accepted", "stderr": ""}, "jvm_value": 3, "native_value": None,
        }
        self.assertEqual(assess(report)["result"], "known-rejection")
        self.assertEqual(assess({**report, "native_stage": "execute"})["result"], "known-rejection-changed")

    def test_profile_fixture_rebuilds_wrapper_from_inner_ast(self):
        entry = {
            **self.entry, "core_profile": "composition", "profile_version": 1,
            "native_mode": "build", "form": 4, "expected_value": 5,
        }
        self.save([entry])
        (case,) = read_cases(self.corpus)
        self.assertEqual(case["source"], "(transduce (comp (map inc) (take 1)) + 0 [4 9])")
        self.assertEqual(case["expected_value"], 5)
        self.save([{**entry, "expected_value": 4}])
        with self.assertRaisesRegex(ValueError, "valor esperado"):
            read_cases(self.corpus)
