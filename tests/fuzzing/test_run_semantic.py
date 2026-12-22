"""Contracts for differential integer evaluation with replay and diagnostics."""

import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from run_semantic import require_memory_limit


SCRIPT = Path(__file__).with_name("run_semantic.py")
GENERATOR = SCRIPT.with_name("generate_semantic.py")


class SemanticRunnerTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        generated = subprocess.check_output([sys.executable, str(GENERATOR), "--case", "17"])
        self.case = json.loads(generated)
        self.expected = self.case["expected_value"]

    def executable(self, name, code):
        path = self.root / name
        path.write_text(f"#!{sys.executable}\n{code}\n", encoding="utf-8")
        path.chmod(0o755)
        return str(path)

    def run_case(self, native_code, jvm_code):
        native = self.executable("native", native_code)
        jvm = self.executable(
            "jvm", "import sys\nif '-e' in sys.argv:\n    print('1.12.5')\nelse:\n    "
            + "\n    ".join(jvm_code.splitlines()),
        )
        # Fake engines keep the CLI contract tests independent of the host's cgroup.
        driver = (
            "import sys; from unittest.mock import patch; import run_semantic; "
            "guard = patch.object(run_semantic, 'require_memory_limit'); guard.start(); "
            "sys.exit(run_semantic.main())"
        )
        result = subprocess.run(
            [sys.executable, "-c", driver, "--native", native, "--java", jvm,
             "--clojure-classpath", "fake.jar", "--case", "17"],
            cwd=SCRIPT.parent, capture_output=True, timeout=15,
        )
        self.assertTrue(result.stdout, result.stderr)
        report = json.loads(result.stdout)
        self.assertEqual(report["case"], self.case)
        return result.returncode, report

    def test_matches_expected_with_separate_working_directories(self):
        source = f'(println {self.case["source"]})\n'
        setup = (
            "from pathlib import Path\nimport sys\n"
            f"assert Path(sys.argv[-1]).read_text() == {source!r}\n"
            "assert not Path('marker').exists()\nPath('marker').touch()\n"
        )
        status, report = self.run_case(
            "assert __import__('sys').argv[1] == 'run'\n" + setup + f"print({self.expected})",
            setup + f"print({self.expected})",
        )
        self.assertEqual(status, 0)
        self.assertEqual(report["result"], "equivalent")
        self.assertEqual(report["native_value"], self.expected)
        self.assertEqual(report["jvm_value"], self.expected)

    def test_distinguishes_value_mismatches_and_shared_wrong_result(self):
        wrong = self.expected + 1
        for jvm_value, verdict in ((self.expected, "value-mismatch"), (wrong, "unexpected-value")):
            with self.subTest(verdict=verdict):
                status, report = self.run_case(f"print({wrong})", f"print({jvm_value})")
                self.assertEqual(status, 1)
                self.assertEqual(report["result"], verdict)

    def test_keeps_invalid_output_and_process_failure_as_evidence(self):
        for code, verdict in (("print('extra\\n1')", "invalid-output"),
                              ("print('detail', file=__import__('sys').stderr); raise SystemExit(3)",
                               "acceptance-mismatch")):
            with self.subTest(verdict=verdict):
                status, report = self.run_case(code, f"print({self.expected})")
                self.assertEqual(status, 1)
                self.assertEqual(report["result"], verdict)
                if verdict == "acceptance-mismatch":
                    self.assertEqual(report["native"]["stderr"], "detail\n")
                    self.assertEqual(report["native"]["exit_code"], 3)


    def test_memory_guard_uses_ancestor_limits_and_accounts_for_swap(self):
        parent = self.root / "parent"
        leaf = parent / "leaf"
        leaf.mkdir(parents=True)
        membership = self.root / "membership"
        membership.write_text("0::/parent/leaf\n")
        (leaf / "memory.max").write_text("max")
        (parent / "memory.max").write_text("3900000000")
        with self.assertRaisesRegex(ValueError, "4 GB"):
            require_memory_limit(self.root, membership)
        (parent / "memory.swap.max").write_text("100000000")
        require_memory_limit(self.root, membership)
        (parent / "memory.swap.max").write_text("100000001")
        with self.assertRaisesRegex(ValueError, "4 GB"):
            require_memory_limit(self.root, membership)

    def test_compiled_mode_runs_emitted_program_and_reports_build_stage(self):
        from run_semantic import run_compiled

        builder = self.executable(
            "builder",
            "from pathlib import Path\nimport sys\n"
            "assert sys.argv[1:4] == ['build', 'case.clj', '-o']\n"
            "output = Path(sys.argv[4])\n"
            f"output.write_text('#!/bin/sh\\nprintf \\'%s\\\\n\\' {self.expected}\\n')\n"
            "output.chmod(0o755)\n",
        )
        stage, build, result = run_compiled((builder,), self.case["source"], 1000)
        self.assertEqual(stage, "execute")
        self.assertEqual(build.status, "accepted")
        self.assertEqual(result.stdout, f"{self.expected}\n")
        bad_builder = self.executable("bad-builder", "raise SystemExit(3)")
        stage, build, result = run_compiled((bad_builder,), self.case["source"], 1000)
        self.assertEqual(stage, "build")
        self.assertEqual(build.exit_code, 3)
        self.assertEqual(result, build)
