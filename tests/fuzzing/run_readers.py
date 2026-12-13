"""Replay generated forms through the Native and pinned Clojure/JVM readers."""

import argparse
import os
import shutil
import signal
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from dataclasses import asdict, dataclass
from itertools import islice
from pathlib import Path
from typing import Optional

from generate import add_case_arguments, requested_cases, write_record

ORACLE_VERSION = "1.12.5"
ORACLE = Path(__file__).resolve().parents[1] / "conformance" / "oracle" / "runner.clj"
MAX_JOBS = 4
JAVA_ENV_OVERRIDES = {"CLASSPATH", "JAVA_TOOL_OPTIONS", "JDK_JAVA_OPTIONS", "_JAVA_OPTIONS"}


@dataclass(frozen=True)
class Outcome:
    """Observable result of running one reader on one case."""

    status: str
    exit_code: Optional[int] = None
    stdout: str = ""
    stderr: str = ""


def decode(output):
    """Keep diagnostic text even when a process outputs invalid UTF-8."""
    return (output or b"").decode("utf-8", errors="replace")


def execute(command, cwd, timeout_ms, input_bytes=None):
    """Run an engine in its own process group without inherited standard input."""
    env = {name: value for name, value in os.environ.items() if name not in JAVA_ENV_OVERRIDES}
    env.update(TZ="UTC", LC_ALL="C.UTF-8")
    stdin = subprocess.DEVNULL if input_bytes is None else subprocess.PIPE
    try:
        process = subprocess.Popen(
            command, cwd=cwd, env=env, stdin=stdin,
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, start_new_session=True,
        )
    except OSError as error:
        return Outcome("launch-error", stderr=str(error))
    with process:
        try:
            stdout, stderr = process.communicate(input=input_bytes, timeout=timeout_ms / 1000)
        except subprocess.TimeoutExpired:
            # Native compilation can spawn a linker and a separate executable.
            try:
                os.killpg(process.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            stdout, stderr = process.communicate()
            return Outcome("timeout", stdout=decode(stdout), stderr=decode(stderr))
    status = "accepted" if process.returncode == 0 else "nonzero-exit"
    if process.returncode < 0:
        status = "signal"
    return Outcome(status, process.returncode, decode(stdout), decode(stderr))


def run_reader(command, source, timeout_ms):
    """Write one case to an isolated directory and run the selected engine."""
    with tempfile.TemporaryDirectory(prefix="cljn-reader-fuzz-") as directory:
        path = Path(directory) / "case.clj"
        path.write_bytes((source + "\n").encode("utf-8"))
        return execute((*command, path.name), directory, timeout_ms)


def classify(native, jvm):
    """Compare acceptance only, keeping infrastructure failures distinct."""
    states = {native.status, jvm.status}
    for state, result in (("launch-error", "launch-error"), ("timeout", "timeout"), ("signal", "crash")):
        if state in states:
            return result
    if states == {"accepted"}:
        return "accepted-by-both"
    if "accepted" in states:
        return "acceptance-mismatch"
    return "both-failed"


def run_case(case, commands, timeout_ms):
    """Record each engine independently and attach the complete replay record."""
    native = run_reader(commands[0], case.source, timeout_ms)
    jvm = run_reader(commands[1], case.source, timeout_ms)
    return {
        "case": case.record(),
        "result": classify(native, jvm),
        "native": asdict(native),
        "jvm": asdict(jvm),
        "oracle_version": ORACLE_VERSION,
        "timeout_ms": timeout_ms,
    }


def run_corpus(cases, commands, timeout_ms, jobs):
    """Use at most jobs workers and stream reports in the given case order."""
    if not 1 <= jobs <= MAX_JOBS:
        raise ValueError(f"jobs must be between 1 and {MAX_JOBS}")
    cases = iter(cases)
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        while batch := tuple(islice(cases, jobs)):
            yield from pool.map(lambda case: run_case(case, commands, timeout_ms), batch)


def engine_commands(args, java_options=()):
    """Resolve executables and classpath entries before changing working directories."""
    if not args.native or not args.clojure_classpath:
        raise ValueError("informe --native e o classpath do Clojure/JVM")
    native, java = (shutil.which(executable) for executable in (args.native, args.java))
    if not native or not java:
        raise ValueError("Native and Java executables must be available")
    entries = args.clojure_classpath.split(os.pathsep)
    if not all(entries):
        raise ValueError("classpath cannot contain empty entries")
    classpath = os.pathsep.join(str(Path(entry).absolute()) for entry in entries)
    # Avoid HotSpot's shared /tmp/hsperfdata files in concurrent local runs.
    jvm = (str(Path(java).absolute()), "-XX:-UsePerfData", *java_options,
           "-Dfile.encoding=UTF-8", "-Djava.io.tmpdir=.",
           "-Duser.language=en", "-Duser.country=US", "-cp", classpath, "clojure.main")
    with tempfile.TemporaryDirectory(prefix="cljn-reader-oracle-") as directory:
        result = execute((*jvm, "-e", "(print (clojure-version))"), directory, args.timeout_ms)
    if result.status != "accepted" or result.stdout.strip() != ORACLE_VERSION:
        detail = result.stderr.strip() or result.stdout.strip() or result.status
        raise ValueError(f"expected Clojure/JVM {ORACLE_VERSION}: {detail}")
    return (str(Path(native).absolute()),), jvm


def add_engine_arguments(parser, required=True):
    """Add the binary, pinned oracle classpath, and timeout options."""
    parser.add_argument("--native", required=required)
    parser.add_argument("--java", default="java")
    classpath = os.environ.get("CLOJURE_CLASSPATH")
    parser.add_argument("--clojure-classpath", default=classpath, required=required and not classpath)
    parser.add_argument("--timeout-ms", type=int, default=5000)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    add_case_arguments(parser, default_cases=8)
    add_engine_arguments(parser)
    parser.add_argument("--jobs", type=int, choices=range(1, MAX_JOBS + 1), default=2)
    args = parser.parse_args()
    if args.timeout_ms <= 0:
        parser.error("timeout-ms must be positive")
    try:
        cases = requested_cases(args)
        native, jvm = engine_commands(args)
        commands = ((*native, "read"), (*jvm, str(ORACLE), "reader"))
    except ValueError as error:
        parser.error(str(error))
    failed = False
    for report in run_corpus(cases, commands, args.timeout_ms, args.jobs):
        write_record(report)
        failed |= report["result"] != "accepted-by-both"
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
