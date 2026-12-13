"""Tests for isolated reader execution and report classification."""

import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from generate import Config, generate_case
from run_readers import Outcome, classify, run_case, run_corpus, run_reader


def python_command(source):
    return (sys.executable, "-c", source)


class ReaderRunnerTest(unittest.TestCase):
    def test_reader_is_isolated_and_keeps_raw_output(self):
        command = python_command(
            "from pathlib import Path; import sys; "
            "print(Path(sys.argv[1]).read_text()); Path('marker').touch(); "
            "print('diagnostic', file=sys.stderr)"
        )
        result = run_reader(command, "λ", 1000)
        self.assertEqual(result, Outcome("accepted", 0, "λ\n\n", "diagnostic\n"))
        no_marker = python_command("from pathlib import Path; assert not Path('marker').exists()")
        self.assertEqual(run_reader(no_marker, "nil", 1000).status, "accepted")

    def test_timeout_and_launch_error_are_distinct(self):
        waiting = python_command("import time; time.sleep(5)")
        self.assertEqual(run_reader(waiting, "nil", 100).status, "timeout")
        self.assertEqual(run_reader(("/missing-reader-fuzz-binary",), "nil", 100).status, "launch-error")

    @unittest.skipUnless(sys.platform == "linux", "requires Linux procfs")
    def test_timeout_terminates_native_subprocesses(self):
        command = python_command(
            "import subprocess, sys, time; "
            "child = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(10)']); "
            "print(child.pid, flush=True); time.sleep(10)"
        )
        result = run_reader(command, "nil", 750)
        self.assertEqual(result.status, "timeout")
        child_stat = Path(f"/proc/{int(result.stdout)}/stat")
        try:
            state = child_stat.read_text().rsplit(")", 1)[1].split()[0]
        except (FileNotFoundError, ProcessLookupError):
            return
        self.assertEqual(state, "Z")

    def test_nonzero_exit_is_not_a_signal(self):
        result = run_reader(python_command("raise SystemExit(3)"), "nil", 1000)
        self.assertEqual(result, Outcome("nonzero-exit", 3))
        self.assertEqual(classify(Outcome("signal", -9), result), "crash")

    def test_acceptance_is_compared_without_equating_printed_forms(self):
        case = generate_case(Config(grammar_version=2), 8)
        commands = (python_command("print('native format')"), python_command("print('jvm format')"))
        report = run_case(case, commands, 1000)
        self.assertEqual(report["result"], "accepted-by-both")
        self.assertNotEqual(report["native"]["stdout"], report["jvm"]["stdout"])
        self.assertEqual(report["case"], case.record())
        self.assertEqual(classify(Outcome("accepted", 0), Outcome("nonzero-exit", 1)), "acceptance-mismatch")
        self.assertEqual(classify(Outcome("nonzero-exit", 1), Outcome("nonzero-exit", 1)), "both-failed")
        self.assertEqual(classify(Outcome("timeout"), Outcome("accepted", 0)), "timeout")

    def test_parallel_execution_preserves_report_order(self):
        config = Config(grammar_version=2)
        cases = [generate_case(config, index) for index in [4, 2, 8, 1]]
        command = python_command("from pathlib import Path; import sys; print(Path(sys.argv[1]).read_text())")
        commands = (command, command)
        serial = list(run_corpus(iter(cases), commands, 1000, jobs=1))
        parallel = list(run_corpus(cases, commands, 1000, jobs=3))
        self.assertEqual(serial, parallel)
        self.assertEqual([entry["case"]["index"] for entry in parallel], [4, 2, 8, 1])

    def test_cli_reports_replay_when_readers_disagree(self):
        script = Path(__file__).with_name("run_readers.py")
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            native = root / "native"
            native.write_text("#!/bin/sh\necho native-rejected >&2\nexit 1\n", encoding="utf-8")
            java = root / "java"
            java.write_text("#!/bin/sh\nprintf '1.12.5'\n", encoding="utf-8")
            for binary in (native, java):
                binary.chmod(0o755)
            result = subprocess.run([
                sys.executable, str(script), "--native", str(native), "--java", str(java),
                "--clojure-classpath", "dummy.jar", "--grammar-version", "2", "--case", "9",
            ], capture_output=True, check=False)
        self.assertEqual(result.returncode, 1, result.stderr)
        report = json.loads(result.stdout)
        self.assertEqual(report["result"], "acceptance-mismatch")
        self.assertEqual(report["case"]["index"], 9)
        self.assertEqual(report["native"]["stderr"], "native-rejected\n")
