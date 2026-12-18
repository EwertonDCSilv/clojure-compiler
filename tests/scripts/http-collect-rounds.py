#!/usr/bin/env python3
"""Tests of benchmarks/http/protobuf-ui/collect-rounds.py (#679).

A recorded round (tests/scripts/fixtures/http-round) is copied twice: once as
recorded, before round.json carried `connection_mode`, and once marked `close`.
The collector must report keep-alive for the first, close for the second, and
sort the rows by mode.
"""
import csv
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
COLLECTOR = ROOT / "benchmarks/http/protobuf-ui/collect-rounds.py"
FIXTURE = ROOT / "tests/scripts/fixtures/http-round"


def write_round(results, round_number, mode):
    """Copy the fixture as round `round_number`; `mode` None keeps it legacy."""
    target = results / "native" / f"c32-r{round_number}"
    shutil.copytree(FIXTURE, target)
    meta = json.loads((target / "round.json").read_text())
    meta["round"] = round_number
    if mode is not None:
        meta["connection_mode"] = mode
    (target / "round.json").write_text(json.dumps(meta))


def collect(results, output):
    """Run the collector and return its rows."""
    done = subprocess.run([sys.executable, str(COLLECTOR), str(results), str(output)],
                          capture_output=True, text=True, check=False)
    assert done.returncode == 0, done.stderr
    with open(output, newline="") as handle:
        return list(csv.DictReader(handle))


def main():
    """Check that collect-rounds orders rounds by connection mode and keeps them valid."""
    with tempfile.TemporaryDirectory() as work:
        results = Path(work) / "rounds"
        write_round(results, 1, None)
        write_round(results, 2, "close")
        rows = collect(results, Path(work) / "rounds.csv")
    assert [row["connection_mode"] for row in rows] == ["close", "keep-alive"], rows
    assert [row["round"] for row in rows] == ["2", "1"], rows
    assert all(row["valid"] == "True" for row in rows), rows
    print("http collect-rounds: ok")


if __name__ == "__main__":
    main()
