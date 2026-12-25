#!/usr/bin/env python3
"""Pre-release gate: run every test and benchmark, judge them against production, publish.

Production is the benchmark data published on the reference branch (`origin/master`
by default): the three Native × JVM `extreme.csv` files, their provenance JSON and the
Protobuf HTTP `rounds.csv`/`environment.txt`. The check runs these stages in order and
separates correctness checks from comparative measurements. The default is serial:

1. tests: `make quality`, `make test-runtime-sanitize`, `make compatibility`,
   `make runtime-modules-check` (runtime module inventory, per-module build and
   link-report gates, #1215) and `make benchmarks` (native checksums); the first
   failure stops the run;
2. Exercism compatibility: after `make release`, `benchmarks/exercism/compile-all.sh`
   compiles the `references`, `concepts` and `all` scopes into private TSV reports;
3. measurement: N rounds of `make benchmarks-compare` and the HTTP benchmark through
   `scripts/refresh-http-benchmark-page.sh` with a private results directory; each
   round retains its measured executables under `<work-dir>/artifacts` and the run
   fails unless every measured case has a manifest row and an intact copy (#657).
   The JVM reference does not depend on the compiler, so unless `--measure-jvm` the
   rounds reuse production's JVM columns (`compare-clojure.sh --jvm-reference`) and
   run on the JVM only the cases production lacks or whose source changed; the HTTP
   benchmark measures only the native server and takes production's `jvm-512` rows;
4. judgment: per-case and per-suite comparison of the candidate medians with the
   production medians, using the noise tolerances in `NATIVE_METRICS` and
   `HTTP_METRICS` scaled by `--tolerance-factor`; an Exercism case that compiled in
   production and fails now is a regression;
5. publication, only when the verdict is APROVADO (or `--force-publish` without a
   test or correctness failure) and exactly ten rounds were measured: published
   CSVs, page data, provenance, charts, the totals tables in the READMEs and the
   Exercism compilation reports.

Stage output goes to `<work-dir>/logs/`, one timestamped line per output line; the
console shows timestamped lines, one per stage, and the verdict. `--color` paints
statuses and the verdict (`auto` colors a terminal unless `NO_COLOR` is set;
`FORCE_COLOR` or `CLICOLOR_FORCE` force it). `report.md`, `verdict.json` and
`state.json` are written to the work directory; `--rejudge DIR` reuses its
measurements to judge (and publish) again.

Options --check-jobs and --benchmark-cpus enable independent validation jobs and
CPU-pinned diagnostic suites, respectively. Pinned measurements cannot be published.

Exit status: 0 APROVADO, 1 REGRESSAO, 3 FALHA, 4 INCONCLUSIVO (environment differs
from production); 2 is reserved for usage errors.
"""

import argparse
import collections
from concurrent.futures import ThreadPoolExecutor
import csv
from dataclasses import asdict, dataclass
import datetime
import hashlib
import io
import json
import os
from pathlib import Path
import platform
import re
import shutil
import statistics
import subprocess
import sys
import time
from threading import Lock

ROOT = Path(__file__).resolve().parents[1]
SUITES = ("cracking", "cormen", "exercism")
SUITE_TITLES = {"cracking": "Cracking", "cormen": "Cormen/CLRS", "exercism": "Exercism"}
PUBLISHED_CSV = "benchmarks/{suite}/results/extreme.csv"
METADATA_PATH = "benchmarks/results/native-jvm-metadata.json"
PAGE_DATA_PATH = "docs/assets/benchmarks/data.js"
HTTP_RESULTS_PATH = "benchmarks/http/protobuf-ui/results"
TOTALS_DOCUMENTS = {"README.md": ".", "README.pt-BR.md": ",", "docs/SNAPSHOT.md": "."}
PUBLICATION_ROUNDS = 10
EXIT_CODES = {"APROVADO": 0, "REGRESSAO": 1, "FALHA": 3, "INCONCLUSIVO": 4}
TEST_STAGES = (("quality", ["quality"]), ("sanitize", ["test-runtime-sanitize"]),
               ("compatibility", ["compatibility"]),
               ("runtime-modules", ["runtime-modules-check"]), ("checksums", ["benchmarks"]))
MEMORY_SCOPE = ["systemd-run", "--user", "--scope", "-q", "-p", "MemoryHigh=14G",
                "-p", "MemoryMax=16G", "-p", "MemorySwapMax=2G"]
OVERRIDE_VARIABLES = ("CLJN_GC_STRESS", "CLJN_GC_OFF", "CLJN_IR_OPT", "CLJN_IR_EXPERIMENT",
                      "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "JAVA_TOOL_OPTIONS",
                      "JDK_JAVA_OPTIONS")
ENVIRONMENT_KEYS = ("cpu", "kernel", "governor", "java", "clojure_version", "scale", "rustc", "cc")
HTTP_ENVIRONMENT_KEYS = ("cpu", "kernel", "java", "wrk", "protocol", "cpus")
SUITE_HEADER = (
    "benchmark", "scale", "native_compile_wall_ms", "native_wall_time_s", "native_cpu_user_s",
    "native_cpu_system_s", "native_cpu_total_s", "native_cpu_percent", "native_max_rss_kb",
    "clojure_version", "clojure_compile_wall_ms", "clojure_wall_time_s", "clojure_cpu_user_s",
    "clojure_cpu_system_s", "clojure_cpu_total_s", "clojure_cpu_percent", "clojure_max_rss_kb",
    "native_checksum", "clojure_checksum", "wall_speedup_vs_clojure", "cpu_speedup_vs_clojure",
    "rss_ratio_clojure_over_native", "status")
MEDIAN_COLUMNS = tuple(c for c in SUITE_HEADER if c.endswith(("_ms", "_s", "_kb")))
HTTP_FIELDS = (
    "config", "concurrency", "round", "seconds", "requests", "goodput", "p50_ms", "p90_ms",
    "p99_ms", "lat_max_ms", "timeouts", "non2xx", "cpu_us_per_req", "cpu_util",
    "rss_idle_mib", "anon_peak_mib", "cg_peak_mib", "hwm_mib", "threads",
    "startup_health_ms", "startup_screen_ms", "first_sha_ok", "after_sha_ok", "oom_kill", "valid")
HTTP_MODE_FIELD, HTTP_JUDGED_MODE = "connection_mode", "keep-alive"
EXERCISM_REPORTS = {
    "references": "benchmarks/exercism/results/compilation.tsv",
    "concepts": "tests/conformance/level-d-pure-libraries/external/exercism/compilation.tsv",
    "all": "benchmarks/exercism/results/all-files.tsv",
}
EXERCISM_FIELDS = ("case", "role", "status", "error_code", "category", "line", "first_error",
                   "source", "upstream_commit", "compiler_commit")
EXERCISM_DETAIL_SCOPE = "references"
EXERCISM_BLOCKERS = 5
ANSI_STYLES = {"ok": "32", "improvement": "32", "failure": "1;31", "regression": "1;31",
               "warning": "33", "stage": "1;36"}
VERDICT_STYLES = {"APROVADO": "ok", "REGRESSAO": "failure", "FALHA": "failure",
                  "INCONCLUSIVO": "warning"}
# Measured-executable retention (#657); columns written by benchmarks/cracking/artifacts.sh.
ARTIFACT_DIR = "artifacts"
ARTIFACT_COLUMNS = (
    "round", "suite", "benchmark", "mode", "scale", "opt_level", "ir_opt", "ir_experiment",
    "runtime_c_profile", "toolchain", "compiler_sha256", "source_sha256", "build_source_sha256",
    "elf_sha256", "elf_bytes", "build_id", "retention", "command")
ARTIFACT_RETAINED = ("retained", "deduplicated")
ARTIFACT_OMITTED = "omitted-budget"
HTTP_PRIMARY_CONCURRENCY = 32
JVM_DRIFT_LIMIT = 0.10


class CheckError(Exception):
    """A precondition or input contract that prevents a trustworthy judgment."""


@dataclass(frozen=True)
class Metric:
    """A judged column: noise tolerance per case and for the suite aggregate.

    A change counts when it exceeds `max(rel * |reference|, abs)`, both scaled by the
    tolerance factor; `total_rel` replaces `rel` for the suite aggregate.
    """
    column: str
    label: str
    rel: float
    abs: float
    total_rel: float
    aggregate: str = "sum"
    higher_is_better: bool = False


NATIVE_METRICS = (
    Metric("native_wall_time_s", "parede (s)", 0.10, 0.02, 0.03),
    Metric("native_cpu_total_s", "CPU (s)", 0.10, 0.02, 0.03),
    Metric("native_max_rss_kb", "RSS (KiB)", 0.05, 512, 0.03, "median"),
    Metric("native_compile_wall_ms", "compilação (ms)", 0.10, 100, 0.05),
)
HTTP_METRICS = (
    Metric("goodput", "vazão (req/s)", 0.03, 0, 0, higher_is_better=True),
    Metric("p99_ms", "P99 (ms)", 0.10, 0.05, 0),
    Metric("cpu_us_per_req", "CPU/req (µs)", 0.05, 0.5, 0),
    Metric("anon_peak_mib", "pico anon (MiB)", 0.05, 0.5, 0),
    Metric("rss_idle_mib", "RSS ocioso (MiB)", 0.05, 0.5, 0),
    Metric("startup_screen_ms", "startup (ms)", 0.20, 5, 0),
)
HTTP_SWEEP_METRICS = (
    Metric("goodput", "vazão (req/s)", 0.10, 0, 0, higher_is_better=True),
    Metric("p99_ms", "P99 (ms)", 0.25, 0.1, 0),
)


@dataclass(frozen=True)
class Finding:
    """One judgment outcome: regression, improvement, failure, new, changed or warning."""
    kind: str
    scope: str
    case: str
    metric: str
    reference: float
    candidate: float
    note: str


# --- console ---------------------------------------------------------------------------


def timestamp():
    """Local wall-clock time that starts every console and stage-log line."""
    return datetime.datetime.now().strftime("%Y-%m-%d %H:%M:%S")


def color_enabled(mode, is_tty, env):
    """Whether `--color mode` paints output: `auto` follows NO_COLOR, FORCE_COLOR and the TTY."""
    if mode != "auto":
        return mode == "always"
    if env.get("NO_COLOR"):
        return False
    if env.get("FORCE_COLOR") or env.get("CLICOLOR_FORCE"):
        return True
    return is_tty


class Console:
    """Prints timestamped lines and, when enabled, ANSI-colored statuses."""

    def __init__(self, color=False):
        """A console that colors statuses when `color` is true."""
        self.color = color

    def paint(self, text, style):
        """`text` wrapped in the ANSI color of `style` (a key of `ANSI_STYLES`)."""
        if not self.color or style not in ANSI_STYLES:
            return text
        return f"\033[{ANSI_STYLES[style]}m{text}\033[0m"

    def format(self, text, style=None):
        """One timestamped line per line of `text`; empty lines stay empty."""
        return [f"[{timestamp()}] {self.paint(line, style)}" if line else ""
                for line in text.split("\n")]

    def say(self, text="", style=None, stream=None):
        """Print `text` as timestamped lines in `style`, to stdout or `stream`."""
        print("\n".join(self.format(text, style)), file=stream or sys.stdout, flush=True)

    def raw(self, text):
        """Print lines that already carry their own timestamps, such as a log tail."""
        print(text, flush=True)


CONSOLE = Console()


# --- judgment -------------------------------------------------------------------------


def classify(metric, reference, candidate, factor, rel=None):
    """Return "regression", "improvement" or None for one reference/candidate pair."""
    delta = candidate - reference
    if metric.higher_is_better:
        delta = -delta
    tolerance = max((metric.rel if rel is None else rel) * factor * abs(reference),
                    metric.abs * factor)
    if delta > tolerance:
        return "regression"
    if -delta > tolerance:
        return "improvement"
    return None


def relative(reference, candidate):
    """Signed relative change in percent, or 0 when the reference is zero."""
    return 0.0 if reference == 0 else (candidate - reference) / abs(reference) * 100


def note_for(reference, candidate):
    """Signed percentage change from `reference` to `candidate`."""
    return f"{relative(reference, candidate):+.1f}%"


def parse_suite_csv(text):
    """Map benchmark name to its row; reject an unexpected comparison schema."""
    reader = csv.DictReader(io.StringIO(text))
    if tuple(reader.fieldnames or ()) != SUITE_HEADER:
        raise CheckError("schema de benchmark inesperado")
    return {row["benchmark"]: row for row in reader}


def comparable_cases(scope, reference, candidate, changed):
    """Split cases into findings for structural differences and the comparable names."""
    findings = [Finding("failure", scope, name, "missing", 0, 0, "caso ausente no candidato")
                for name in sorted(reference.keys() - candidate.keys())]
    findings += [Finding("new", scope, name, "case", 0, 0, "caso novo, sem referência")
                 for name in sorted(candidate.keys() - reference.keys())]
    comparable = []
    for name in sorted(reference.keys() & candidate.keys()):
        ref, cand = reference[name], candidate[name]
        if cand["status"] != "OK":
            findings.append(Finding("failure", scope, name, "status", 0, 0, cand["status"]))
        elif name in changed:
            findings.append(Finding("changed", scope, name, "source", 0, 0, "fonte alterada"))
        elif ref["native_checksum"] != cand["native_checksum"]:
            findings.append(Finding("failure", scope, name, "checksum", 0, 0,
                                    f'{ref["native_checksum"]} -> {cand["native_checksum"]}'))
        else:
            comparable.append(name)
    return findings, comparable


def aggregate(rows, names, column, how):
    """Median or sum, per `how`, of `column` over the named rows."""
    values = [float(rows[name][column]) for name in names]
    return statistics.median(values) if how == "median" else sum(values)


def judge_metric(scope, metric, reference, candidate, names, factor):
    """Per-case and aggregate findings for one metric over the comparable cases."""
    findings = []
    for name in names:
        ref, cand = float(reference[name][metric.column]), float(candidate[name][metric.column])
        kind = classify(metric, ref, cand, factor)
        if kind:
            findings.append(Finding(kind, scope, name, metric.column, ref, cand, note_for(ref, cand)))
    ref = aggregate(reference, names, metric.column, metric.aggregate)
    cand = aggregate(candidate, names, metric.column, metric.aggregate)
    kind = classify(metric, ref, cand, factor, rel=metric.total_rel)
    if kind:
        findings.append(Finding(kind, scope, "TOTAL", metric.column, ref, cand, note_for(ref, cand)))
    return findings


def judge_suite(scope, reference, candidate, changed, factor):
    """Compare one suite's candidate medians with production.

    `changed` names cases whose source differs from the measured production input; they
    are reported but not judged. JVM drift above `JVM_DRIFT_LIMIT` is a warning about
    the machine, never a compiler regression.
    """
    findings, names = comparable_cases(scope, reference, candidate, changed)
    if not names:
        return findings
    for metric in NATIVE_METRICS:
        findings += judge_metric(scope, metric, reference, candidate, names, factor)
    ref = aggregate(reference, names, "clojure_wall_time_s", "sum")
    cand = aggregate(candidate, names, "clojure_wall_time_s", "sum")
    if ref and abs(cand - ref) / ref > JVM_DRIFT_LIMIT:
        findings.append(Finding("warning", scope, "TOTAL", "clojure_wall_time_s", ref, cand,
                                f"JVM variou {note_for(ref, cand)}: ambiente ruidoso?"))
    return findings


def parse_http_csv(text):
    """Keep-alive rows of a Protobuf HTTP `rounds.csv`; reject an unexpected schema.

    Rounds recorded since #679 carry a `connection_mode` column; production measures
    with wrk's default keep-alive, so `close` rows are not judged. A file without the
    column predates #679 and is all keep-alive.
    """
    reader = csv.DictReader(io.StringIO(text))
    fields = tuple(f for f in (reader.fieldnames or ()) if f != HTTP_MODE_FIELD)
    if fields != HTTP_FIELDS:
        raise CheckError("schema de rounds.csv HTTP inesperado")
    return [r for r in reader if r.get(HTTP_MODE_FIELD, HTTP_JUDGED_MODE) == HTTP_JUDGED_MODE]


def http_medians(rows, config):
    """Median of every numeric field per concurrency for one server configuration."""
    groups = {}
    for row in rows:
        if row["config"] == config:
            groups.setdefault(int(row["concurrency"]), []).append(row)
    return {c: {m.column: statistics.median(float(r[m.column]) for r in group)
                for m in HTTP_METRICS}
            for c, group in groups.items()}


def judge_http(reference, candidate, factor):
    """Compare the native server with production at 32 connections and in the sweep."""
    findings = [Finding("failure", "http", f'c{r["concurrency"]}', "valid", 0, 0,
                        f'{r["config"]} rodada {r["round"]} inválida')
                for r in candidate if r["valid"] != "True"]
    ref, cand = http_medians(reference, "native"), http_medians(candidate, "native")
    for concurrency in sorted(ref):
        case = f"c{concurrency}"
        if concurrency not in cand:
            findings.append(Finding("failure", "http", case, "missing", 0, 0, "concorrência ausente"))
            continue
        metrics = HTTP_METRICS if concurrency == HTTP_PRIMARY_CONCURRENCY else HTTP_SWEEP_METRICS
        for metric in metrics:
            r, c = ref[concurrency][metric.column], cand[concurrency][metric.column]
            kind = classify(metric, r, c, factor)
            if kind:
                findings.append(Finding(kind, "http", case, metric.column, r, c, note_for(r, c)))
    findings += http_jvm_drift(reference, candidate)
    return findings


def http_jvm_drift(reference, candidate):
    """A warning when the JVM goodput at the primary concurrency moved more than
    JVM_DRIFT_LIMIT: the environment changed, not the compiler.
    """
    ref = http_medians(reference, "jvm-512").get(HTTP_PRIMARY_CONCURRENCY)
    cand = http_medians(candidate, "jvm-512").get(HTTP_PRIMARY_CONCURRENCY)
    if not ref or not cand or not ref["goodput"]:
        return []
    r, c = ref["goodput"], cand["goodput"]
    if abs(c - r) / r <= JVM_DRIFT_LIMIT:
        return []
    return [Finding("warning", "http", "c32", "jvm_goodput", r, c,
                    f"JVM variou {note_for(r, c)}: ambiente ruidoso?")]


def jvm_reference_csv(rows, changed):
    """Comparison CSV text of the production rows whose JVM columns a round can reuse.

    Keeps the OK rows of `rows` (benchmark name to row) except the names in
    `changed`, whose source no longer matches the measured JVM workload; the
    comparison script measures every omitted case on the JVM.
    """
    kept = [",".join(row[column] for column in SUITE_HEADER)
            for name, row in rows.items() if row["status"] == "OK" and name not in changed]
    return "\n".join([",".join(SUITE_HEADER), *kept]) + "\n"


def merge_http_jvm(candidate_text, reference_rows):
    """The candidate `rounds.csv` text with its JVM rows replaced by production's.

    Keeps the candidate header and its native rows and appends the `jvm-512` rows of
    `reference_rows` (parsed keep-alive rows); a production row recorded before #679
    has no connection mode and is written as keep-alive.
    """
    reader = csv.DictReader(io.StringIO(candidate_text))
    fields = list(reader.fieldnames or ())
    rows = [row for row in reader if row["config"] != "jvm-512"]
    rows += [{HTTP_MODE_FIELD: HTTP_JUDGED_MODE, **row}
             for row in reference_rows if row["config"] == "jvm-512"]
    out = io.StringIO()
    writer = csv.DictWriter(out, fieldnames=fields, extrasaction="ignore", lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
    return out.getvalue()


def environment_mismatches(reference, candidate, keys=ENVIRONMENT_KEYS, prefix=""):
    """Differences between the production and candidate machines, as sorted text."""
    return sorted(f"{prefix}{key}: {reference[key]} -> {candidate[key]}"
                  for key in keys
                  if key in reference and key in candidate
                  and str(reference[key]) != str(candidate[key]))


def decide(findings, mismatches, failed_stages):
    """FALHA > INCONCLUSIVO > REGRESSAO > APROVADO."""
    if failed_stages or any(f.kind == "failure" for f in findings):
        return "FALHA"
    if mismatches:
        return "INCONCLUSIVO"
    if any(f.kind == "regression" for f in findings):
        return "REGRESSAO"
    return "APROVADO"


def median_rounds(rounds):
    """Per-case medians of several rounds that share cases, checksums and statuses."""
    first = rounds[0]
    for other in rounds[1:]:
        if other.keys() != first.keys() or any(
                other[n]["native_checksum"] != first[n]["native_checksum"]
                or other[n]["status"] != first[n]["status"] for n in first):
            raise CheckError("rodadas com casos, checksums ou status divergentes")
    merged = {}
    for name, row in first.items():
        merged[name] = dict(row)
        for column in MEDIAN_COLUMNS:
            merged[name][column] = f"{statistics.median(float(r[name][column]) for r in rounds):.6f}"
    return merged


# --- Exercism compatibility ------------------------------------------------------------


def parse_exercism_tsv(text):
    """Map case to its `compile-all.sh` report row; reject an unexpected schema."""
    reader = csv.DictReader(io.StringIO(text), delimiter="\t", quoting=csv.QUOTE_NONE)
    if tuple(reader.fieldnames or ()) != EXERCISM_FIELDS:
        raise CheckError("schema de relatório Exercism inesperado")
    return {row["case"]: row for row in reader}


def upstream_commits(rows):
    """Sorted short upstream commits of an Exercism report."""
    return sorted({row["upstream_commit"][:12] for row in rows.values()})


def judge_exercism(scope, reference, candidate):
    """Compare one scope's compilation statuses with production.

    PASS -> FAIL is a regression and FAIL -> PASS an improvement. Reports taken from
    different Exercism checkouts are not comparable case by case: they give a warning.
    """
    label = f"exercism/{scope}"
    before, after = upstream_commits(reference), upstream_commits(candidate)
    if before != after:
        return [Finding("warning", label, "TOTAL", "upstream", 0, 0,
                        f"checkout Exercism {before} -> {after}: casos não comparados")]
    findings = [Finding("failure", label, name, "missing", 0, 0, "caso ausente no candidato")
                for name in sorted(reference.keys() - candidate.keys())]
    findings += [Finding("new", label, name, "case", 0, 0, "caso novo, sem referência")
                 for name in sorted(candidate.keys() - reference.keys())]
    for name in sorted(reference.keys() & candidate.keys()):
        old, row = reference[name]["status"], candidate[name]
        if old == row["status"]:
            continue
        if old == "PASS":
            findings.append(Finding("regression", label, name, "status", 0, 0,
                                    f"PASS -> {row['status']}: {row['category']}: "
                                    f"{row['first_error']}"))
        elif row["status"] == "PASS":
            findings.append(Finding("improvement", label, name, "status", 0, 0, f"{old} -> PASS"))
    return findings


def passes(rows):
    """Number of PASS rows of an Exercism report."""
    return sum(row["status"] == "PASS" for row in rows.values())


def exercism_table(reference, candidate):
    """Markdown PASS/FAIL totals per scope, with the production PASS count."""
    lines = ["| Escopo | PASS | FAIL | Total | PASS prod | Δ PASS |",
             "| --- | ---: | ---: | ---: | ---: | ---: |"]
    for scope in EXERCISM_REPORTS:
        rows = candidate.get(scope)
        if rows is None:
            continue
        ok, prod = passes(rows), reference.get(scope)
        before = "—" if prod is None else str(passes(prod))
        delta = "—" if prod is None else f"{ok - passes(prod):+d}"
        lines.append(f"| {scope} | {ok} | {len(rows) - ok} | {len(rows)} | {before} | {delta} |")
    return lines


def exercism_blockers(candidate):
    """Markdown table of the most frequent failure categories per scope."""
    lines = ["| Escopo | Categoria | Casos |", "| --- | --- | ---: |"]
    for scope in EXERCISM_REPORTS:
        counts = collections.Counter(row["category"] or "—"
                                     for row in (candidate.get(scope) or {}).values()
                                     if row["status"] != "PASS")
        ranked = sorted(counts.items(), key=lambda item: (-item[1], item[0]))
        lines += [f"| {scope} | {category} | {count} |"
                  for category, count in ranked[:EXERCISM_BLOCKERS]]
    return lines


def exercism_detail(rows):
    """Markdown table with every case of one scope: status, category and first error."""
    lines = ["| Caso | Status | Categoria | Primeiro erro |", "| --- | --- | --- | --- |"]
    for name, row in rows.items():
        error = row["first_error"].replace("|", "\\|")
        lines.append(f"| {name} | {row['status']} | {row['category']} | {error} |")
    return lines


# --- published page data -------------------------------------------------------------


def parse_page_data(script):
    """The object assigned to `window.benchmarkPageData` in the generated data.js."""
    match = re.search(r"window\.benchmarkPageData = (\{.*\});", script, re.S)
    if not match:
        raise CheckError("data.js sem window.benchmarkPageData")
    return json.loads(match.group(1))


def totals_row(title, values, decimal):
    """README totals row of a suite: Native/JVM wall, CPU and memory, with `decimal`
    as the decimal separator.
    """
    wall, cpu, memory = values["wall"], values["cpu"], values["memory"]
    row = (f"| {title} | {wall[0]:.2f} / {wall[1]:.2f} s | {cpu[0]:.2f} / {cpu[1]:.2f} s "
           f"| {memory[0]:.1f} / {memory[1]:.1f} MiB |")
    return row.replace(".", decimal)


def update_totals_rows(text, data, decimal):
    """Rewrite the Native/JVM totals rows of a README table from page data."""
    number = r"[\d.,]+"
    for suite, title in SUITE_TITLES.items():
        pattern = (rf"^\| {re.escape(title)} \| {number} / {number} s \| {number} / {number} s "
                   rf"\| {number} / {number} MiB \|$")
        row = totals_row(title, data[suite], decimal)
        text = re.sub(pattern, lambda _m, row=row: row, text, flags=re.M)
    return text


# --- process and git helpers ---------------------------------------------------------


def git(*args, check=True):
    """Run git in the repository and return its stdout. A failure raises CheckError
    when `check`, and returns None otherwise.
    """
    result = subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, check=False)
    if check and result.returncode:
        raise CheckError(f"git {' '.join(args)}: {result.stderr.strip()}")
    return result.stdout if result.returncode == 0 else None


def first_line(argv):
    """First output line of `argv`, or None when it cannot run within 30 seconds."""
    try:
        result = subprocess.run(argv, capture_output=True, text=True, check=False, timeout=30)
    except (OSError, subprocess.TimeoutExpired):
        return None
    lines = (result.stdout or result.stderr).strip().splitlines()
    return lines[0] if lines else None


def sha256(path):
    """Hex SHA-256 of the file at `path`."""
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def run_logged(argv, env, out):
    """Run argv with stdout and stderr merged into `out`, one timestamped line each."""
    process = subprocess.Popen(argv, cwd=ROOT, env=env, stdout=subprocess.PIPE,
                               stderr=subprocess.STDOUT, text=True, errors="replace")
    for line in process.stdout:
        text = line.rstrip("\n")
        out.write(f"[{timestamp()}] {text}\n")
        out.flush()
    return process.wait()


class Runner:
    """Runs commands with separate logs and records their results."""

    def __init__(self, work_dir, make, memory_limit):
        """A runner logging under `work_dir/logs`; with `memory_limit`, commands run in
        the memory scope when systemd-run exists.
        """
        self.logs = work_dir / "logs"
        self.logs.mkdir(parents=True, exist_ok=True)
        self.make = make
        self.prefix = MEMORY_SCOPE if memory_limit and shutil.which("systemd-run") else []
        self.lock = Lock()
        self.count = 0
        self.stages = []

    def run(self, name, argv, extra_env=None):
        """Run argv under the memory scope; return True on success."""
        with self.lock:
            self.count += 1
            number = self.count
        slug = re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")
        log = self.logs / f"{number:02d}-{slug}.log"
        env = dict(os.environ, **(extra_env or {}))
        env.setdefault("CARGO_BUILD_JOBS", "6")
        env.setdefault("RUST_TEST_THREADS", "6")
        CONSOLE.say(f"{CONSOLE.paint('==>', 'stage')} {name}")
        start = time.monotonic()
        with log.open("w") as out:
            code = run_logged(self.prefix + argv, env, out)
        seconds = round(time.monotonic() - start)
        self.stages.append({"name": name, "ok": code == 0, "seconds": seconds})
        if code == 0:
            CONSOLE.say(f"    {CONSOLE.paint('ok', 'ok')} ({seconds // 60}m{seconds % 60:02d}s)")
            return True
        CONSOLE.say(f"    {CONSOLE.paint('FALHOU', 'failure')} (status {code}) — {log}")
        CONSOLE.raw("".join(log.read_text(errors="replace").splitlines(True)[-25:]).rstrip("\n"))
        return False

    def make_step(self, name, *targets, extra_env=None):
        """Run `make` with `targets` as one stage."""
        return self.run(name, [self.make, *targets], extra_env)


def run_group(runner, steps, jobs):
    """Run independent commands with bounded concurrency and return the names that failed."""
    def run(step):
        name, argv, env = step
        return None if runner.run(name, argv, env) else name

    if jobs == 1:
        for step in steps:
            if failure := run(step):
                return [failure]
        return []
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        return [failure for failure in pool.map(run, steps) if failure]


# --- reference (production) data ------------------------------------------------------


def read_reference(ref, path, required=True):
    """A published file from a Git ref, or from a directory with the repository layout."""
    directory = Path(ref)
    if directory.is_dir():
        file = directory / path
        if file.is_file():
            return file.read_text()
        if required:
            raise CheckError(f"{file} ausente na referência")
        return None
    return git("show", f"{ref}:{path}", check=required)


def load_reference(ref):
    """Read the production CSVs, provenance and HTTP results from the reference."""
    suites = {suite: parse_suite_csv(read_reference(ref, PUBLISHED_CSV.format(suite=suite)))
              for suite in SUITES}
    metadata = json.loads(read_reference(ref, METADATA_PATH))
    rounds = read_reference(ref, f"{HTTP_RESULTS_PATH}/rounds.csv", required=False)
    environment = read_reference(ref, f"{HTTP_RESULTS_PATH}/environment.txt", required=False)
    commit = "dir" if Path(ref).is_dir() else git("rev-parse", "--short", ref).strip()
    exercism = {scope: read_reference(ref, path, required=False)
                for scope, path in EXERCISM_REPORTS.items()}
    return {"ref": ref, "commit": commit, "suites": suites,
            "metadata": metadata, "http": parse_http_csv(rounds) if rounds else None,
            "http_environment": parse_key_values(environment or ""),
            "exercism": {scope: parse_exercism_tsv(text)
                         for scope, text in exercism.items() if text}}


def parse_key_values(text):
    """The `key: value` lines of `text` as a dict."""
    pairs = (line.split(": ", 1) for line in text.splitlines() if ": " in line)
    return {key.strip(): value.strip() for key, value in pairs}


def changed_sources(metadata, suite, names):
    """Cases whose current source hash differs from the measured production input."""
    hashes = metadata.get("input_hashes") or {}
    changed = set()
    for name in names:
        path = f"benchmarks/{suite}/{name}"
        if path in hashes and (not (ROOT / path).is_file() or sha256(ROOT / path) != hashes[path]):
            changed.add(name)
    return changed


# --- candidate measurement -------------------------------------------------------------


def candidate_environment(rows):
    """The candidate machine and toolchain, in the provenance JSON's vocabulary."""
    governor = Path("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor")
    sample = next(iter(rows.values()), {})
    lscpu = first_line(["sh", "-c", "lscpu | sed -n 's/^Model name: *//p'"])
    values = {"cpu": lscpu, "kernel": platform.platform(),
              "governor": governor.read_text().strip() if governor.is_file() else None,
              "java": first_line(["java", "-version"]), "rustc": first_line(["rustc", "--version"]),
              "cc": first_line(["cc", "--version"]),
              "clojure_version": sample.get("clojure_version"), "scale": sample.get("scale")}
    if values["scale"] is not None:
        values["scale"] = int(values["scale"])
    return {key: value for key, value in values.items() if value is not None}


def override_mismatches():
    """One mismatch per override variable set in the environment."""
    return sorted(f"override: {name} definido" for name in OVERRIDE_VARIABLES if os.environ.get(name))


def round_paths(work_dir, rounds):
    """The CSV path of every suite for each round."""
    return [{suite: work_dir / f"round-{n:02d}" / f"{suite}.csv" for suite in SUITES}
            for n in range(1, rounds + 1)]


def jvm_reference_path(work_dir, suite):
    """The production JVM rows that `suite`'s comparison reuses."""
    return work_dir / "jvm-reference" / f"{suite}.csv"


def write_jvm_references(work_dir, reference):
    """Write each suite's reusable production JVM rows; return the case names written.

    A case whose source changed since production is left out, so it runs on the JVM.
    """
    written = {}
    for suite in SUITES:
        rows = reference["suites"][suite]
        changed = changed_sources(reference["metadata"], suite, rows.keys())
        path = jvm_reference_path(work_dir, suite)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(jvm_reference_csv(rows, changed))
        written[suite] = list(parse_suite_csv(path.read_text()))
    return written


def suite_assignments(suite, csv_path, work_dir, reuse_jvm):
    """The make variables of one suite's comparison: its CSV and, when `reuse_jvm`,
    the production JVM rows it reuses.
    """
    assignments = [f"{suite.upper()}_COMPARISON_CSV={csv_path}"]
    if reuse_jvm:
        path = jvm_reference_path(work_dir, suite)
        assignments.append(f"{suite.upper()}_COMPARE_ARGS=--jvm-reference {path}")
    return assignments


def measure_suites(runner, work_dir, rounds, cpus=(), reuse_jvm=False):
    """Run every Native × JVM round; return False on the first failing round.

    Each round retains its measured executables under `work_dir/artifacts` (#657).
    With `reuse_jvm`, a case found in the production JVM rows is not run on the JVM.
    """
    for number, paths in enumerate(round_paths(work_dir, rounds), start=1):
        paths["cracking"].parent.mkdir(parents=True, exist_ok=True)
        by_suite = [suite_assignments(suite, paths[suite], work_dir, reuse_jvm) for suite in SUITES]
        assignments = [assignment for suite in by_suite for assignment in suite]
        retention = {"CLJN_BENCHMARK_ARTIFACT_DIR": str(work_dir / ARTIFACT_DIR),
                     "CLJN_BENCHMARK_ARTIFACT_ROUND": f"round-{number:02d}"}
        if cpus:
            retention["CLJN_BENCHMARK_ARTIFACT_LOCK"] = "1"
            if measure_pinned_round(runner, by_suite, retention, cpus):
                return False
            continue
        if not runner.make_step(f"benchmarks-compare round {number}/{rounds}",
                                "benchmarks-compare", *assignments, extra_env=retention):
            return False
    return True


def measure_pinned_round(runner, by_suite, retention, cpus):
    """Run each batch with one suite per core, reusing the completed release build.

    `by_suite` holds the make variables of each suite, in `SUITES` order.
    """
    for offset in range(0, len(SUITES), len(cpus)):
        batch = zip(cpus, SUITES[offset:offset + len(cpus)], by_suite[offset:])
        steps = [(f"{retention['CLJN_BENCHMARK_ARTIFACT_ROUND']} {suite} CPU {cpu}",
                  ["taskset", "-c", str(cpu), runner.make, "-o", "release",
                   f"benchmarks-compare-{suite}", *assignments], retention)
                 for cpu, suite, assignments in batch]
        if failures := run_group(runner, steps, len(steps)):
            return failures
    return []


def measured_cases(work_dir, rounds):
    """Map (round label, suite) to the benchmark names measured in that round."""
    return {(f"round-{number:02d}", suite): list(parse_suite_csv(path.read_text()))
            for number, paths in enumerate(round_paths(work_dir, rounds), start=1)
            for suite, path in paths.items()}


def compiler_path():
    """The measured compiler; PRE_RELEASE_COMPILER replaces it in tests."""
    return Path(os.environ.get("PRE_RELEASE_COMPILER", ROOT / "target/release/clojure-native"))


def read_artifact_manifest(store):
    """Rows of `store/manifest.tsv`; CheckError when absent or of another schema."""
    path = store / "manifest.tsv"
    if not path.is_file():
        raise CheckError(f"manifesto dos executáveis medidos ausente: {path}")
    with path.open(newline="") as handle:
        reader = csv.DictReader(handle, delimiter="\t")
        if tuple(reader.fieldnames or ()) != ARTIFACT_COLUMNS:
            raise CheckError(f"colunas inesperadas no manifesto {path}")
        return list(reader)


def check_retained_executable(store, row, verified):
    """Raise unless the copy retained for `row` exists with its recorded hash.

    `verified` maps each already checked hash to its size, so a deduplicated
    executable is hashed once.
    """
    if row["retention"] == ARTIFACT_OMITTED or row["elf_sha256"] in verified:
        return
    case = f"{row['round']} {row['suite']} {row['benchmark']}"
    if row["retention"] not in ARTIFACT_RETAINED:
        raise CheckError(f"retenção desconhecida '{row['retention']}' em {case}")
    path = store / "elf" / row["elf_sha256"]
    if not path.is_file():
        raise CheckError(f"executável medido ausente: {case}")
    if sha256(path) != row["elf_sha256"]:
        raise CheckError(f"executável medido corrompido: {case}")
    verified[row["elf_sha256"]] = path.stat().st_size


def verify_artifacts(store, measured, compiler_sha):
    """Summary of the measured-executable store, or CheckError without provenance.

    Every benchmark of `measured` ((round, suite) to names) needs exactly one
    manifest row built by `compiler_sha` whose retained copy, unless omitted by the
    storage budget, still has its recorded SHA-256.
    """
    rows = read_artifact_manifest(store)
    keys = collections.Counter((r["round"], r["suite"], r["benchmark"]) for r in rows)
    repeated = [key for key, count in keys.items() if count > 1]
    if repeated:
        raise CheckError(f"caso repetido no manifesto: {' '.join(repeated[0])}")
    missing = [(rnd, suite, name) for (rnd, suite), names in measured.items()
               for name in names if (rnd, suite, name) not in keys]
    if missing:
        raise CheckError(f"caso medido sem executável no manifesto: {' '.join(missing[0])}")
    if {r["compiler_sha256"] for r in rows} - {compiler_sha}:
        raise CheckError("manifesto registra outro compilador que o medido")
    verified = {}
    for row in rows:
        check_retained_executable(store, row, verified)
    return {"store": str(store.relative_to(ROOT)) if store.is_relative_to(ROOT) else str(store),
            "manifest_sha256": sha256(store / "manifest.tsv"), "rows": len(rows),
            "unique_executables": len(verified), "bytes": sum(verified.values()),
            "omitted": sum(r["retention"] == ARTIFACT_OMITTED for r in rows)}


def retain_measured_executables(state, work_dir):
    """Verify the executables of every measured round into `state`; False on failure."""
    compiler = compiler_path()
    try:
        state["artifacts"] = verify_artifacts(
            work_dir / ARTIFACT_DIR, measured_cases(work_dir, state["rounds"]),
            sha256(compiler) if compiler.is_file() else None)
    except CheckError as error:
        state["warnings"].append(f"executáveis medidos: {error}")
        return False
    return True


def jvm_summary(work_dir, written, reference):
    """Where the JVM columns of the run came from: production's measurement, and the
    cases the first round still measured on the JVM because production lacks them.
    """
    measured = {suite: [name for name in parse_suite_csv(paths[suite].read_text())
                        if name not in written[suite]]
                for paths in round_paths(work_dir, 1) for suite in SUITES}
    return {"mode": "reference", "reference": reference["metadata"].get(
        "source_commit", reference["commit"])[:7], "measured": measured}


def http_reuses_jvm(args, reference):
    """Whether the HTTP benchmark can take production's jvm-512 rows."""
    rows = reference.get("http") or []
    return not args.measure_jvm and any(row["config"] == "jvm-512" for row in rows)


def measure_http(runner, work_dir, reference_rows=None):
    """Run the HTTP benchmark refresh into the work directory; True on success.

    With `reference_rows` (production's parsed rounds), only the native server is
    measured and the published JVM rows replace the candidate's.
    """
    results = work_dir / "http" / "results"
    env = {"MAKE_BIN": runner.make, "HTTP_BENCH_RESULTS_DIR": str(results),
           "HTTP_BENCH_WORK_DIR": str(work_dir / "http" / "raw")}
    if reference_rows is not None:
        env["HTTP_BENCH_SKIP_JVM"] = "1"
    if not runner.run("http benchmark", [str(ROOT / "scripts/refresh-http-benchmark-page.sh")], env):
        return False
    if reference_rows is not None:
        rounds = results / "rounds.csv"
        rounds.write_text(merge_http_jvm(rounds.read_text(), reference_rows))
    return True


def exercism_paths(work_dir):
    """The report path of each Exercism scope."""
    return {scope: work_dir / "exercism" / f"{scope}.tsv" for scope in EXERCISM_REPORTS}


def exercism_steps(work_dir):
    """Yield commands writing separate reports for each Exercism scope."""
    script = os.environ.get("PRE_RELEASE_EXERCISM_SCRIPT",
                            str(ROOT / "benchmarks/exercism/compile-all.sh"))
    for scope, path in exercism_paths(work_dir).items():
        path.parent.mkdir(parents=True, exist_ok=True)
        yield f"exercism {scope}", [script, "--scope", scope, "--report", str(path)], {}


def aggregate_suites(work_dir, rounds):
    """Per-case medians: the official aggregator for ten rounds, Python medians otherwise."""
    paths = round_paths(work_dir, rounds)
    result = {}
    for suite in SUITES:
        files = [p[suite] for p in paths]
        if rounds == PUBLICATION_ROUNDS:
            output = work_dir / f"{suite}.csv"
            aggregator = ROOT / "scripts/aggregate-benchmark-runs.sh"
            subprocess.run([str(aggregator), str(output), *map(str, files)], cwd=ROOT, check=True,
                           capture_output=True)
            result[suite] = parse_suite_csv(output.read_text())
        else:
            result[suite] = median_rounds([parse_suite_csv(f.read_text()) for f in files])
    return result


# --- report --------------------------------------------------------------------------


def metric_label(column):
    """Display label of a metric column, or the column itself."""
    for metric in NATIVE_METRICS + HTTP_METRICS:
        if metric.column == column:
            return metric.label
    return column


def finding_line(f):
    """Markdown bullet describing finding `f`."""
    if f.kind in ("regression", "improvement", "warning") and not f.scope.startswith("exercism/"):
        return (f"- {f.scope} · {f.case} · {metric_label(f.metric)}: "
                f"{f.reference:g} -> {f.candidate:g} ({f.note})")
    return f"- {f.scope} · {f.case} · {f.metric}: {f.note}"


def totals_table(reference, candidate, names_by_suite):
    """Markdown table of the aggregate metrics of each suite, production versus
    candidate.
    """
    lines = ["| Suíte | Métrica | Prod | Candidato | Δ |", "| --- | --- | ---: | ---: | ---: |"]
    for suite in SUITES:
        names = names_by_suite.get(suite) or []
        if not names:
            continue
        for metric in NATIVE_METRICS:
            r = aggregate(reference[suite], names, metric.column, metric.aggregate)
            c = aggregate(candidate[suite], names, metric.column, metric.aggregate)
            lines.append(f"| {SUITE_TITLES[suite]} | {metric.label} | {r:.2f} | {c:.2f} "
                         f"| {note_for(r, c)} |")
    return lines


def render_report(context):
    """Markdown report with the verdict, stages, totals and every finding."""
    findings = context["findings"]
    lines = [f"# Pre-release check: {context['verdict']}", "",
             f"- Candidato: `{context['candidate_commit']}` · referência (prod): "
             f"`{context['reference_ref']}` medida em `{context['reference_commit']}`",
             f"- Rodadas Native × JVM: {context['rounds']} · fator de tolerância: "
             f"{context['factor']}", *jvm_lines(context), "", "## Etapas", ""]
    lines += [f"- {s['name']}: {'ok' if s['ok'] else 'FALHOU'} ({s['seconds']} s)"
              for s in context["stages"]] or ["- nenhuma"]
    lines += ["", "## Ambiente", ""]
    lines += [f"- {m}" for m in context["mismatches"]] or ["- igual ao de produção"]
    lines += [f"- aviso: {w}" for w in context["warnings"]]
    if context.get("totals"):
        lines += ["", "## Totais por suíte (casos comparáveis)", "", *context["totals"]]
    lines += exercism_section(context.get("exercism"))
    lines += artifacts_section(context.get("artifacts"))
    titles = (("failure", "Falhas"), ("regression", "Regressões"), ("warning", "Avisos"),
              ("improvement", "Melhorias"), ("changed", "Fontes alteradas (não julgadas)"),
              ("new", "Casos novos"))
    for kind, title in titles:
        selected = [f for f in findings if f.kind == kind]
        if selected:
            lines += ["", f"## {title} ({len(selected)})", "", *map(finding_line, selected)]
    return "\n".join(lines) + "\n"


def jvm_lines(context):
    """Report lines naming where the JVM measurements of the run came from."""
    jvm = context.get("jvm")
    if not jvm:
        return []
    if jvm["mode"] == "measured":
        lines = ["- JVM: medida nesta execução (`--measure-jvm`)"]
    else:
        measured = sum(len(names) for names in jvm["measured"].values())
        lines = [f"- JVM: reaproveitada de prod (`{jvm['reference']}`); "
                 f"{measured} caso(s) sem referência medidos na JVM"]
    if context.get("http_jvm"):
        origin = "reaproveitada de prod" if context["http_jvm"] == "reference" else "medida nesta execução"
        lines.append(f"- JVM do HTTP: {origin}")
    return lines


def artifacts_section(artifacts):
    """Report lines describing the retained measured executables (#657)."""
    if not artifacts:
        return []
    return ["", "## Executáveis medidos", "",
            f"- {artifacts['rows']} casos × rodadas · {artifacts['unique_executables']} "
            f"executáveis únicos · {artifacts['bytes'] / 2**20:.1f} MiB · "
            f"{artifacts['omitted']} omitidos pelo orçamento",
            f"- `{artifacts['store']}` · manifesto SHA-256 `{artifacts['manifest_sha256']}`"]


def exercism_section(exercism):
    """Report lines for the Exercism totals, blockers and per-case table."""
    if not exercism:
        return []
    lines = ["", "## Compatibilidade Exercism", "", *exercism["table"],
             "", "### Primeiros bloqueadores", "", *exercism["blockers"]]
    if exercism.get("detail"):
        lines += ["", f"### Casos ({EXERCISM_DETAIL_SCOPE})", "", *exercism["detail"]]
    return lines


def print_summary(context, work_dir):
    """Compact console summary: verdict, counts and the first regressions or failures."""
    counts = {k: sum(f.kind == k for f in context["findings"])
              for k in ("failure", "regression", "improvement", "warning")}
    verdict = CONSOLE.paint(context["verdict"], VERDICT_STYLES[context["verdict"]])
    CONSOLE.say()
    CONSOLE.say(f"VEREDITO: {verdict} · falhas {counts['failure']} · regressões "
                f"{counts['regression']} · melhorias {counts['improvement']} · avisos "
                f"{counts['warning']}")
    for mismatch in context["mismatches"]:
        CONSOLE.say(f"  ambiente: {mismatch}", "warning")
    for warning in context["warnings"]:
        CONSOLE.say(f"  aviso: {warning}", "warning")
    for line in context.get("totals", [])[2:]:
        CONSOLE.say("  " + line)
    for line in (context.get("exercism") or {}).get("table", []):
        CONSOLE.say("  " + line)
    shown = [f for f in context["findings"] if f.kind in ("failure", "regression")][:12]
    for finding in shown:
        CONSOLE.say("  " + finding_line(finding)[2:], finding.kind)
    CONSOLE.say(f"Relatório: {work_dir / 'report.md'}")


# --- publication -----------------------------------------------------------------------


def publish(work_dir, state, reference, runner):
    """Copy the candidate results into the published paths and regenerate the page."""
    for suite in SUITES:
        shutil.copyfile(work_dir / f"{suite}.csv", ROOT / PUBLISHED_CSV.format(suite=suite))
    renderer = ROOT / "scripts/render-benchmark-page-data.sh"
    subprocess.run([str(renderer), *(str(ROOT / PUBLISHED_CSV.format(suite=s)) for s in SUITES),
                    str(ROOT / PAGE_DATA_PATH)], cwd=ROOT, check=True, capture_output=True)
    write_metadata(work_dir, state, reference)
    if state.get("exercism"):
        for scope, path in exercism_paths(work_dir).items():
            shutil.copyfile(path, ROOT / EXERCISM_REPORTS[scope])
    targets = ["benchmarks-charts"]
    if state.get("http"):
        for name in ("rounds.csv", "environment.txt"):
            shutil.copyfile(work_dir / "http" / "results" / name, ROOT / HTTP_RESULTS_PATH / name)
        targets.append("benchmarks-http-charts")
    if not runner.make_step("charts", *targets):
        raise CheckError("falha ao gerar os gráficos")
    data = parse_page_data((ROOT / PAGE_DATA_PATH).read_text())
    for document, decimal in TOTALS_DOCUMENTS.items():
        path = ROOT / document
        if path.is_file():
            path.write_text(update_totals_rows(path.read_text(), data, decimal))
    return stale_mentions(reference)


def stale_mentions(reference):
    """Prose that still cites the replaced production commits; reviewed by hand."""
    commits = {reference["metadata"].get("source_commit", "")[:7],
               reference["http_environment"].get("compiler", "")[:7]} - {""}
    if not commits:
        return []
    found = git("grep", "-n", "-E", "|".join(commits), "--", "*.md", ":!CHANGELOG.md",
                check=False) or ""
    return found.splitlines()


def write_metadata(work_dir, state, reference):
    """Provenance JSON for the newly published Native × JVM medians."""
    published = {PUBLISHED_CSV.format(suite=s): sha256(ROOT / PUBLISHED_CSV.format(suite=s))
                 for s in SUITES}
    raw = {str(p.relative_to(work_dir)): sha256(p)
           for paths in round_paths(work_dir, state["rounds"]) for p in paths.values()}
    inputs = {}
    for suite in SUITES:
        names = [*parse_suite_csv((work_dir / f"{suite}.csv").read_text()), "expected.tsv"]
        for name in names:
            path = ROOT / "benchmarks" / suite / name
            inputs[str(path.relative_to(ROOT))] = sha256(path)
    jars = {str(p.relative_to(ROOT)): sha256(p)
            for p in sorted((ROOT / "target/benchmark-clojure").glob("**/*.jar"))}
    compiler = ROOT / "target/release/clojure-native"
    metadata = {
        "source_commit": state["source_commit"],
        "measured_date": state["started_at"][:10],
        "started_at_utc": state["started_at"],
        "command": "scripts/pre-release-check.py",
        "rounds": state["rounds"],
        "profiles": reference["metadata"].get("profiles"),
        "raw_directory": str(work_dir.relative_to(ROOT)) if work_dir.is_relative_to(ROOT) else str(work_dir),
        "native_compiler_sha256": sha256(compiler) if compiler.is_file() else None,
        "compiler_behavior_check": "Passed before measurement: " + ", ".join(
            f"make {' '.join(t)}" for _, t in TEST_STAGES),
        **state["environment"],
        "affinity": state.get("affinity"),
        "input_hashes": inputs,
        "tracked_tree_clean_at_start": state["tree_clean"],
        "benchmark_environment_overrides": {n: os.environ.get(n, "unset") for n in OVERRIDE_VARIABLES},
        "jvm_artifact_sha256": jars,
        "jvm_measurements": state.get("jvm"),
        "http_jvm_rounds": state.get("http_jvm"),
        "completed_at_utc": state["completed_at"],
        "status": "completed and validated",
        "raw_comparisons": sum(len(parse_suite_csv(p.read_text())) for p in
                               (q for paths in round_paths(work_dir, state["rounds"])
                                for q in paths.values())),
        "raw_csv_sha256": raw,
        "measured_executables": state.get("artifacts"),
        "published_csv_sha256": published,
    }
    (ROOT / METADATA_PATH).write_text(json.dumps(metadata, indent=2, ensure_ascii=False) + "\n")


# --- orchestration ---------------------------------------------------------------------


def now_utc():
    """Current UTC time in ISO 8601, to the second."""
    return datetime.datetime.now(datetime.timezone.utc).replace(microsecond=0).isoformat()


def run_parallel_checks(args, runner, work_dir):
    """Join all correctness jobs before allowing the benchmark phase to start."""
    budget = max(1, len(os.sched_getaffinity(0)) // args.check_jobs)
    env = {key: str(min(int(os.environ.get(key, "6")), budget))
           for key in ("CARGO_BUILD_JOBS", "RUST_TEST_THREADS")}
    stages = TEST_STAGES[:-1] if not args.skip_tests else ()
    steps = [(name, [runner.make, *targets], env) for name, targets in stages]
    if failures := run_group(runner, steps, args.check_jobs):
        return failures
    if not runner.make_step("release", "release", extra_env=env):
        return ["release"]

    steps = []
    if not args.skip_tests:
        steps.extend((f"checksums {suite}", [runner.make, "-o", "release", f"benchmarks-{suite}"], env)
                     for suite in SUITES)
    if not args.skip_exercism:
        steps.extend(exercism_steps(work_dir))
    return run_group(runner, steps, args.check_jobs)


def run_measurements(args, runner, work_dir, reference):
    """Tests then measurements; returns the persisted state of the run.

    Unless `--measure-jvm`, the JVM columns come from `reference` (production): only
    cases it lacks run on the JVM, and the HTTP benchmark measures the native server.
    """
    state = {"rounds": args.rounds, "http": False, "exercism": False,
             "tests_ran": not args.skip_tests,
             "started_at": now_utc(),
             "source_commit": (git("rev-parse", "HEAD", check=False) or "unknown").strip(),
             "tree_clean": git("status", "--porcelain", "--untracked-files=no", check=False) == "",
             "affinity": format_affinity(), "failed": [], "warnings": []}
    state["benchmark_cpus"] = args.benchmark_cpus or []
    state["check_jobs"] = args.check_jobs
    if args.benchmark_cpus:
        state["warnings"].append(f"medições diagnósticas nas CPUs {args.benchmark_cpus}")
    if args.check_jobs > 1:
        state["failed"].extend(run_parallel_checks(args, runner, work_dir))
        if state["failed"]:
            return state
        state["exercism"] = not args.skip_exercism
    else:
        stages = [] if args.skip_tests else TEST_STAGES
        for name, targets in stages:
            if not runner.make_step(name, *targets):
                state["failed"].append(name)
                return state
        if not runner.make_step("release", "release"):
            state["failed"].append("release")
            return state
        if not args.skip_exercism:
            if run_group(runner, exercism_steps(work_dir), 1):
                state["failed"].append("exercism")
                return state
            state["exercism"] = True
    load = os.getloadavg()[0]
    if load > 1.5:
        state["warnings"].append(f"carga do sistema {load:.1f} antes da medição")
    written = None if args.measure_jvm else write_jvm_references(work_dir, reference)
    if not measure_suites(runner, work_dir, args.rounds, args.benchmark_cpus,
                          reuse_jvm=written is not None):
        state["failed"].append("benchmarks-compare")
        return state
    state["jvm"] = ({"mode": "measured"} if written is None
                    else jvm_summary(work_dir, written, reference))
    if not retain_measured_executables(state, work_dir):
        state["failed"].append("artifacts")
        return state
    if not args.skip_http:
        http_reference = reference["http"] if http_reuses_jvm(args, reference) else None
        state["http_jvm"] = "reference" if http_reference is not None else "measured"
        if not measure_http(runner, work_dir, http_reference):
            state["failed"].append("http")
            return state
        state["http"] = True
    state["completed_at"] = now_utc()
    return state


def format_affinity():
    """CPU affinity of this process as `first-last`, or None."""
    cpus = sorted(os.sched_getaffinity(0)) if hasattr(os, "sched_getaffinity") else []
    return f"{cpus[0]}-{cpus[-1]}" if cpus else None


def judge_exercism_reports(state, reference, work_dir):
    """Exercism findings and report tables, or ([], None) when the stage did not run."""
    if not state.get("exercism"):
        return [], None
    candidate = {scope: parse_exercism_tsv(path.read_text())
                 for scope, path in exercism_paths(work_dir).items()}
    findings = []
    for scope, rows in candidate.items():
        if scope in reference["exercism"]:
            findings += judge_exercism(scope, reference["exercism"][scope], rows)
    section = {"table": exercism_table(reference["exercism"], candidate),
               "blockers": exercism_blockers(candidate),
               "detail": exercism_detail(candidate.get(EXERCISM_DETAIL_SCOPE, {}))}
    return findings, section


def judge(state, reference, work_dir, factor):
    """Findings, environment mismatches and the suite totals table of one run."""
    candidate = aggregate_suites(work_dir, state["rounds"])
    findings, names_by_suite = [], {}
    for suite in SUITES:
        changed = changed_sources(reference["metadata"], suite, reference["suites"][suite].keys())
        findings += judge_suite(suite, reference["suites"][suite], candidate[suite], changed, factor)
        _, names_by_suite[suite] = comparable_cases(suite, reference["suites"][suite],
                                                    candidate[suite], changed)
    environment = candidate_environment(candidate["cormen"])
    state["environment"] = environment
    mismatches = environment_mismatches(reference["metadata"], environment) + override_mismatches()
    if state.get("http") and reference["http"] is not None:
        http_dir = work_dir / "http" / "results"
        findings += judge_http(reference["http"], parse_http_csv((http_dir / "rounds.csv").read_text()),
                               factor)
        mismatches += environment_mismatches(
            reference["http_environment"],
            parse_key_values((http_dir / "environment.txt").read_text()),
            keys=HTTP_ENVIRONMENT_KEYS, prefix="http.")
    totals = totals_table(reference["suites"], candidate, names_by_suite)
    return findings, mismatches, totals


def finish(context, work_dir):
    """Write report.md and verdict.json, print the summary and return the verdict's
    exit code.
    """
    (work_dir / "report.md").write_text(render_report(context))
    serializable = dict(context, findings=[asdict(f) for f in context["findings"]])
    (work_dir / "verdict.json").write_text(json.dumps(serializable, indent=2, ensure_ascii=False) + "\n")
    print_summary(context, work_dir)
    return EXIT_CODES[context["verdict"]]


def base_context(args, state, reference):
    """The initial report context of a run, with a FALHA verdict until judged."""
    return {"verdict": "FALHA", "candidate_commit": state["source_commit"][:7],
            "reference_ref": reference["ref"], "reference_commit": reference["metadata"].get(
                "source_commit", reference["commit"])[:7],
            "rounds": state["rounds"], "factor": args.tolerance_factor,
            "stages": state.get("stages", []), "mismatches": [], "warnings": state["warnings"],
            "findings": [], "totals": [], "exercism": None, "published": False,
            "artifacts": state.get("artifacts"), "jvm": state.get("jvm"),
            "http_jvm": state.get("http_jvm")}


def publication_blocker(args, context, state):
    """Why the run cannot be published, or None."""
    if state.get("benchmark_cpus"):
        return "publicação exige o perfil serial de benchmark"
    if args.no_publish:
        return "publicação desativada (--no-publish)"
    if state["rounds"] != PUBLICATION_ROUNDS:
        return f"publicação exige {PUBLICATION_ROUNDS} rodadas"
    if not state["tests_ran"]:
        return "publicação exige as etapas de teste"
    if context["verdict"] == "APROVADO" or (args.force_publish and context["verdict"] != "FALHA"):
        return None
    return f"veredito {context['verdict']}"


def parse_args(argv):
    """Parse the command line."""
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--rounds", type=int, default=PUBLICATION_ROUNDS,
                        help="rodadas Native × JVM (publicação exige 10)")
    parser.add_argument("--reference", default="origin/master",
                        help="ref Git ou diretório com os dados de prod")
    parser.add_argument("--no-fetch", action="store_true", help="não atualiza a referência")
    parser.add_argument("--work-dir", type=Path, help="diretório dos logs e resultados")
    parser.add_argument("--rejudge", type=Path, metavar="DIR",
                        help="julga de novo as medições de uma execução anterior")
    parser.add_argument("--check-jobs", type=int, default=1, help="etapas de validação simultâneas")
    parser.add_argument("--benchmark-cpus", default="", help="CPUs para suítes paralelas (ex.: 2,3)")
    parser.add_argument("--skip-tests", action="store_true", help="pula as etapas de teste")
    parser.add_argument("--skip-http", action="store_true", help="pula o benchmark HTTP")
    parser.add_argument("--skip-exercism", action="store_true",
                        help="pula a compilação dos escopos Exercism")
    parser.add_argument("--color", choices=("auto", "always", "never"), default="auto",
                        help="cores nos status e no veredito (padrão: auto)")
    parser.add_argument("--tolerance-factor", type=float, default=1.0,
                        help="multiplica as tolerâncias de ruído (0 = estrito)")
    parser.add_argument("--allow-env-mismatch", action="store_true",
                        help="julga mesmo com ambiente diferente do de prod")
    parser.add_argument("--measure-jvm", action="store_true",
                        help="mede a JVM em todas as rodadas em vez de reaproveitar a de prod")
    parser.add_argument("--no-publish", action="store_true", help="não atualiza página e gráficos")
    parser.add_argument("--force-publish", action="store_true",
                        help="publica mesmo com regressão ou ambiente divergente")
    parser.add_argument("--make", default=os.environ.get("MAKE_BIN", "make"))
    parser.add_argument("--no-memory-limit", action="store_true",
                        help="não usa systemd-run com MemoryMax=16G")
    args = parser.parse_args(argv)
    if args.rounds < 1:
        parser.error("--rounds deve ser positivo")
    if args.check_jobs < 1:
        parser.error("--check-jobs deve ser positivo")
    if args.benchmark_cpus:
        args.benchmark_cpus = parse_benchmark_cpus(parser, args.benchmark_cpus)
    return args


def parse_benchmark_cpus(parser, value):
    """Validate the CPU list against the CPUs allowed for this process."""
    if not re.fullmatch(r"[0-9]+(?:,[0-9]+){0,2}", value):
        parser.error("--benchmark-cpus aceita de uma a três CPUs separadas por vírgula")
    cpus = [int(cpu) for cpu in value.split(",")]
    if len(set(cpus)) != len(cpus) or not set(cpus) <= os.sched_getaffinity(0):
        parser.error("--benchmark-cpus exige CPUs distintas e disponíveis")
    if not shutil.which("taskset") or not shutil.which("flock"):
        parser.error("--benchmark-cpus exige taskset e flock")
    return cpus


def prepare(args):
    """Work directory, runner and production data, loaded before any long stage."""
    stamp = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    work_dir = (args.rejudge or args.work_dir or ROOT / "target/pre-release-check" / stamp).resolve()
    work_dir.mkdir(parents=True, exist_ok=True)
    runner = Runner(work_dir, args.make, not args.no_memory_limit)
    if not args.no_fetch and not Path(args.reference).is_dir():
        remote, _, branch = args.reference.partition("/")
        git("fetch", "-q", remote, branch)
    reference = load_reference(args.reference)
    CONSOLE.say(f"Referência (prod): {args.reference} · medição de "
                f"{reference['metadata'].get('source_commit', '?')[:7]} · trabalho em {work_dir}")
    return work_dir, runner, reference


def main(argv):
    """Run or rejudge the check; return the process exit code."""
    args = parse_args(argv)
    CONSOLE.color = color_enabled(args.color, sys.stdout.isatty(), os.environ)
    try:
        work_dir, runner, reference = prepare(args)
    except CheckError as error:
        CONSOLE.say(f"erro: {error}", "failure", stream=sys.stderr)
        return EXIT_CODES["FALHA"]
    if args.rejudge:
        state = json.loads((work_dir / "state.json").read_text())
    else:
        state = run_measurements(args, runner, work_dir, reference)
        state["stages"] = runner.stages
        (work_dir / "state.json").write_text(json.dumps(state, indent=2) + "\n")
    context = base_context(args, state, reference)
    if state["failed"]:
        return finish(context, work_dir)
    try:
        findings, mismatches, totals = judge(state, reference, work_dir, args.tolerance_factor)
        exercism_findings, exercism = judge_exercism_reports(state, reference, work_dir)
    except (CheckError, subprocess.CalledProcessError) as error:
        context["warnings"] = context["warnings"] + [f"julgamento impossível: {error}"]
        return finish(context, work_dir)
    if args.allow_env_mismatch:
        context["warnings"] = context["warnings"] + [f"ignorado: {m}" for m in mismatches]
        mismatches = []
    findings += exercism_findings
    context.update(findings=findings, mismatches=mismatches, totals=totals, exercism=exercism,
                   verdict=decide(findings, mismatches, []))
    blocker = publication_blocker(args, context, state)
    if blocker:
        context["warnings"] = context["warnings"] + [f"não publicado: {blocker}"]
    else:
        try:
            stale = publish(work_dir, state, reference, runner)
        except (CheckError, OSError, subprocess.CalledProcessError) as error:
            context["warnings"] = context["warnings"] + [f"publicação falhou: {error}"]
            context["verdict"] = "FALHA"
            return finish(context, work_dir)
        context["published"] = True
        context["warnings"] = context["warnings"] + [f"revisar texto: {line}" for line in stale]
    return finish(context, work_dir)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
