#!/usr/bin/env python3
"""The report of one rewrite-clj benchmark run (#1389).

Input: the raw TSV that `run.sh` writes, one row per case and engine
(`native`, `jvm`, `bb`) with `status` (`igual` when the exit code is 0 and
the output equals the JVM reference byte for byte), `wall_ms`,
`instructions`, `task_clock_ms` and `max_rss_kb`. Output: a Markdown table
per case and the totals per engine. Each time is the whole process, start-up
included.
"""

from __future__ import annotations

import argparse
import csv
import sys
from pathlib import Path

ENGINES = ("native", "jvm", "bb")


def read_raw(path: Path) -> dict[tuple[str, str], dict[str, str]]:
    """The rows of raw TSV `path`, keyed by (case, engine), in file order."""
    with path.open(encoding="utf-8") as handle:
        return {(row["case"], row["engine"]): row for row in csv.DictReader(handle, delimiter="\t")}


def cases_of(rows) -> list[str]:
    """The case names of `rows`, in first-seen order."""
    return list(dict.fromkeys(case for case, _ in rows))


def percent(native: dict | None, other: dict | None) -> str:
    """Native wall time as a percentage of `other`'s, or `—`."""
    if not native or not other or float(other["wall_ms"]) == 0:
        return "—"
    return f"{100 * float(native['wall_ms']) / float(other['wall_ms']):.1f}%"


def engine_cells(row: dict | None) -> list[str]:
    """Status and wall time of one engine's row, or dashes."""
    if row is None:
        return ["—", "—"]
    return [row["status"], f"{float(row['wall_ms']):.1f}"]


def case_row(rows, case: str) -> str:
    """The table row of `case`."""
    native, jvm, bb = (rows.get((case, engine)) for engine in ENGINES)
    instructions = "—" if native is None else f"{int(native['instructions']) / 1e9:.2f}"
    rss = "—" if native is None else f"{int(native['max_rss_kb']) / 1024:.0f}"
    cells = [f"`{case}`", *engine_cells(native), instructions, rss, *engine_cells(jvm),
             *engine_cells(bb), percent(native, jvm), percent(native, bb)]
    return "| " + " | ".join(cells) + " |"


def totals(rows, engine: str) -> tuple[int, int, float] | None:
    """(cases, cases equal to the reference, summed wall ms) of `engine`."""
    selected = [row for (_, name), row in rows.items() if name == engine]
    if not selected:
        return None
    equal = sum(row["status"] == "igual" for row in selected)
    return len(selected), equal, sum(float(row["wall_ms"]) for row in selected)


def summary_lines(rows) -> list[str]:
    """One line per engine with its totals, plus the slowest native case."""
    lines = []
    for engine in ENGINES:
        total = totals(rows, engine)
        if total:
            count, equal, wall = total
            lines.append(f"- {engine}: {equal} de {count} iguais à referência; soma {wall:.0f} ms")
    native = [(float(row["wall_ms"]), case) for (case, name), row in rows.items() if name == "native"]
    if native:
        wall, case = max(native)
        lines.append(f"- Pior caso nativo: `{case}`, {wall:.0f} ms")
    return lines


def render(rows, context: dict[str, str]) -> str:
    """The Markdown report of `rows`, headed by `context`."""
    lines = ["# rewrite-clj: Native × JVM × bb", ""]
    lines += [f"- {key}: {value}" for key, value in context.items()]
    lines += ["", *summary_lines(rows), "",
              "| Caso | Nativo | ms | Instr. (bi) | RSS (MiB) | JVM | ms | bb | ms | Nativo/JVM | Nativo/bb |",
              "| --- | --- | ---: | ---: | ---: | --- | ---: | --- | ---: | ---: | ---: |"]
    lines += [case_row(rows, case) for case in cases_of(rows)]
    return "\n".join(lines) + "\n"


def main(argv: list[str]) -> int:
    """Writes the report; exits 1 when any case differs from the reference."""
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("raw", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--context", action="append", default=[], metavar="KEY=VALUE")
    args = parser.parse_args(argv)
    rows = read_raw(args.raw)
    text = render(rows, dict(item.split("=", 1) for item in args.context))
    args.output.write_text(text, encoding="utf-8")
    sys.stdout.write(text)
    return 0 if all(row["status"] == "igual" for row in rows.values()) else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
