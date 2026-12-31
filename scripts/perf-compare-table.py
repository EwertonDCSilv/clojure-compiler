#!/usr/bin/env python3
"""Writes the case-by-case table of master, base candidate and candidate (#1174).

Usage:
    perf-compare-table.py --master DIR --base DIR --candidate DIR
        [--config-master TEXT] [--config-base TEXT] [--config-candidate TEXT]
        [--note TEXT ...] [--out FILE]

One Markdown row per case of every suite: instructions, CPU and maximum RSS of
each side, the candidate's change against master and against the base, whether
its output equals the base's, and its gate D72 verdict. The `--config-*` texts
name each side's compiler, pipeline, flags and commit state; the report header
lists them, so a table never omits what each side ran. No aggregate is written.
The directory layouts are those of `scripts/perf_compare`.
"""

from __future__ import annotations

import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import perf_compare as pc  # noqa: E402

SCALE = {"ins": 1e6, "cpu": 1.0, "rss": 1024.0}
TITLE = {"ins": "instr.", "cpu": "CPU", "rss": "RSS"}
UNIT = {"ins": "M", "cpu": "ms", "rss": "MB"}
GATE_LABEL = {"ins": "instr", "cpu": "CPU", "rss": "RSS", "ok": "saída"}


def value(case: pc.Case, metric: str) -> str:
    """The metric of `case` in its table unit, or blank when missing."""
    v = case.get(metric)
    return f"{v / SCALE[metric]:,.1f}" if v is not None else ""


def percent(new: float | None, reference: float | None) -> str:
    """The signed percent change cell, or blank."""
    change = pc.delta(new, reference)
    return f"{change:+.1f}%" if change is not None else ""


def header() -> list[str]:
    """The two Markdown header lines."""
    cells = ["suíte", "caso"]
    for metric in pc.METRICS:
        name = f"{TITLE[metric]} ({UNIT[metric]})"
        cells += [f"{name} master", f"{name} base", f"{name} candidato",
                  f"Δ {TITLE[metric]} × master", f"Δ {TITLE[metric]} × base"]
    cells += ["saída × base", "gate D72"]
    align = ["---", "---"] + ["---:"] * (5 * len(pc.METRICS)) + ["---", "---"]
    return ["| " + " | ".join(cells) + " |", "|" + "|".join(align) + "|"]


def table_row(row: pc.Row) -> str:
    """The Markdown line of one case."""
    cells = [row.suite, row.case]
    for metric in pc.METRICS:
        new = row.candidate.get(metric)
        cells += [value(row.master, metric), value(row.base, metric), value(row.candidate, metric),
                  percent(new, row.master.get(metric)), percent(new, row.base.get(metric))]
    failed = pc.gate_failures(row.candidate, row.base)
    cells.append("DIFERE" if "ok" in failed else "igual")
    cells.append("reprova " + ",".join(GATE_LABEL[f] for f in failed) if failed else "ok")
    return "| " + " | ".join(cells) + " |"


def preamble(args: argparse.Namespace) -> list[str]:
    """Title, the configuration of each side and the reading notes."""
    lines = ["# Comparação caso a caso: master × candidato-base × candidato", "",
             "Δ = candidato / referência − 1 (negativo = candidato menor). Mediana das repetições; "
             "célula vazia = dado inexistente. Sem agregados.", "",
             "**Configuração de cada lado**", ""]
    for label, text in (("master", args.config_master), ("candidato-base", args.config_base),
                        ("candidato", args.config_candidate)):
        lines.append(f"- **{label}:** {text or 'não informada'}")
    lines += ["", "Gate D72 (candidato × base): instr. > +0,5%; CPU > +3% e > 3 ms; "
              "RSS > +3% e > 256 KB; ou saída diferente.", ""]
    return lines + [f"> {note}" for note in args.note] + ([""] if args.note else [])


def render(args: argparse.Namespace) -> str:
    """The whole report for the parsed command line."""
    rows = pc.pair_rows(pc.load_master(Path(args.master)), pc.load_candidate(Path(args.base)),
                        pc.load_candidate(Path(args.candidate)))
    return "\n".join(preamble(args) + header() + [table_row(r) for r in rows]) + "\n"


def parse(argv: list[str]) -> argparse.Namespace:
    """The command line."""
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for side in ("master", "base", "candidate"):
        p.add_argument(f"--{side}", required=True, help=f"{side} data directory")
        p.add_argument(f"--config-{side}", default="", help=f"{side} compiler, pipeline and flags")
    p.add_argument("--note", action="append", default=[], help="reading note, repeatable")
    p.add_argument("--out", help="output file (default: stdout)")
    return p.parse_args(argv)


def main(argv: list[str]) -> int:
    args = parse(argv)
    text = render(args)
    if args.out:
        Path(args.out).write_text(text)
    else:
        sys.stdout.write(text)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
