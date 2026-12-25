"""The three engines the macroexpansion fuzzer compares (#1202).

`Engines.run` writes one program into a fresh directory and runs it on the
pinned JVM Clojure (`clojure.main`), as a compiled program (`clojure-native
build`, then the executable) and on the bootstrap interpreter (`clojure-native
run`). Each run is bounded by a timeout and, where `systemd-run` exists, by a
2 GiB memory scope, so a generated program that loops or allocates without
bound cannot exhaust the machine. `parse_lines` maps each `id result` line of
an output to its result; a crash or a timeout leaves the remaining ids absent.
"""

from __future__ import annotations

from dataclasses import dataclass, field
import os
import re
from pathlib import Path
import shutil
import subprocess
import tempfile
from typing import Optional

MEMORY_SCOPE = ["systemd-run", "--user", "--scope", "-q", "-p", "MemoryMax=2G",
                "-p", "MemorySwapMax=0"]
"""The command prefix that bounds one engine process to 2 GiB."""

FUNCTION_TEXT = re.compile(r"#object\[[^\]]*\]|#<[^>]*>")
"""A printed function or host object, whose text differs by engine."""

ENGINE_NAMES = ("jvm", "aot", "bootstrap")
"""The engines in comparison order; the JVM is the reference when present."""


@dataclass
class Outcome:
    """What one engine printed for a program: `results` by expression id, and a
    short `failure` when the build or the process did not finish normally."""

    results: dict[int, str] = field(default_factory=dict)
    failure: Optional[str] = None


def parse_lines(stdout: str) -> dict[int, str]:
    """The results of `id result` lines, a printed function written `#fn`;
    other lines are ignored."""
    results = {}
    for line in stdout.splitlines():
        head, _, rest = line.partition(" ")
        if head.isdigit():
            results[int(head)] = FUNCTION_TEXT.sub("#fn", rest)
    return results


@dataclass
class Engines:
    """How to run each engine: the native compiler, the JVM classpath (None to
    skip the JVM), the per-process timeout in seconds and the scope prefix."""

    compiler: Path
    jvm_classpath: Optional[str]
    timeout: float = 60.0
    prefix: list[str] = field(default_factory=lambda: list(MEMORY_SCOPE) if shutil.which("systemd-run") else [])

    def names(self) -> list[str]:
        """The engines this configuration runs."""
        return [name for name in ENGINE_NAMES if name != "jvm" or self.jvm_classpath]

    def run(self, source: str) -> dict[str, Outcome]:
        """The outcome of `source` on every engine of [`names`]."""
        with tempfile.TemporaryDirectory(prefix="cljn-macro-fuzz-") as work:
            path = Path(work) / "fuzz.clj"
            path.write_text(source, encoding="utf-8")
            runners = {"jvm": self._jvm, "aot": self._aot, "bootstrap": self._bootstrap}
            return {name: runners[name](path) for name in self.names()}

    def _process(self, command: list[str], cwd: Path) -> Outcome:
        """Runs `command` in `cwd` under the scope and the timeout."""
        env = dict(os.environ, LC_ALL="en_US.UTF-8")
        try:
            done = subprocess.run(self.prefix + command, cwd=cwd, env=env, capture_output=True,
                                  text=True, timeout=self.timeout, check=False)
        except subprocess.TimeoutExpired as expired:
            stdout = expired.stdout.decode() if isinstance(expired.stdout, bytes) else expired.stdout or ""
            return Outcome(parse_lines(stdout), "timeout")
        failure = None if done.returncode == 0 else f"exit {done.returncode}"
        return Outcome(parse_lines(done.stdout), failure)

    def _jvm(self, path: Path) -> Outcome:
        """The program on the pinned JVM Clojure."""
        return self._process(["java", "-cp", f"{self.jvm_classpath}:.", "clojure.main", path.name],
                             path.parent)

    def _aot(self, path: Path) -> Outcome:
        """The program compiled to a native executable, then run."""
        binary = path.with_suffix(".bin")
        built = self._process([str(self.compiler), "build", path.name, "-o", binary.name], path.parent)
        if built.failure:
            return Outcome({}, "build " + built.failure)
        return self._process([str(binary)], path.parent)

    def _bootstrap(self, path: Path) -> Outcome:
        """The program on the bootstrap interpreter."""
        return self._process([str(self.compiler), "run", path.name], path.parent)


def absent(outcomes: dict[str, Outcome], index: int) -> frozenset[str]:
    """The engines that printed no result for expression `index`."""
    return frozenset(name for name, outcome in outcomes.items() if index not in outcome.results)


def divergent_ids(outcomes: dict[str, Outcome], ids: range) -> list[int]:
    """The expression ids whose results differ between the engines, a missing
    result (a crash before it) counting as a difference."""
    return [index for index in ids
            if len({outcome.results.get(index) for outcome in outcomes.values()}) > 1]
