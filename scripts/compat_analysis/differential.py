"""Differential run-time probes: the same core calls on the native side and the JVM.

For every clojure.core function the project calls at run time, with the
arities it uses, `make_cases` builds calls over a pool of representative
values (nil, numbers of each kind, strings, keywords, empty and non-empty
collections of each kind, lazy and realized seqs, functions). One program
prints `id<TAB>result` for each call, where the result is the printed value
(sequences realized up to 20 items) or `:throws`. The same program runs on the
JVM and natively, and every id whose output differs is a divergence.

Equality-like functions get the full cross product of the pool; others get a
deterministic sample. Functions with side effects, randomness, host identity
or printing are excluded (`EXCLUDED`).

Native compile errors drop the affected lines (recorded as `native-rejects`),
and a native process that dies on a call restarts after it (`native-abort`).
"""

from __future__ import annotations

from dataclasses import dataclass
import itertools
import json
import os
from pathlib import Path
import random
import re
from typing import Iterable, Optional

from native import Compiler, run_program

VALUES = [
    "nil", "true", "false", "0", "1", "-1", "2.5", "1N", "1/2", "1.5M", '""', '"ab"',
    "\\a", ":k", ":a/b", "'s", "()", "'(1 2)", "[]", "[1 2]", "{}", "{:a 1}", "#{}",
    "#{1}", "(range 3)", "(lazy-seq nil)", "(seq [1 2])", "(sorted-map 1 2)",
    "(sorted-set 2 1)",
]
FUNCTIONS = ["inc", "identity", "even?", "str", "vector", "+", "list", "keyword"]
EQUALITY_LIKE = {"=", "not=", "compare", "identical?", "==", "distinct?"}
EXCLUDED = {
    "print", "println", "pr", "prn", "printf", "newline", "flush", "slurp", "spit",
    "read-line", "read", "read-string", "load", "load-file", "load-string", "eval",
    "require", "use", "import", "intern", "alter-var-root", "gensym", "rand",
    "rand-int", "rand-nth", "shuffle", "random-sample", "random-uuid", "hash",
    "hash-ordered-coll", "hash-unordered-coll", "hash-combine", "mix-collection-hash",
    "future", "future-call", "promise", "deliver", "agent", "send", "send-off",
    "await", "shutdown-agents", "ref", "dosync", "atom", "swap!", "reset!",
    "swap-vals!", "reset-vals!", "add-watch", "remove-watch", "deref", "class",
    "type", "instance?", "supers", "bases", "time", "System", "set-validator!",
    "var-set", "var-get", "find-var", "resolve", "ns-resolve", "the-ns", "find-ns",
    "create-ns", "remove-ns", "all-ns", "ns-name", "ns-publics", "ns-interns",
    "ns-map", "ns-aliases", "ns-refers", "ns-imports", "ns-unmap", "ex-info",
    "throw", "volatile!", "vreset!", "vswap!", "memoize", "trampoline", "with-meta",
    "vary-meta", "meta", "object-array", "long-array", "int-array", "make-array",
    "aset", "aget", "to-array", "into-array", "char-array", "byte-array",
    "repeatedly", "iterate", "tap>", "print-str", "println-str", "pr-str",
    "prn-str", "with-out-str", "format",
}
SAMPLE = {1: None, 2: 60, 3: 40}
FN_TEXT_RE = re.compile(
    r"#object\[[^\]]*\]|#function\[[^\]]*\]|#<[^>]*>"
    r"|[\w.*+!?<>=-]+\$[\w$*+!?<>=-]+@[0-9a-f]+"
)
UNORDERED_PREFIXES = ("{", "#{")


@dataclass(frozen=True)
class Case:
    """One call: `(fn args...)`."""

    ident: int
    fn: str
    args: tuple[str, ...]

    def source(self) -> str:
        """The call as Clojure source."""
        return f"(clojure.core/{self.fn} {' '.join(self.args)})"


@dataclass
class Divergence:
    """A call whose native output differs from the JVM's."""

    case: Case
    kind: str
    native: str
    jvm: str


PRELUDE = """(ns cljcompat.diff)
(def from (let [v (System/getenv "CLJCOMPAT_FROM")] (if v (Long/parseLong v) 0)))
(defn show [v] (pr-str (if (seq? v) (doall (take 20 v)) v)))
(defn p [id thunk]
  (when (>= id from)
    (println (str id "\\t" (try (show (thunk)) (catch Throwable e ":throws"))))
    (flush)))
"""


def argument_tuples(fn: str, argc: int) -> list[tuple[str, ...]]:
    """Argument lists for `fn` at `argc`: full cross product or a stable sample."""
    pool = VALUES + FUNCTIONS
    if argc == 0:
        return [()]
    if fn in EQUALITY_LIKE and argc == 2:
        return list(itertools.product(VALUES, repeat=2))
    limit = SAMPLE.get(argc, 20)
    if limit is None:
        return [(v,) for v in pool]
    rng = random.Random(f"{fn}/{argc}")
    return [tuple(rng.choice(pool) for _ in range(argc)) for _ in range(limit)]


def make_cases(calls: Iterable[tuple[str, int]]) -> list[Case]:
    """Cases for each `(fn, argc)` pair, skipping excluded functions."""
    cases: list[Case] = []
    for fn, argc in sorted(set(calls)):
        if fn in EXCLUDED or argc < 0 or argc > 4:
            continue
        for args in argument_tuples(fn, argc):
            cases.append(Case(len(cases), fn, args))
    return cases


def program_text(cases: list[Case]) -> tuple[str, dict[int, Case]]:
    """The probe program and the case on each line."""
    lines = PRELUDE.rstrip("\n").split("\n")
    line_of: dict[int, Case] = {}
    for case in cases:
        lines.append(f"(p {case.ident} (fn [] {case.source()}))")
        line_of[len(lines)] = case
    return "\n".join(lines) + "\n", line_of


JVM_PRELUDE = """(ns cljcompat.diff)
(defn show [v] (pr-str (if (seq? v) (doall (take 20 v)) v)))
(defn p [id src]
  (println (str id "\\t" (try (show (eval (read-string src))) (catch Throwable e ":throws"))))
  (flush))
"""


def jvm_program_text(cases: list[Case]) -> str:
    """JVM probe program: each case as a string evaluated at run time."""
    lines = [JVM_PRELUDE.rstrip("\n")]
    lines += [f"(p {case.ident} {json.dumps(case.source())})" for case in cases]
    return "\n".join(lines) + "\n"


def parse_results(stdout: str) -> dict[int, str]:
    """`id -> normalized output` from probe output lines."""
    results: dict[int, str] = {}
    for line in stdout.splitlines():
        ident, sep, value = line.partition("\t")
        if sep and ident.isdigit():
            results[int(ident)] = FN_TEXT_RE.sub("#fn", value)
    return results


class DifferentialRun:
    """Builds and runs the probe program on both sides."""

    def __init__(self, compiler: Compiler, work: Path, jvm_classpath: list[str], timeout: int = 120):
        self.compiler = compiler
        self.work = work
        self.jvm_classpath = jvm_classpath
        self.timeout = timeout

    def run(self, cases: list[Case]) -> tuple[list[Divergence], dict[str, int]]:
        """Divergences and counters for all cases."""
        rejected = self.build_native(cases)
        kept = [c for c in cases if c.ident not in rejected]
        native = self.run_native(kept)
        jvm = self.run_jvm(cases)
        divergences = classify_all(cases, native, jvm, rejected)
        stats = {"cases": len(cases), "native-rejects": len(rejected), "divergences": len(divergences)}
        return divergences, stats

    def build_native(self, cases: list[Case], max_rounds: int = 20) -> dict[int, str]:
        """Build the native program, dropping lines with compile errors."""
        rejected: dict[int, str] = {}
        self.work.mkdir(parents=True, exist_ok=True)
        for _ in range(max_rounds):
            text, line_of = program_text([c for c in cases if c.ident not in rejected])
            entry = self.work / "diff.clj"
            entry.write_text(text)
            result = self.compiler.build(entry, [], self.work / "diff-bin")
            if result.ok:
                return rejected
            hits = {line_of[d.line].ident: f"{d.code}: {d.message}" for d in result.diagnostics
                    if d.line in line_of and d.file and d.file.endswith("diff.clj")}
            if not hits:
                raise RuntimeError("differential program failed to build:\n" + result.log[-2000:])
            rejected.update(hits)
        return rejected

    def run_native(self, cases: list[Case]) -> dict[int, str]:
        """Native outputs; a call that kills the process is recorded as `:abort`."""
        results: dict[int, str] = {}
        order = [c.ident for c in cases]
        start = 0
        while start < len(order):
            env = dict(os.environ, CLJCOMPAT_FROM=str(order[start]))
            code, stdout, stderr = run_program([str(self.work / "diff-bin")], self.timeout, env=env)
            results.update(parse_results(stdout))
            done = [i for i in order[start:] if i in results]
            if code == 0 and (not order or order[-1] in results):
                break
            position = order.index(done[-1]) + 1 if done else start
            if position >= len(order):
                break
            results[order[position]] = ":abort " + (stderr.strip().splitlines() or [""])[-1][:120]
            start = position + 1
        return results

    def run_jvm(self, cases: list[Case]) -> dict[int, str]:
        """JVM outputs for the same calls, each compiled by `eval` inside `try`.

        On the JVM a call that fails to compile would stop `clojure.main`, so
        each case is read and evaluated separately; a compile error counts as
        `:throws`.
        """
        entry = self.work / "diff-jvm.clj"
        entry.write_text(jvm_program_text(cases))
        cmd = ["java", "-cp", os.pathsep.join(self.jvm_classpath), "clojure.main", str(entry)]
        _, stdout, stderr = run_program(cmd, max(self.timeout, 600))
        results = parse_results(stdout)
        if not results:
            raise RuntimeError("JVM differential run produced no output:\n" + stderr[-2000:])
        return results


def classify_all(cases: list[Case], native: dict[int, str], jvm: dict[int, str],
                 rejected: dict[int, str]) -> list[Divergence]:
    """Divergence records for every case whose outputs differ."""
    found: list[Divergence] = []
    for case in cases:
        j = jvm.get(case.ident, "<no output>")
        if case.ident in rejected:
            if j != ":throws":
                found.append(Divergence(case, "native-rejects", rejected[case.ident], j))
            continue
        n = native.get(case.ident, "<no output>")
        kind = divergence_kind(n, j, case.fn)
        if kind is not None:
            found.append(Divergence(case, kind, n, j))
    return found


def divergence_kind(native: str, jvm: str, fn: str = "") -> Optional[str]:
    """How two outputs differ, or None when they agree.

    `print-order` marks an unordered collection printed with the same
    characters in another order; sorted collections never qualify.
    """
    if native == jvm:
        return None
    if (native.startswith(UNORDERED_PREFIXES) and jvm.startswith(UNORDERED_PREFIXES)
            and not fn.startswith("sorted") and sorted(native) == sorted(jvm)):
        return "print-order"
    if native.startswith(":abort"):
        return "native-abort"
    if native == ":throws":
        return "native-throws"
    if jvm == ":throws":
        return "jvm-throws"
    return "wrong-value"
