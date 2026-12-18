"""Compare generated integer cases in Native and JVM under an aggregate limit."""

import argparse
from dataclasses import asdict
from pathlib import Path
import re
import sys
import tempfile

from coverage_selection import guided_inputs
from generate import write_record
from generate_semantic import add_semantic_arguments, case_record, generate_expression, requested_records
from run_readers import ORACLE_VERSION, add_engine_arguments, classify, engine_commands, execute, run_reader


MEMORY_LIMIT = 4_000_000_000
CGROUP_ROOT = Path("/sys/fs/cgroup")
INTEGER = re.compile(r"[+-]?[0-9]{1,19}")
INTERPRETER_SPAN = re.compile(r" \[\d+:\d+\.\.\d+\]$")


def effective_limit(group, root, control):
    """Read the lowest finite limit for a cgroup v2 controller and its ancestors."""
    limits = []
    for directory in (group, *group.parents):
        try:
            value = (directory / control).read_text(encoding="ascii").strip()
        except FileNotFoundError:
            value = "max"
        if value != "max":
            limits.append(int(value))
        if directory == root:
            break
    return min(limits, default=None)


def require_memory_limit(root=CGROUP_ROOT, membership=Path("/proc/self/cgroup")):
    """Require a finite cgroup v2 memory and swap budget for the whole process tree."""
    message = "execute em um cgroup v2 com limite agregado de memória e swap de até 4 GB"
    try:
        group = next(line[4:] for line in membership.read_text().splitlines() if line.startswith("0::/"))
        directory = root / group.lstrip("/")
        if ".." in directory.relative_to(root).parts:
            raise ValueError(message)
        memory = effective_limit(directory, root, "memory.max")
        swap = effective_limit(directory, root, "memory.swap.max")
    except (OSError, ValueError, StopIteration) as error:
        raise ValueError(message) from error
    if memory is None or swap is None or memory + swap > MEMORY_LIMIT:
        raise ValueError(message)


def integer_value(outcome):
    """Decode one integer from a successful process's stdout."""
    output = outcome.stdout.strip()
    if outcome.status == "accepted" and INTEGER.fullmatch(output):
        return int(output)
    return None


def compare(native, jvm, native_value, jvm_value, expected):
    """Compare evaluated integers after ruling out process and output failures."""
    status = classify(native, jvm)
    if status != "accepted-by-both":
        return status
    if native_value is None or jvm_value is None:
        return "invalid-output"
    if native_value != jvm_value:
        return "value-mismatch"
    if native_value != expected:
        return "unexpected-value"
    return "equivalent"


def rejection_signature(report):
    """Identify a rejection when the other engine returns the expected integer."""
    if report["result"] != "acceptance-mismatch":
        return None
    expected = report["case"]["expected_value"]
    for rejected, accepted in (("native", "jvm"), ("jvm", "native")):
        outcome = report[rejected]
        if outcome["status"] != "nonzero-exit" or report[f"{accepted}_value"] != expected:
            continue
        lines = outcome["stderr"].strip().splitlines()
        if lines:
            diagnostic = INTERPRETER_SPAN.sub("", lines[0])
            signature = {"engine": rejected, "diagnostic": diagnostic}
            if rejected == "native" and "native_stage" in report:
                signature["stage"] = report["native_stage"]
            return signature
    return None


def run_compiled(native, source, timeout_ms):
    """Build the case and execute its emitted binary in the same isolated directory."""
    with tempfile.TemporaryDirectory(prefix="cljn-fuzz-build-") as directory:
        path = Path(directory)
        (path / "case.clj").write_bytes((source + "\n").encode("utf-8"))
        compiled = execute((*native, "build", "case.clj", "-o", "case-native"), directory, timeout_ms)
        if compiled.status != "accepted":
            return "build", compiled, compiled
        result = execute(("./case-native",), directory, timeout_ms)
        return "execute", compiled, result


def add_native_mode(parser):
    """Expose the compiler as an opt-in without changing the existing interpreter mode."""
    parser.add_argument("--native-mode", choices=("run", "build"), default="run")


def run_case(case, commands, timeout_ms, native_mode="run"):
    """Execute each engine in its own directory and retain replay and diagnostics."""
    source = f'(println {case["source"]})'
    if "preamble" in case:
        source = f'{case["preamble"]}\n{source}'
    evidence = {}
    if native_mode == "build":
        stage, compiled, native = run_compiled(commands[0], source, timeout_ms)
        evidence = {"native_mode": native_mode, "native_stage": stage, "native_build": asdict(compiled)}
    else:
        native = run_reader((*commands[0], "run"), source, timeout_ms)
    jvm = run_reader(commands[1], source, timeout_ms)
    native_value = integer_value(native)
    jvm_value = integer_value(jvm)
    return {
        **evidence,
        "case": case,
        "result": compare(native, jvm, native_value, jvm_value, case["expected_value"]),
        "native": asdict(native),
        "jvm": asdict(jvm),
        "native_value": native_value,
        "jvm_value": jvm_value,
        "oracle_version": ORACLE_VERSION,
        "timeout_ms": timeout_ms,
    }


def runner_records(args):
    """Preserve prefix and replay behavior unless a guided pool is explicit."""
    if args.guided_pool is None:
        return requested_records(args)
    config, _, indices = guided_inputs(args)
    version = args.semantic_version
    return (
        case_record(config, index, generate_expression(config, index, version), version)
        for index in indices
    )


def main():
    """Emit verdicts in index order and return 1 for any unsuccessful case."""
    parser = argparse.ArgumentParser(description=__doc__)
    add_semantic_arguments(parser)
    add_engine_arguments(parser)
    add_native_mode(parser)
    parser.add_argument("--guided-pool", type=int)
    args = parser.parse_args()
    if args.timeout_ms <= 0:
        parser.error("timeout-ms deve ser positivo")
    try:
        require_memory_limit()
        cases = runner_records(args)
        native, jvm = engine_commands(args, java_options=("-Xmx512m",))
    except ValueError as error:
        parser.error(str(error))
    commands = (native, jvm)
    failed = False
    for case in cases:
        report = run_case(case, commands, args.timeout_ms, args.native_mode)
        write_record(report)
        failed |= report["result"] != "equivalent"
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
