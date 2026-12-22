"""Run a test suite natively and on the JVM, one test at a time when needed.

Both sides print `CLJCOMPAT-START ns/name` before a test and
`CLJCOMPAT-END ns/name pass fail error` after it: natively through the
compiler's own `clojure.test` (its test registry, driven by `NATIVE_MAIN`), on
the JVM through the real `clojure.test` driven by `JVM_MAIN`. When a native process dies inside a test (an abort that
is not a catchable exception, or a timeout), the runner records the crash,
adds the finished and the crashing tests to `CLJCOMPAT_SKIP` and runs again,
so one crash never hides the remaining tests.
"""

from __future__ import annotations

from dataclasses import dataclass, field
import os
from pathlib import Path
import re
from typing import Optional, Sequence

from differential import FN_TEXT_RE
from native import run_program

START_RE = re.compile(r"^CLJCOMPAT-START (\S+)$")
END_RE = re.compile(r"^CLJCOMPAT-END (\S+) (\d+) (\d+) (\d+)$")
FAIL_RE = re.compile(r"^(FAIL|ERROR) in ")

NATIVE_MAIN = """(ns cljcompat.main (:require [clojure.test :as t] [clojure.string :as str] {requires}))
(def skip (set (remove empty? (str/split (or (System/getenv "CLJCOMPAT_SKIP") "") #","))))
(defn run-one [each entry]
  (let [n (str (:ns entry) "/" (:name entry))]
    (when-not (skip n)
      (println "CLJCOMPAT-START" n) (flush)
      (binding [t/*report-counters* (atom {{:test 0 :pass 0 :fail 0 :error 0}})]
        (each (fn [] (t/test-var (:var entry))))
        (let [c @t/*report-counters*]
          (println "CLJCOMPAT-END" n (:pass c) (:fail c) (:error c)) (flush))))))
(doseq [ns '[{namespaces}]]
  ((t/join-fixtures (get-in @t/fixtures [ns :once]))
   (fn [] (doseq [entry @t/registry :when (= (:ns entry) ns)]
            (run-one (t/join-fixtures (get-in @t/fixtures [ns :each])) entry)))))
"""
JVM_MAIN = """(ns cljcompat.main (:require [clojure.test :as t] [clojure.string :as str] {requires}))
(def skip (set (remove empty? (str/split (or (System/getenv "CLJCOMPAT_SKIP") "") #","))))
(defn test-vars-of [ns]
  (->> (vals (ns-interns ns)) (filter (comp :test meta)) (sort-by (comp :line meta))))
(defn run-one [ns v]
  (let [n (str ns "/" (.sym ^clojure.lang.Var v))]
    (when-not (skip n)
      (println "CLJCOMPAT-START" n) (flush)
      (binding [t/*report-counters* (ref t/*initial-report-counters*)]
        ((t/join-fixtures (::t/each-fixtures (meta (find-ns ns)))) (fn [] (t/test-var v)))
        (let [c @t/*report-counters*]
          (println "CLJCOMPAT-END" n (:pass c) (:fail c) (:error c)) (flush))))))
(doseq [ns '[{namespaces}]]
  ((t/join-fixtures (::t/once-fixtures (meta (find-ns ns))))
   (fn [] (doseq [v (test-vars-of ns)] (run-one ns v)))))
"""


@dataclass
class TestResult:
    """Counters of one test, or the crash that interrupted it."""

    name: str
    passed: int = 0
    failed: int = 0
    errors: int = 0
    crash: str = ""
    messages: list[str] = field(default_factory=list)

    def counts(self) -> tuple[int, int, int]:
        """`(pass, fail, error)`."""
        return (self.passed, self.failed, self.errors)


@dataclass
class SuiteRun:
    """Every test result of one side and the processes it took."""

    results: dict[str, TestResult] = field(default_factory=dict)
    runs: int = 0
    load_failure: str = ""


def write_mains(work: Path, namespaces: Sequence[str]) -> tuple[Path, Path]:
    """Write the native and JVM entry programs for test namespaces."""
    requires = " ".join(f"[{ns}]" for ns in namespaces)
    names = " ".join(namespaces)
    work.mkdir(parents=True, exist_ok=True)
    native = work / "native_main.clj"
    jvm = work / "jvm_main.clj"
    native.write_text(NATIVE_MAIN.format(requires=requires, namespaces=names))
    jvm.write_text(JVM_MAIN.format(requires=requires, namespaces=names))
    return native, jvm


def parse_output(stdout: str) -> tuple[dict[str, TestResult], Optional[str]]:
    """Finished tests, and the test that started without finishing (if any)."""
    finished: dict[str, TestResult] = {}
    current: Optional[str] = None
    messages: list[str] = []
    for line in stdout.splitlines():
        if (start := START_RE.match(line)):
            current, messages = start.group(1), []
        elif (end := END_RE.match(line)):
            name = end.group(1)
            finished[name] = TestResult(name, int(end.group(2)), int(end.group(3)),
                                        int(end.group(4)), messages=messages[:20])
            current = None
        elif current is not None and FAIL_RE.match(line):
            messages.append(line[:300])
    return finished, current


def run_isolated(command: Sequence[str], timeout: int, cwd: Optional[Path] = None,
                 max_runs: int = 200) -> SuiteRun:
    """Run a suite, restarting past each crashing test."""
    suite = SuiteRun()
    skip: list[str] = []
    while suite.runs < max_runs:
        env = dict(os.environ, CLJCOMPAT_SKIP=",".join(skip), TZ="UTC")
        code, stdout, stderr = run_program(command, timeout, env=env, cwd=cwd)
        suite.runs += 1
        finished, interrupted = parse_output(stdout)
        suite.results.update(finished)
        skip.extend(finished)
        if interrupted is None:
            if code != 0 and not finished and not suite.results:
                suite.load_failure = tail(stderr or stdout)
            return suite
        crash = "timeout" if code == -1 else f"exit {code}"
        suite.results[interrupted] = TestResult(interrupted, crash=f"{crash}: {tail(stderr)}")
        skip.append(interrupted)
    return suite


def tail(text: str, lines: int = 6) -> str:
    """Last lines of process output, joined on one line."""
    return " | ".join(line.strip() for line in text.strip().splitlines()[-lines:])


@dataclass
class Comparison:
    """Per-test comparison of the native and JVM runs."""

    equal: list[str] = field(default_factory=list)
    divergent: list[tuple[str, Optional[TestResult], Optional[TestResult]]] = field(default_factory=list)


def compare(native: SuiteRun, jvm: SuiteRun) -> Comparison:
    """Tests whose counters match, and those that differ or exist on one side only."""
    result = Comparison()
    for name in sorted(set(native.results) | set(jvm.results)):
        n, j = native.results.get(name), jvm.results.get(name)
        if n is not None and j is not None and not n.crash and n.counts() == j.counts():
            result.equal.append(name)
        else:
            result.divergent.append((name, n, j))
    return result


def suite_totals(run: SuiteRun) -> tuple[int, int, int, int]:
    """`(tests, pass, fail, error)` over a run; a crashed test counts one error."""
    tests = len(run.results)
    passed = sum(r.passed for r in run.results.values())
    failed = sum(r.failed for r in run.results.values())
    errors = sum(r.errors + (1 if r.crash else 0) for r in run.results.values())
    return tests, passed, failed, errors


def jvm_command(classpath: Sequence[str], main: Path) -> list[str]:
    """`java -cp ... clojure.main main.clj`."""
    return ["java", "-cp", os.pathsep.join(str(c) for c in classpath), "clojure.main", str(main)]


@dataclass
class ProgramRun:
    """Outputs of one program natively and on the JVM."""

    native_code: int
    native_out: str
    native_err: str
    jvm_code: Optional[int] = None
    jvm_out: str = ""
    jvm_err: str = ""

    def first_difference(self) -> Optional[tuple[int, str, str]]:
        """`(line number, native line, jvm line)` of the first differing output line."""
        if self.jvm_code is None:
            return None
        native, jvm = normalize(self.native_out).splitlines(), normalize(self.jvm_out).splitlines()
        for i in range(max(len(native), len(jvm))):
            n = native[i] if i < len(native) else "<fim>"
            j = jvm[i] if i < len(jvm) else "<fim>"
            if n != j:
                return i + 1, n, j
        return None


def normalize(text: str) -> str:
    """Program output with function and object identities replaced by `#fn`."""
    return FN_TEXT_RE.sub("#fn", text)


def run_program_pair(native_cmd: Sequence[str], jvm_cmd: Optional[Sequence[str]], timeout: int) -> ProgramRun:
    """Run a program natively and, when `jvm_cmd` is given, on the JVM."""
    env = dict(os.environ, TZ="UTC")
    code, out, err = run_program(native_cmd, timeout, env=env)
    result = ProgramRun(code, out, err)
    if jvm_cmd is not None:
        result.jvm_code, result.jvm_out, result.jvm_err = run_program(jvm_cmd, max(timeout, 600), env=env)
    return result
