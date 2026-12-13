"""Compare closures, conditional macros and reducibles as compiled integer programs."""

import argparse
import sys

from generate import write_record
from generate_semantic import add_semantic_arguments, requested_records
from run_readers import add_engine_arguments, engine_commands
from run_semantic import require_memory_limit, run_case


FAMILIES = ("closure", "macro", "protocol")


def profile_record(case, family):
    """Wrap a replayable integer expression in one tested core construct."""
    source = case["source"]
    expected = case["expected_value"]
    if family == "closure":
        source = f"(let [x {source}] ((fn [y] (+ x y)) 1))"
        expected += 1
    elif family == "macro":
        source = f"(let [x {source}] (cond (zero? x) 19 :else (+ x 3)))"
        expected = 19 if expected == 0 else expected + 3
    else:
        source = (
            f"(let [r (reify clojure.lang.IReduceInit (reduce [_ f init] (f init {source})))] "
            "(reduce + 0 r))"
        )
    return {
        **case,
        "case_id": f"core-v1-{family}-{case['case_id']}",
        "profile_version": 1,
        "core_profile": family,
        "source": source,
        "expected_value": expected,
    }


def main():
    """Compile each requested family and compare it with pinned JVM evaluation."""
    parser = argparse.ArgumentParser(description=__doc__)
    add_semantic_arguments(parser)
    add_engine_arguments(parser)
    parser.add_argument("--family", choices=FAMILIES)
    args = parser.parse_args()
    try:
        cases = requested_records(args)
        if args.timeout_ms <= 0:
            raise ValueError("timeout-ms deve ser positivo")
        require_memory_limit()
        commands = engine_commands(args, java_options=("-Xmx512m",))
    except ValueError as error:
        parser.error(str(error))

    failed = False
    families = (args.family,) if args.family else FAMILIES
    for case in cases:
        for family in families:
            report = run_case(profile_record(case, family), commands, args.timeout_ms, "build")
            write_record(report)
            failed |= report["result"] != "equivalent"
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
