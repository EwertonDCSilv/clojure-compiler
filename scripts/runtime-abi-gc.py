#!/usr/bin/env python3
"""Writes or checks the effect columns of the runtime ABI table (#1263, #502).

Compiles `runtime_all.c` as the runtime inventory does (at -O0, one section
per function; see `scripts/runtime_inventory/objects.py`), reads its
per-function references, its disassembly, and its symbol table, and derives
for each ABI function whether it can allocate or collect, the `gc` column
(`scripts/runtime_inventory/gc_effects.py`), and whether it can throw,
perform I/O, or touch runtime state, the `effects` column
(`scripts/runtime_inventory/call_effects.py`). Without arguments it writes
both columns into `runtime/abi.tsv`; `--check` compares instead and exits
with status 1, naming each disagreeing row.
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

import call_effects  # noqa: E402
import gc_effects  # noqa: E402
import objects  # noqa: E402

RUNTIME = ROOT / "src" / "compiler" / "clojure-codegen" / "runtime"
TABLE = RUNTIME / "abi.tsv"


class Graph:
    """The call graph facts of the runtime object that the columns need."""

    def __init__(self, cc: str):
        with tempfile.TemporaryDirectory() as scratch:
            obj = Path(scratch) / "runtime.o"
            objects.compile_runtime(cc, RUNTIME, obj)
            self.refs = objects.references(objects.tool_output(["readelf", "-rW", str(obj)]))
            disassembly = objects.tool_output(["objdump", "-d", "--no-show-raw-insn", str(obj)])
            self.undefined = set(objects.undefined_symbols(
                objects.tool_output(["nm", "-u", str(obj)])))
            self.writable = call_effects.writable_data(objects.tool_output(["nm", str(obj)]))
        self.indirect = gc_effects.indirect_callers(disassembly)

    def allocators(self) -> set[str]:
        """The runtime symbols that can allocate or collect."""
        return gc_effects.allocating(self.refs, set(gc_effects.ALLOC_ROOTS) | self.indirect)

    def effects(self) -> dict[str, set[str]]:
        """The throw, I/O, and state effects of the runtime symbols."""
        return call_effects.derive(self.refs, self.indirect, self.undefined, self.writable)


def main() -> int:
    """Writes or checks the columns."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="compare instead of writing")
    args = parser.parse_args()
    graph = Graph(os.environ.get("CC", "cc"))
    allocators, effects = graph.allocators(), graph.effects()
    table = TABLE.read_text()
    if not args.check:
        TABLE.write_text(call_effects.with_column(
            gc_effects.with_effects(table, allocators), effects))
        return 0
    problems = gc_effects.mismatches(table, allocators) + call_effects.mismatches(table, effects)
    for problem in problems:
        print(f"efeito desatualizado em runtime/abi.tsv: {problem}; "
              "rode make runtime-abi-gc", file=sys.stderr)
    return 1 if problems else 0

if __name__ == "__main__":
    sys.exit(main())
