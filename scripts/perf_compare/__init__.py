"""Three-way benchmark comparison: master, base candidate and candidate (#1174).

Loads recorded measurements of the five benchmark suites for three compilers
and pairs them case by case, for `scripts/perf-compare-table.py` (Markdown
table) and `scripts/perf-compare-charts.py` (one PNG per suite). Nothing here
runs a benchmark, and nothing aggregates cases: every row is one case.

A candidate directory (base or candidate) holds what a full battery writes:

- `lisp/raw.tsv`: `name`, `instructions`, `task_clock_ms`, `max_rss_kb`, one
  row per repetition;
- `<suite>/run-*.csv` for cormen, cracking and exercism: the runner CSV
  (`benchmark`, `max_rss_kb`, `checksum`, `status`), and `<suite>/ins.tsv`:
  `name`, `instructions`, `task_clock_ms` of the kept binaries;
- `rw-*/raw.tsv`: `case`, `engine`, `status`, `instructions`,
  `task_clock_ms`, `max_rss_kb` of rewrite-clj (rows of engine `native`).

A master directory holds a recorded A/B, whose `control` side is master:
`lisp/ab-raw.tsv` and `rw/ab-raw.tsv` (`name`, `side`, `instructions`,
`task_clock_ms`), `cormen-raw.csv` (runner CSV with `profile`, CPU in
`cpu_total_s`), and the headerless `ref/rss.tsv` (name, side, wall, RSS KiB)
and `ref/rw-rss.tsv` (name, side, RSS KiB). Cracking and exercism have no
master record. A missing file leaves its suite empty.

Every metric is the median of the repetitions: instructions (`ins`), CPU in
milliseconds (`cpu`) and maximum RSS in KiB (`rss`).
"""

from __future__ import annotations

from collections import defaultdict
import csv
from dataclasses import dataclass
from pathlib import Path
import statistics

METRICS = ("ins", "cpu", "rss")
RUNNER_SUITES = ("cormen", "cracking", "exercism")
SUITES = ("lisp",) + RUNNER_SUITES + ("rewrite-clj",)
# Gate D72: the candidate fails a metric above these increases over the base.
GATE_PERCENT = {"ins": 0.5, "cpu": 3.0, "rss": 3.0}
GATE_ABSOLUTE = {"ins": 0.0, "cpu": 3.0, "rss": 256.0}

Case = dict  # metric name -> median value or None; "ok" -> correctness key
Suites = dict  # suite -> {case -> Case}


def number(text: str | None) -> float | None:
    """`text` as a float, or None when it is empty or not a number."""
    try:
        return float(text)
    except (TypeError, ValueError):
        return None


def median(values: list) -> float | None:
    """The median of the non-None `values`, or None when there is none."""
    present = [v for v in values if v is not None]
    return statistics.median(present) if present else None


def _rows(path: Path, delimiter: str = "\t") -> list[dict]:
    with open(path, newline="") as handle:
        return list(csv.DictReader(handle, delimiter=delimiter))


def _medians(acc: dict) -> dict:
    """{case: {metric: [values]}} reduced to {case: {metric: median}}."""
    return {name: {m: median(values.get(m, [])) for m in METRICS} for name, values in acc.items()}


def _add(acc: dict, name: str, row: dict, columns: dict) -> None:
    """Append the numeric `columns` ({metric: column}) of `row` to case `name`."""
    for metric, column in columns.items():
        acc[name][metric].append(number(row.get(column)))


PERF_COLUMNS = {"ins": "instructions", "cpu": "task_clock_ms", "rss": "max_rss_kb"}


def runner_key(benchmark: str) -> str:
    """The case name of runner benchmark path `benchmark` (as ins.tsv names it)."""
    return benchmark.replace("/", "_").removesuffix(".clj")


def load_lisp(root: Path) -> dict:
    """lisp-bench cases of candidate directory `root`; no checksum ("-")."""
    acc = defaultdict(lambda: defaultdict(list))
    for row in _rows(root / "lisp" / "raw.tsv"):
        _add(acc, row["name"], row, PERF_COLUMNS)
    return {name: case | {"ok": "-"} for name, case in _medians(acc).items()}


def load_runner(root: Path, suite: str) -> dict:
    """Runner `suite` of `root`: RSS and checksum from the CSVs, the rest from ins.tsv."""
    acc = defaultdict(lambda: defaultdict(list))
    sums = defaultdict(set)
    for path in sorted((root / suite).glob("run-*.csv")):
        for row in _rows(path, ","):
            name = runner_key(row["benchmark"])
            _add(acc, name, row, {"rss": "max_rss_kb"})
            sums[name].add(row["checksum"] if row["status"] == "OK" else "FAIL:" + row["status"])
    for row in _rows(root / suite / "ins.tsv"):
        _add(acc, row["name"], row, {"ins": "instructions", "cpu": "task_clock_ms"})
    return {name: case | {"ok": ",".join(sorted(sums[name]))} for name, case in _medians(acc).items()}


def load_rewrite(root: Path) -> dict:
    """rewrite-clj cases of `root` (native engine), keyed by their output statuses."""
    acc = defaultdict(lambda: defaultdict(list))
    status = defaultdict(set)
    paths = sorted(root.glob("rw-*/raw.tsv"))
    if not paths:
        raise FileNotFoundError(root / "rw-*/raw.tsv")
    for path in paths:
        for row in _rows(path):
            if row["engine"] == "native":
                _add(acc, row["case"], row, PERF_COLUMNS)
                status[row["case"]].add(row["status"])
    return {name: case | {"ok": ",".join(sorted(status[name]))} for name, case in _medians(acc).items()}


def _optional(loader, *args) -> dict:
    """`loader(*args)`, or no case when one of its files is missing."""
    try:
        return loader(*args)
    except FileNotFoundError:
        return {}


def load_candidate(root: Path) -> Suites:
    """Every suite of candidate directory `root`; a suite without data is empty."""
    suites = {"lisp": _optional(load_lisp, root), "rewrite-clj": _optional(load_rewrite, root)}
    for suite in RUNNER_SUITES:
        suites[suite] = _optional(load_runner, root, suite)
    return suites


def _control_perf(path: Path) -> dict:
    """{case: {metric: [values]}} of the control side of an A/B ab-raw.tsv."""
    acc = defaultdict(lambda: defaultdict(list))
    for row in _rows(path):
        if row["side"] == "control":
            _add(acc, row["name"], row, {"ins": "instructions", "cpu": "task_clock_ms"})
    return acc


def _control_rss(acc: dict, path: Path) -> None:
    """Add the control-side RSS of headerless `path` (RSS in its last column) to `acc`."""
    with open(path) as handle:
        for line in handle:
            fields = line.rstrip("\n").split("\t")
            if len(fields) >= 3 and fields[1] == "control":
                acc[fields[0]]["rss"].append(number(fields[-1]))


def load_master_perf(root: Path, ab: str, rss: str) -> dict:
    """Master cases of A/B file `ab` plus RSS file `rss` under `root`."""
    acc = _control_perf(root / ab)
    _control_rss(acc, root / rss)
    return _medians(acc)


def load_master_cormen(root: Path) -> dict:
    """Master Cormen cases of `root`/cormen-raw.csv; CPU from the runner's cpu_total_s."""
    acc = defaultdict(lambda: defaultdict(list))
    sums = defaultdict(set)
    for row in _rows(root / "cormen-raw.csv", ","):
        if row["profile"] == "control":
            name = runner_key(row["benchmark"])
            cpu = number(row["cpu_total_s"])
            acc[name]["cpu"].append(cpu * 1000 if cpu is not None else None)
            acc[name]["rss"].append(number(row["max_rss_kb"]))
            sums[name].add(row["checksum"] if row["status"] == "OK" else "FAIL:" + row["status"])
    return {name: case | {"ok": ",".join(sorted(sums[name]))} for name, case in _medians(acc).items()}


def load_master(root: Path) -> Suites:
    """Every suite of master A/B directory `root`; cracking and exercism are empty."""
    return {
        "lisp": _optional(load_master_perf, root, "lisp/ab-raw.tsv", "ref/rss.tsv"),
        "cormen": _optional(load_master_cormen, root),
        "cracking": {},
        "exercism": {},
        "rewrite-clj": _optional(load_master_perf, root, "rw/ab-raw.tsv", "ref/rw-rss.tsv"),
    }


def delta(new: float | None, reference: float | None) -> float | None:
    """Percent change of `new` over `reference`, or None when either is missing or zero."""
    if new is None or not reference:
        return None
    return (new / reference - 1) * 100


def gate_failures(candidate: Case, base: Case) -> list[str]:
    """The metrics, and "ok" for a different output, on which `candidate` fails gate D72."""
    failed = []
    for metric in METRICS:
        new, old = candidate.get(metric), base.get(metric)
        change = delta(new, old)
        if change is not None and change > GATE_PERCENT[metric] and new - old > GATE_ABSOLUTE[metric]:
            failed.append(metric)
    if candidate.get("ok") != base.get("ok"):
        failed.append("ok")
    return failed


@dataclass
class Row:
    """One case of one suite on the three sides; a missing side is an empty Case."""

    suite: str
    case: str
    master: Case
    base: Case
    candidate: Case


def pair_rows(master: Suites, base: Suites, candidate: Suites) -> list[Row]:
    """One Row per case of the base or the candidate, suite by suite, cases sorted."""
    rows = []
    for suite in SUITES:
        names = sorted(set(base.get(suite, {})) | set(candidate.get(suite, {})))
        for name in names:
            rows.append(Row(suite, name, master.get(suite, {}).get(name, {}),
                            base.get(suite, {}).get(name, {}), candidate.get(suite, {}).get(name, {})))
    return rows
