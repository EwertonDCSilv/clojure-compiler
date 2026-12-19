"""Compare closures, conditional macros and reducibles as compiled integer programs."""

import argparse
import sys

from core_profiles import FAMILIES, profile_record
from generate import write_record
from generate_semantic import add_semantic_arguments, requested_records
from run_readers import add_engine_arguments, engine_commands
from run_semantic import require_memory_limit, run_case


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
