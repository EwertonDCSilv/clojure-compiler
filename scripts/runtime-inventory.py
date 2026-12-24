#!/usr/bin/env python3
"""Inventory of the native C runtime's fragments, symbols and libraries
(#1205, `make runtime-inventory`).

Compiles `runtime_all.c` once (see `scripts/runtime_inventory/objects.py`),
builds the fragment graph (`graph.py`) and writes the Markdown report
`specs/RUNTIME_MODULE_INVENTORY.md` and the baseline
`config/runtime-inventory.tsv` (`render.py`). `--check` compares them
instead and exits with status 1 when either is stale. The output depends
only on the runtime sources and the host C compiler and libraries, so two
runs with the same toolchain give the same bytes.
"""

from __future__ import annotations

import argparse
import os
from pathlib import Path
import re
import sys
import tempfile

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts" / "runtime_inventory"))

import graph  # noqa: E402
import objects  # noqa: E402
import render  # noqa: E402

RUNTIME = ROOT / "src" / "compiler" / "clojure-codegen" / "runtime"
REPORT = ROOT / "specs" / "RUNTIME_MODULE_INVENTORY.md"
BASELINE = ROOT / "config" / "runtime-inventory.tsv"


def include_order(runtime_dir: Path) -> list[str]:
    """The fragments `runtime_all.c` includes, in order."""
    text = (runtime_dir / "runtime_all.c").read_text()
    return re.findall(r'#include "([^"]+\.c)"', text)


def library_tables(cc: str) -> dict[str, set[str]]:
    """The exported names of each library in `objects.LIBRARIES`, and of the
    compiler's support library under `libgcc`."""
    tables = {}
    for library in objects.LIBRARIES:
        path = objects.tool_output([cc, f"-print-file-name={library}"]).strip()
        tables[library] = objects.library_exports(
            objects.tool_output(["nm", "-D", "--defined-only", path])
        )
    support = objects.tool_output([cc, "-print-libgcc-file-name"]).strip()
    tables["libgcc"] = objects.library_exports(
        objects.tool_output(["nm", "--defined-only", support])
    )
    return tables


def inventory(cc: str) -> tuple[str, str]:
    """The report and the baseline of the current runtime sources."""
    with tempfile.TemporaryDirectory() as scratch:
        obj = Path(scratch) / "runtime.o"
        objects.compile_runtime(cc, RUNTIME, obj)
        symbols = objects.defined_symbols(
            objects.tool_output(["nm", "-l", "--defined-only", str(obj)])
        )
        refs = objects.references(objects.tool_output(["readelf", "-rW", str(obj)]))
    tables = library_tables(cc)
    order = include_order(RUNTIME)
    fragments = graph.build(symbols, refs, lambda s: objects.library_of(s, tables), order)
    return render.report(fragments, graph.candidates(fragments)), render.baseline(fragments)


def main() -> int:
    """Writes or checks the report and the baseline."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="compare instead of writing")
    args = parser.parse_args()
    report, baseline = inventory(os.environ.get("CC", "cc"))
    outputs = {REPORT: report, BASELINE: baseline}
    if args.check:
        stale = [path for path, text in outputs.items()
                 if not path.exists() or path.read_text() != text]
        for path in stale:
            print(f"inventário do runtime desatualizado: {path.relative_to(ROOT)}; "
                  "rode make runtime-inventory", file=sys.stderr)
        return 1 if stale else 0
    for path, text in outputs.items():
        path.write_text(text)
    return 0


if __name__ == "__main__":
    sys.exit(main())
