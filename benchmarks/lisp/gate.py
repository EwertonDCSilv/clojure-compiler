#!/usr/bin/env python3
"""The lisp-bench A/B gate (#1159): control against candidate.

Input: the raw TSV that `benchmarks/lisp/compare.sh` writes, one row per
program, side (`control`, `candidate` or `sbcl`) and alternated pair, with
`instructions` and `task_clock_ms`; the program catalog; and the milestone
table `milestones.tsv`.

Decision (D15, D16): a case is a regression when every paired
candidate/control instruction ratio exceeds 1 by more than the noise, the
larger of a 0.5% floor and the control's own relative spread. Time is
computed the same way, with a 2% floor, and only reported. A declared
milestone is met when the geometric mean of candidate/SBCL generic
instructions over the baseline programs, and its worst case, stay within
the milestone's limits; a milestone without limits (`-`) means no worse
than the control in aggregate. A run without every baseline program cannot
meet a milestone. The gate accepts when no case regresses and
the declared milestone, if any, is met.
"""

from __future__ import annotations

import argparse
import csv
import statistics
import sys
from dataclasses import dataclass, field
from pathlib import Path

import report

INSTRUCTION_FLOOR = 0.005
TIME_FLOOR = 0.02


@dataclass(frozen=True)
class Milestone:
    """A row of `milestones.tsv`: limits in candidate/SBCL instructions, or
    None for "no worse than the control"."""

    name: str
    geomean: float | None
    worst: float | None


@dataclass(frozen=True)
class Ratios:
    """Paired candidate/control ratios of one case and one metric."""

    median: float
    low: float
    high: float
    noise: float


@dataclass
class Verdict:
    """The gate's decision and the numbers behind it."""

    cases: dict[str, tuple[Ratios, Ratios]] = field(default_factory=dict)
    regressions: list[str] = field(default_factory=list)
    time_regressions: list[str] = field(default_factory=list)
    milestone: Milestone | None = None
    milestone_met: bool = True
    sbcl_geomean: float | None = None
    sbcl_worst: float | None = None
    control_geomean: float | None = None
    baseline_missing: list[str] = field(default_factory=list)

    @property
    def accepted(self) -> bool:
        """True when no case regresses and the milestone is met."""
        return not self.regressions and self.milestone_met


def limit(text: str) -> float | None:
    """A milestone limit cell: a number, or None for `-`."""
    return None if text.strip() == "-" else float(text)


def read_milestones(path: Path) -> dict[str, Milestone]:
    """The milestones of `path`, keyed by name, without comment lines."""
    milestones = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        name, geomean, worst = line.split("\t")[:3]
        milestones[name] = Milestone(name, limit(geomean), limit(worst))
    return milestones


def read_ab(path: Path) -> dict[tuple[str, str], list[tuple[float, float]]]:
    """The (instructions, ms) samples of raw TSV `path`, keyed by (program,
    side) and ordered by pair."""
    rows: dict[tuple[str, str], list[tuple[int, float, float]]] = {}
    with path.open(encoding="utf-8") as handle:
        for row in csv.DictReader(handle, delimiter="\t"):
            key = (row["name"], row["side"])
            sample = (int(row["pair"]), float(row["instructions"]), float(row["task_clock_ms"]))
            rows.setdefault(key, []).append(sample)
    return {key: [(i, ms) for _, i, ms in sorted(values)] for key, values in rows.items()}


METRICS = {"instructions": 0, "task_clock_ms": 1}


def spread(values: list[float]) -> float:
    """The relative spread (max - min) / median of `values`."""
    return (max(values) - min(values)) / statistics.median(values)


def case_ratios(samples, name: str, metric: str) -> Ratios:
    """The paired candidate/control ratios of `metric` for program `name`."""
    index = METRICS[metric]
    control = [s[index] for s in samples[(name, "control")]]
    candidate = [s[index] for s in samples[(name, "candidate")]]
    ratios = [k / c for c, k in zip(control, candidate)]
    return Ratios(statistics.median(ratios), min(ratios), max(ratios), spread(control))


def worse(ratios: Ratios, floor: float) -> bool:
    """True when every paired ratio exceeds 1 beyond the noise."""
    return ratios.low > 1 + max(floor, ratios.noise)


def sbcl_ratio(samples, name: str) -> float | None:
    """Median candidate instructions over SBCL generic, or None."""
    sbcl = samples.get((name, "sbcl"))
    if not sbcl:
        return None
    candidate = statistics.median(s[0] for s in samples[(name, "candidate")])
    return candidate / statistics.median(s[0] for s in sbcl)


def check_milestone(verdict: Verdict, samples, baseline: list[str]) -> None:
    """Fills the milestone numbers of `verdict` and whether it is met."""
    ratios = [r for r in (sbcl_ratio(samples, name) for name in baseline) if r is not None]
    verdict.sbcl_geomean = report.geometric_mean(ratios)
    verdict.sbcl_worst = max(ratios) if ratios else None
    medians = [verdict.cases[name][0].median for name in baseline]
    verdict.control_geomean = report.geometric_mean(medians)
    milestone = verdict.milestone
    if milestone is None:
        return
    if verdict.baseline_missing:
        verdict.milestone_met = False
        return
    if milestone.geomean is None:
        verdict.milestone_met = verdict.control_geomean is None or verdict.control_geomean <= 1 + INSTRUCTION_FLOOR
        return
    verdict.milestone_met = (
        verdict.sbcl_geomean is not None
        and verdict.sbcl_geomean <= milestone.geomean
        and (milestone.worst is None or verdict.sbcl_worst <= milestone.worst)
    )


def evaluate(samples, programs, milestone: str | None, milestones: dict[str, Milestone]) -> Verdict:
    """The verdict on `samples` for the measured `programs`.

    Raises KeyError when `milestone` is not in `milestones`."""
    verdict = Verdict(milestone=milestones[milestone] if milestone else None)
    measured = [p for p in programs if (p.name, "control") in samples]
    for program in measured:
        instructions = case_ratios(samples, program.name, "instructions")
        time = case_ratios(samples, program.name, "task_clock_ms")
        verdict.cases[program.name] = (instructions, time)
        if worse(instructions, INSTRUCTION_FLOOR):
            verdict.regressions.append(program.name)
        if worse(time, TIME_FLOOR):
            verdict.time_regressions.append(program.name)
    verdict.baseline_missing = [p.name for p in programs if p.baseline and p not in measured]
    check_milestone(verdict, samples, [p.name for p in measured if p.baseline])
    return verdict


def interval(ratios: Ratios) -> str:
    """`ratios` as `median× [low, high]` cells."""
    return f"{ratios.median:.3f}× | [{ratios.low:.3f}, {ratios.high:.3f}]"


def case_rows(verdict: Verdict) -> list[str]:
    """One table row per case: instruction and time ratios and the verdict."""
    rows = []
    for name, (instructions, time) in verdict.cases.items():
        state = "regressão" if name in verdict.regressions else "ok"
        if name in verdict.time_regressions:
            state += " (tempo pior, informativo)"
        rows.append(f"| `{name}` | {interval(instructions)} | {interval(time)} | {state} |")
    return rows


def milestone_lines(verdict: Verdict) -> list[str]:
    """The milestone summary of `verdict`; each line is omitted when it has no data."""
    lines = []
    if verdict.sbcl_geomean is not None:
        lines.append(
            f"- Candidato/SBCL genérico (instruções, linha de base): média geométrica "
            f"{report.cell(verdict.sbcl_geomean)}, pior caso {report.cell(verdict.sbcl_worst)}."
        )
    if verdict.control_geomean is not None:
        lines.append(f"- Candidato/controle (instruções, linha de base): {report.cell(verdict.control_geomean, 3)}.")
    milestone = verdict.milestone
    if milestone is not None:
        target = "não piora" if milestone.geomean is None else f"≤ {milestone.geomean}× / ≤ {milestone.worst}×"
        state = "atingido" if verdict.milestone_met else "não atingido"
        if verdict.baseline_missing:
            state = f"não conferido: faltam {', '.join(verdict.baseline_missing)} da linha de base"
        lines.append(f"- Marco {milestone.name} ({target}): **{state}**.")
    return lines


def render(verdict: Verdict, context: dict[str, str], cormen: str | None, suite: str = "lisp-bench") -> str:
    """The Markdown A/B report of `verdict` for `suite`, with the Cormen report appended."""
    decision = "Aceito" if verdict.accepted else "Rejeitado"
    lines = [f"# {suite} A/B: **{decision}**", ""]
    lines += [f"- {key}: {value}" for key, value in context.items()]
    lines += [
        "",
        "Razão candidato/controle por pares alternados: mediana e [mínimo, máximo]. Uma",
        "regressão em instruções bloqueia; o tempo só informa (D15).",
        "",
        "| Programa | Instruções | Intervalo | Tempo | Intervalo | Veredito |",
        "| --- | ---: | --- | ---: | --- | --- |",
    ]
    lines += case_rows(verdict)
    lines.append("")
    milestones = milestone_lines(verdict)
    if milestones:
        lines += [*milestones, ""]
    if cormen:
        lines += [cormen.rstrip(), ""]
    return "\n".join(lines)


def main(argv: list[str]) -> int:
    """Writes the A/B report; 0 when the candidate is accepted, else 1."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    parser.add_argument("programs", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--milestones", type=Path, default=Path(__file__).with_name("milestones.tsv"))
    parser.add_argument("--milestone")
    parser.add_argument("--cormen-report", type=Path)
    parser.add_argument("--context", action="append", default=[], metavar="KEY=VALUE")
    parser.add_argument("--suite", default="lisp-bench", help="suite name in the report title")
    args = parser.parse_args(argv)
    verdict = evaluate(
        read_ab(args.raw), report.read_programs(args.programs), args.milestone, read_milestones(args.milestones)
    )
    cormen = args.cormen_report.read_text(encoding="utf-8") if args.cormen_report else None
    text = render(verdict, dict(item.split("=", 1) for item in args.context), cormen, args.suite)
    args.output.write_text(text, encoding="utf-8")
    sys.stdout.write(text)
    return 0 if verdict.accepted else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
