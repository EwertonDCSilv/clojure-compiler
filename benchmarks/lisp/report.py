#!/usr/bin/env python3
"""Turns lisp-bench measurements into the versioned report (#1158).

Input: the raw TSV that `benchmarks/lisp/run.sh` writes, one row per
program and engine with `name`, `engine`, `instructions`, `task_clock_ms`
and `max_rss_kb`, and the program catalog `programs.tsv`. Output: a
Markdown report with, per program, the native/SBCL ratios of user-space
instructions and time, and their geometric means over the baseline
programs and over every program. A ratio above 1 means the native program
is slower.
"""

from __future__ import annotations

import argparse
import csv
import math
import sys
from dataclasses import dataclass
from pathlib import Path

ENGINES = ("native", "sbcl", "sbcl-typed", "c")
RATIOS = (("sbcl", "SBCL genérico"), ("sbcl-typed", "SBCL tipado"))


@dataclass(frozen=True)
class Program:
    """A row of `programs.tsv`."""

    name: str
    has_c: bool
    baseline: bool
    description: str


@dataclass(frozen=True)
class Sample:
    """The measurement of one program on one engine."""

    instructions: float
    task_clock_ms: float
    max_rss_kb: float


def read_programs(path: Path) -> list[Program]:
    """The programs of catalog `path`, in order, without comment lines."""
    programs = []
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        name, has_c, baseline, description = line.split("\t")
        programs.append(Program(name, has_c == "yes", baseline == "yes", description))
    return programs


def read_samples(path: Path) -> dict[tuple[str, str], Sample]:
    """The samples of raw TSV `path`, keyed by (program, engine)."""
    samples = {}
    with path.open(encoding="utf-8") as handle:
        for row in csv.DictReader(handle, delimiter="\t"):
            samples[(row["name"], row["engine"])] = Sample(
                float(row["instructions"]),
                float(row["task_clock_ms"]),
                float(row["max_rss_kb"]),
            )
    return samples


def geometric_mean(values: list[float]) -> float | None:
    """The geometric mean of positive `values`, or None for none."""
    if not values:
        return None
    return math.exp(sum(math.log(v) for v in values) / len(values))


def ratio(samples, name: str, engine: str, metric: str) -> float | None:
    """Native over `engine` for `metric` of program `name`, or None when
    either sample is missing or the reference is zero."""
    native = samples.get((name, "native"))
    other = samples.get((name, engine))
    if native is None or other is None or getattr(other, metric) == 0:
        return None
    return getattr(native, metric) / getattr(other, metric)


def aggregate(samples, programs: list[Program], engine: str, metric: str) -> float | None:
    """The geometric mean of the native/`engine` ratios of `programs`."""
    ratios = [ratio(samples, p.name, engine, metric) for p in programs]
    return geometric_mean([r for r in ratios if r is not None])


def cell(value: float | None, digits: int = 2) -> str:
    """`value` formatted as a ratio, or `—` when absent."""
    return "—" if value is None else f"{value:.{digits}f}×"


def program_rows(samples, programs: list[Program]) -> list[str]:
    """The per-program table rows: instructions and time ratios, RSS."""
    rows = []
    for program in programs:
        native = samples.get((program.name, "native"))
        ratios = [
            cell(ratio(samples, program.name, engine, metric))
            for metric in ("instructions", "task_clock_ms")
            for engine, _ in RATIOS
        ]
        rss = "—" if native is None else f"{native.max_rss_kb / 1024:.1f}"
        rows.append(f"| `{program.name}` | {' | '.join(ratios)} | {rss} |")
    return rows


def summary_rows(samples, programs: list[Program]) -> list[str]:
    """The geometric-mean rows over the baseline programs and all programs."""
    baseline = [p for p in programs if p.baseline]
    groups = (
        (f"{len(baseline)} da linha de base", baseline),
        (f"todos os {len(programs)}", programs),
    )
    rows = []
    for label, group in groups:
        cells = [
            cell(aggregate(samples, group, engine, metric))
            for metric in ("instructions", "task_clock_ms")
            for engine, _ in RATIOS
        ]
        rows.append(f"| **{label}** | {' | '.join(cells)} | |")
    return rows


def render(samples, programs: list[Program], context: dict[str, str]) -> str:
    """The Markdown report of `samples` for the `programs` that have a native
    sample, headed by `context`."""
    programs = [p for p in programs if (p.name, "native") in samples]
    lines = ["# lisp-bench: Native × SBCL", ""]
    lines += [f"- {key}: {value}" for key, value in context.items()]
    lines += [
        "",
        "Razão Native/SBCL: acima de 1 o nativo é mais lento. Instruções em espaço de",
        "usuário (`instructions:u`) e tempo de CPU (`task-clock`), média de `perf stat -r`.",
        "",
        "| Programa | Instr./SBCL gen. | Instr./SBCL tip. | Tempo/SBCL gen. | Tempo/SBCL tip. | RSS nativo (MiB) |",
        "| --- | ---: | ---: | ---: | ---: | ---: |",
    ]
    lines += program_rows(samples, programs)
    lines += summary_rows(samples, programs)
    return "\n".join(lines) + "\n"


def main(argv: list[str]) -> int:
    """Writes the report of the raw TSV to the output path."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    parser.add_argument("programs", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--context", action="append", default=[], metavar="KEY=VALUE")
    args = parser.parse_args(argv)
    context = dict(item.split("=", 1) for item in args.context)
    report = render(read_samples(args.raw), read_programs(args.programs), context)
    args.output.write_text(report, encoding="utf-8")
    sys.stdout.write(report)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
