"""Contracts for replayable reader reductions that preserve grammar rules."""

from dataclasses import replace
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from generate import Config, Form, generate_case
from run_readers import Outcome
from shrink_reader import alternatives, load_replay, observe_case, replay_steps, shrink


def token(text):
    return Form("terminal", text)


class ReaderShrinkTests(unittest.TestCase):
    def test_map_pairs_and_fixed_arity_prefixes(self):
        form = Form("map", children=(token(":k0"), Form("quote", children=(token("0"),)),
                                     token(":k1"), token("1")))
        sources = [candidate.render(2) for candidate in alternatives(form, 2)]
        self.assertIn("{:k0 '0}", sources)
        self.assertIn("{:k1 1}", sources)
        self.assertIn("{:k0 0 :k1 1}", sources)
        self.assertNotIn("{:k0 :k1 1}", sources)
        self.assertNotIn("{:k0 ' :k1 1}", sources)

    def test_structural_reduction_preserves_category_and_replays_ast_path(self):
        original = generate_case(Config(grammar_version=2), 0)
        form = Form("list", children=(token("1"), Form("quote", children=(token("42"),))))
        original = replace(original, form=form)

        def observe(case):
            source = case.source
            result = "structural-mismatch" if "42" in source else "equivalent"
            if source == "42":
                result = "normalization-error"
            return {"result": result, "case": case.record()}

        report = shrink(original, observe, 8)
        self.assertEqual(report["status"], "reduced")
        self.assertEqual(report["reduced"]["case"]["source"], "'42")
        self.assertEqual(replay_steps(original, report["steps"]).source, "'42")
        with self.assertRaisesRegex(ValueError, "passo"):
            replay_steps(original, [999])

    def test_saved_replay_rejects_changed_source_evidence(self):
        case = generate_case(Config(grammar_version=2), 0)
        signature = ["structural-mismatch"]
        report = {
            "version": 1, "origin": case.record(), "steps": [],
            "signature": signature, "reduced": {"case": case.record()},
        }
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "record.json"
            path.write_text(json.dumps(report))
            self.assertEqual(load_replay(path), (case, signature))
            report["reduced"]["case"]["source"] = case.source + " nil"
            path.write_text(json.dumps(report))
            with self.assertRaisesRegex(ValueError, "replay"):
                load_replay(path)


    def test_comparator_receives_one_json_line(self):
        case = generate_case(Config(grammar_version=2), 0)
        original = {"case": case.record(), "result": "accepted-by-both"}

        def compare(_command, _cwd, _timeout, input_bytes):
            self.assertTrue(input_bytes.endswith(b"\n"))
            self.assertEqual(json.loads(input_bytes), original)
            return Outcome("accepted", 0, '{"result":"equivalent"}')

        with patch("shrink_reader.run_case", return_value=original), patch("shrink_reader.execute", compare):
            self.assertEqual(observe_case(case, (), "comparator", 10)["result"], "equivalent")
