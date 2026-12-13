"""Contracts for reproducible core profiles and independent integer oracles."""

import unittest

from run_core_profiles import profile_record


class CoreProfileTests(unittest.TestCase):
    def test_each_wrapper_has_distinct_replay_identity_and_expected_value(self):
        original = {"case_id": "seed-case", "source": "0", "expected_value": 0}
        records = [profile_record(original, family) for family in ("closure", "macro", "protocol")]
        self.assertEqual([record["expected_value"] for record in records], [1, 19, 0])
        self.assertEqual(len({record["case_id"] for record in records}), 3)
        self.assertIn("(fn [y] (+ x y))", records[0]["source"])
        self.assertIn("(cond (zero? x)", records[1]["source"])
        self.assertIn("clojure.lang.IReduceInit", records[2]["source"])
        nonzero = {**original, "source": "2", "expected_value": 2}
        self.assertEqual(profile_record(nonzero, "macro")["expected_value"], 5)

    def test_dispatch_and_composition_profiles_keep_fixed_program_context(self):
        case = {"case_id": "seed-case", "source": "4", "expected_value": 4}
        dispatch = profile_record(case, "dispatch")
        self.assertIn("(defprotocol FuzzValue", dispatch["preamble"])
        self.assertIn("(extend-type FuzzBox", dispatch["preamble"])
        self.assertEqual(dispatch["source"], "(fuzz-value (->FuzzBox 4))")
        self.assertEqual(dispatch["expected_value"], 4)
        composition = profile_record(case, "composition")
        self.assertIn("(comp (map inc) (take 1))", composition["source"])
        self.assertEqual(composition["expected_value"], 5)
