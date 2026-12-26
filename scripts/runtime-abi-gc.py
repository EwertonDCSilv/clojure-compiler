#!/usr/bin/env python3
"""Writes or checks the `gc` column of the runtime ABI table (#1263).

Compiles `runtime_all.c` as the runtime inventory does (at -O0, one section
per function; see `scripts/runtime_inventory/objects.py`), reads its
per-function references and its disassembly, and derives whether each ABI
function can allocate or collect (`scripts/runtime_inventory/gc_effects.py`).
Without arguments it writes the column into `runtime/abi.tsv`; `--check`
compares instead and exits with status 1, naming each disagreeing row.
"""

from __future__ import annotations

import argparse
import os
from pathlib import Path
import sys
import tempfile

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts" / "runtime_inventory"))

import gc_effects  # noqa: E402
import objects  # noqa: E402

RUNTIME = ROOT / "src" / "compiler" / "clojure-codegen" / "runtime"
TABLE = RUNTIME / "abi.tsv"


def allocators(cc: str) -> set[str]:
    """The runtime symbols that can allocate or collect."""
    with tempfile.TemporaryDirectory() as scratch:
        obj = Path(scratch) / "runtime.o"
        objects.compile_runtime(cc, RUNTIME, obj)
        refs = objects.references(objects.tool_output(["readelf", "-rW", str(obj)]))
        disassembly = objects.tool_output(["objdump", "-d", "--no-show-raw-insn", str(obj)])
    seeds = set(gc_effects.ALLOC_ROOTS) | gc_effects.indirect_callers(disassembly)
    return gc_effects.allocating(refs, seeds)


def main() -> int:
    """Writes or checks the column."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="compare instead of writing")
    args = parser.parse_args()
    found = allocators(os.environ.get("CC", "cc"))
    table = TABLE.read_text()
    if not args.check:
        TABLE.write_text(gc_effects.with_effects(table, found))
        return 0
    problems = gc_effects.mismatches(table, found)
    for problem in problems:
        print(f"efeito de GC desatualizado em runtime/abi.tsv: {problem}; "
              "rode make runtime-abi-gc", file=sys.stderr)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
