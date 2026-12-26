#!/usr/bin/env python3
"""The structural baseline of the lisp-bench programs (#492).

`collect` turns each compiled program into rows of `(program, scope,
function, metric, value)`:

- `fn`: one row set per compiled function of the program itself, from the
  x86-64 sentinels of `scripts/asm-patterns.py`;
- `lambda`: the same sentinels summed over `__lambda_N` functions, whose
  numbering is not stable across compiler changes;
- `core`: the same sentinels summed over compiled `clojure_*` namespaces;
- `ir`: the portable `--ir-stats` counters of the whole object;
- `manifest`: the number of runtime modules in the `--link-report`.

`check` compares a current collection with the versioned baseline. It
rejects an increase beyond the metric's limit in `metrics.tsv` (a metric
without a row must not grow), a baseline row missing from the current
collection, such as a lost symbol, and a difference in the compared
metadata (toolchain, Cranelift, target, options, objdump). It never writes
the baseline: regenerating it is the explicit `make lisp-structure-baseline`.
A metric whose limit is `-` is informational: its changes are reported and
never reject.
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import sys
from dataclasses import dataclass, field
from pathlib import Path

import report

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("asm_patterns", ROOT / "scripts" / "asm-patterns.py")
ASM = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(ASM)

COMPARED = ("toolchain", "cranelift", "target", "options", "objdump")
HEADER = ("program", "scope", "function", "metric", "value")
Key = tuple[str, str, str, str]


@dataclass
class Result:
    """The differences between a baseline and a current collection."""

    regressions: list[tuple[Key, float, float]] = field(default_factory=list)
    improvements: list[tuple[Key, float, float]] = field(default_factory=list)
    informational: list[tuple[Key, float, float]] = field(default_factory=list)
    missing: list[Key] = field(default_factory=list)
    added: list[Key] = field(default_factory=list)
    mismatched: list[str] = field(default_factory=list)

    @property
    def accepted(self) -> bool:
        """True without regressions, missing rows or incompatible metadata."""
        return not (self.regressions or self.missing or self.mismatched)


def scope_of(name: str) -> str:
    """The scope of compiled function `name`."""
    if name.startswith("__lambda_"):
        return "lambda"
    return "core" if name.startswith("clojure_") else "fn"


def add_function(rows: dict, program: str, name: str, counts: dict) -> None:
    """Adds the counters of function `name` to `rows`, summed per scope
    except for program functions."""
    scope = scope_of(name)
    function = name if scope == "fn" else "-"
    for metric, value in counts.items():
        key = (program, scope, function, metric)
        rows[key] = rows.get(key, 0) + value


def collect(program: str, listing: str, ir_stats: str, link_report: str) -> dict[Key, float]:
    """The rows of `program` from its disassembly, `--ir-stats` JSON and
    `--link-report` text."""
    rows: dict[Key, float] = {}
    for name, counts in ASM.scan_functions(listing).items():
        add_function(rows, program, name, counts)
    for metric, value in json.loads(ir_stats).items():
        if isinstance(value, (int, float)):
            rows[(program, "ir", "-", metric)] = value
    modules = {line.split("\t")[1] for line in link_report.splitlines() if line.startswith("module\t")}
    rows[(program, "manifest", "-", "runtime_modules")] = len(modules)
    return rows


def number(text: str) -> float:
    """`text` as an int when it is one, else as a float."""
    return int(text) if text.lstrip("-").isdigit() else float(text)


def read_rows(path: Path) -> tuple[dict[str, str], dict[Key, float]]:
    """The metadata and rows of collection `path`."""
    meta, rows = {}, {}
    for line in path.read_text(encoding="utf-8").splitlines():
        if line.startswith("# ") and ": " in line:
            key, value = line[2:].split(": ", 1)
            meta[key] = value
        elif line and not line.startswith("#") and not line.startswith("program\t"):
            program, scope, function, metric, value = line.split("\t")
            rows[(program, scope, function, metric)] = number(value)
    return meta, rows


def write_rows(path: Path, meta: dict[str, str], rows: dict[Key, float]) -> None:
    """Writes `meta` and the sorted `rows` to `path`."""
    lines = [f"# {key}: {value}" for key, value in meta.items()]
    lines.append("\t".join(HEADER))
    lines += ["\t".join([*key, str(value)]) for key, value in sorted(rows.items())]
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def read_limits(path: Path) -> dict[str, float | None]:
    """The allowed relative increase of each metric of table `path`; None
    (`-`) marks an informational metric, which never rejects."""
    limits = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        if line and not line.startswith("#"):
            metric, _origin, _unit, limit = line.split("\t")[:4]
            limits[metric] = None if limit == "-" else float(limit)
    return limits


def grew(base: float, current: float, limit: float) -> bool:
    """True when `current` exceeds `base` beyond the relative `limit`."""
    return current > base and current > base * (1 + limit)


def classify(result: Result, key: Key, base: float, current: float, limit: float | None) -> None:
    """Files the change of row `key` in `result`."""
    if current == base:
        return
    if limit is None:
        result.informational.append((key, base, current))
    elif grew(base, current, limit):
        result.regressions.append((key, base, current))
    elif current < base:
        result.improvements.append((key, base, current))


def compare(baseline, current, limits: dict[str, float | None]) -> Result:
    """The differences of collection `current` from `baseline`, each a
    `(metadata, rows)` pair. A metric absent from `limits` must not grow."""
    (base_meta, base_rows), (meta, rows) = baseline, current
    result = Result(mismatched=[key for key in COMPARED if base_meta.get(key) != meta.get(key)])
    for key, base in sorted(base_rows.items()):
        if key not in rows:
            result.missing.append(key)
        else:
            classify(result, key, base, rows[key], limits.get(key[3], 0.0))
    result.added = sorted(key for key in rows if key not in base_rows)
    return result


def symbols(keys: list[Key]) -> list[str]:
    """The distinct `program scope function` names of `keys`."""
    return sorted({f"`{p}` {s} `{f}`" for p, s, f, _ in keys})


def change_rows(changes: list[tuple[Key, float, float]]) -> list[str]:
    """Table rows of `changes`."""
    rows = []
    for (program, scope, function, metric), base, current in changes:
        ratio = "—" if base == 0 else f"{current / base:.3f}×"
        rows.append(f"| `{program}` | {scope} | `{function}` | {metric} | {base} | {current} | {ratio} |")
    return rows


def render(result: Result) -> str:
    """The Markdown report of `result`."""
    lines = [f"# Baseline estrutural: **{'Aceito' if result.accepted else 'Rejeitado'}**", ""]
    if result.mismatched:
        lines += [f"- Metadados incompatíveis com a baseline: {', '.join(result.mismatched)}.", ""]
    table = ["| Programa | Escopo | Função | Métrica | Baseline | Atual | Razão |", "| --- | --- | --- | --- | ---: | ---: | ---: |"]
    sections = (("Regressões", result.regressions), ("Melhoras", result.improvements),
                ("Mudanças informativas", result.informational))
    for title, changes in sections:
        lines += [f"## {title} ({len(changes)})", ""]
        lines += [*table, *change_rows(changes), ""] if changes else ["Nenhuma.", ""]
    for title, keys in (("Ausentes", result.missing), ("Novos", result.added)):
        names = symbols(keys)
        lines += [f"## {title} ({len(names)})", ""]
        lines += [f"- {name}" for name in names] or ["Nenhum."]
        lines.append("")
    return "\n".join(lines)


def collect_programs(programs: Path, work: Path) -> dict[Key, float]:
    """The rows of every program of catalog `programs` built in `work` as
    `NAME`, `NAME.json` and `NAME.link`."""
    rows: dict[Key, float] = {}
    for program in report.read_programs(programs):
        base = work / program.name
        rows.update(collect(
            program.name,
            ASM.disassemble(str(base)),
            base.with_suffix(".json").read_text(encoding="utf-8"),
            base.with_suffix(".link").read_text(encoding="utf-8"),
        ))
    return rows


def run_check(args) -> int:
    """`check`: writes the report; 0 when accepted, else 1."""
    result = compare(read_rows(args.baseline), read_rows(args.current), read_limits(args.metrics))
    text = render(result)
    if args.report:
        args.report.write_text(text, encoding="utf-8")
    sys.stdout.write(text)
    return 0 if result.accepted else 1


def parse_args(argv: list[str]):
    """The command line: `collect` or `check`."""
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    commands = parser.add_subparsers(dest="command", required=True)
    gather = commands.add_parser("collect")
    gather.add_argument("programs", type=Path)
    gather.add_argument("work", type=Path)
    gather.add_argument("output", type=Path)
    gather.add_argument("--meta", action="append", default=[], metavar="KEY=VALUE")
    check = commands.add_parser("check")
    check.add_argument("baseline", type=Path)
    check.add_argument("current", type=Path)
    check.add_argument("--metrics", type=Path, default=Path(__file__).parent / "structure" / "metrics.tsv")
    check.add_argument("--report", type=Path)
    return parser.parse_args(argv)


def main(argv: list[str]) -> int:
    """Runs the selected command."""
    args = parse_args(argv)
    if args.command == "check":
        return run_check(args)
    meta = dict(item.split("=", 1) for item in args.meta)
    write_rows(args.output, meta, collect_programs(args.programs, args.work))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
