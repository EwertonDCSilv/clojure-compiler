#!/usr/bin/env python3
"""Collect the round directories written by round.sh into rounds.csv (#353).

Usage: collect-rounds.py RESULTS_DIR OUTPUT_CSV

Each `<runtime>/c<connections>-r<round>/` directory holds `round.json`, the wrk
report (`http.txt`), cgroup `cpu.stat` before/after the window and memory
snapshots. A round is valid when the scope saw no OOM kill, no `memory.max`
event and no swap, ran exactly one server process and served the reference
payload before and after the load. `connection_mode` is the client mode
(`keep-alive` or `close`, #679); rounds recorded before the field used wrk's
default keep-alive requests. Exits with status 1 when the directory has
no rounds or any round is invalid, so a refresh never publishes a bad run.
"""
import csv
import json
import re
import sys
from pathlib import Path

UNIT_MS = {"us": 1e-3, "ms": 1.0, "s": 1e3, "m": 60e3}
MIB = 1 / 1048576
FIELDS = [
    "config", "connection_mode", "concurrency", "round", "seconds", "requests", "goodput",
    "p50_ms", "p90_ms", "p99_ms", "lat_max_ms", "timeouts", "non2xx", "cpu_us_per_req",
    "cpu_util", "rss_idle_mib", "anon_peak_mib", "cg_peak_mib", "hwm_mib", "threads",
    "startup_health_ms", "startup_screen_ms", "first_sha_ok", "after_sha_ok", "oom_kill", "valid",
]


def latency_ms(token):
    """A wrk latency token such as `4.08ms` in milliseconds, or None."""
    match = re.fullmatch(r"([\d.]+)(us|ms|s|m)", token)
    return float(match.group(1)) * UNIT_MS[match.group(2)] if match else None


def parse_wrk(text):
    """Request count, duration, percentiles and error counters of a wrk report."""
    requests = re.search(r"(\d+) requests in ([\d.]+)(s|m)", text)
    out = {"requests": int(requests.group(1)),
           "duration_s": float(requests.group(2)) * (60 if requests.group(3) == "m" else 1)}
    for pct in ("50", "90", "99"):
        match = re.search(rf"^\s+{pct}%\s+(\S+)", text, re.M)
        out[f"p{pct}_ms"] = latency_ms(match.group(1)) if match else None
    latency = re.search(r"Latency\s+\S+\s+\S+\s+(\S+)", text)
    out["lat_max_ms"] = latency_ms(latency.group(1)) if latency else None
    errors = re.search(r"Socket errors: connect \d+, read \d+, write \d+, timeout (\d+)", text)
    out["timeouts"] = int(errors.group(1)) if errors else 0
    non2xx = re.search(r"Non-2xx or 3xx responses: (\d+)", text)
    out["non2xx"] = int(non2xx.group(1)) if non2xx else 0
    return out


def key_values(path):
    """`name value` (or `Name: value kB`) integer pairs of a snapshot file."""
    values = {}
    for line in path.read_text().splitlines():
        parts = line.replace(":", " ").split()
        if len(parts) >= 2 and parts[1].isdigit():
            values[parts[0]] = int(parts[1])
    return values


def invalid_reasons(meta, swap_max):
    """Why a round must not be published; empty for a valid round."""
    checks = [(meta["oom_kill"], "oom_kill"), (meta["events_max"], "memory.events max"),
              (swap_max, "swap"), (meta["server_processes"] != 1, "processes"),
              (not (meta["first_sha_ok"] and meta["after_sha_ok"]), "payload")]
    return [reason for failed, reason in checks if failed]


def round_row(directory):
    """The CSV row of one round directory."""
    meta = json.loads((directory / "round.json").read_text())
    http = parse_wrk((directory / "http.txt").read_text())
    cpu = key_values(directory / "cpu-stat-after.txt")["usage_usec"] - \
        key_values(directory / "cpu-stat-before.txt")["usage_usec"]
    idle, end = key_values(directory / "memory-idle.txt"), key_values(directory / "memory-end.txt")
    series = [line.split() for line in (directory / "memory-series.txt").read_text().splitlines()
              if len(line.split()) == 4]
    anon_peak = max([int(sample[2]) for sample in series] + [end.get("anon", 0)])
    swap_max = max([int(sample[3]) for sample in series] + [end.get("swap", 0)])
    good = http["requests"] - http["non2xx"]
    reasons = invalid_reasons(meta, swap_max)
    return {
        "connection_mode": "keep-alive",
        **meta, **http,
        "goodput": good / http["duration_s"],
        "cpu_us_per_req": cpu / good if good else None,
        "cpu_util": cpu / 1e6 / (meta["window_ns"] / 1e9),
        "rss_idle_mib": idle["VmRSS"] / 1024,
        "anon_peak_mib": anon_peak * MIB,
        "cg_peak_mib": end["peak"] * MIB,
        "hwm_mib": end["VmHWM"] / 1024,
        "threads": end.get("Threads"),
        "valid": not reasons,
        "invalid_reasons": reasons,
    }


def csv_value(value):
    """Format one CSV cell: floats rounded to three decimals."""
    return round(value, 3) if isinstance(value, float) else value


def main(results_dir, output_csv):
    """Write every round under `results_dir` to `output_csv`, sorted by connection
    mode, concurrency, configuration and round; return 1 when there is no round
    or any round is invalid.
    """
    rows = [round_row(path.parent) for path in sorted(Path(results_dir).glob("*/c*-r*/round.json"))]
    if not rows:
        print(f"nenhuma rodada em {results_dir}", file=sys.stderr)
        return 1
    rows.sort(key=lambda row: (row["connection_mode"], row["concurrency"], row["config"], row["round"]))
    with open(output_csv, "w", newline="") as handle:
        writer = csv.writer(handle)
        writer.writerow(FIELDS)
        writer.writerows([csv_value(row[field]) for field in FIELDS] for row in rows)
    invalid = [(row["config"], row["concurrency"], row["round"], row["invalid_reasons"])
               for row in rows if not row["valid"]]
    if invalid:
        print(f"rodadas inválidas: {invalid}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    if len(sys.argv) != 3:
        print("uso: collect-rounds.py RESULTADOS SAIDA_CSV", file=sys.stderr)
        sys.exit(2)
    sys.exit(main(sys.argv[1], sys.argv[2]))
