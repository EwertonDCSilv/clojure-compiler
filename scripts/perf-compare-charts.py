#!/usr/bin/env python3
"""Draws the case-by-case charts of master, base candidate and candidate (#1174).

Usage:
    perf-compare-charts.py --master DIR --base DIR --candidate DIR --out-dir DIR
        [--subtitle TEXT]

Writes one PNG per suite with data, `<out-dir>/<suite>.png`: three panels
(instructions, CPU, maximum RSS) with one row per case and two horizontal bars,
the candidate's percent change against master and against the base. A bar left
of zero means the candidate is lower. A case without the reference has no bar.
`--subtitle` names each side's configuration on every figure. Needs matplotlib
(any 3.x); the directory layouts are those of `scripts/perf_compare`.
"""

from __future__ import annotations

import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import perf_compare as pc  # noqa: E402

# Categorical slots 1 and 2 of the reference palette (validated adjacent pair).
SERIES = (("× master", "master", "#257de0"), ("× base", "base", "#f47230"))
PANEL = {"ins": "Instruções (Δ%)", "cpu": "Tempo de CPU (Δ%)", "rss": "Memória RSS máx. (Δ%)"}
TEXT, MUTED, GRID = "#191919", "#666666", "#e6e6e6"
ROW_INCHES = 0.24


def series(rows: list[pc.Row], metric: str, side: str) -> list[float | None]:
    """The candidate's percent change against `side` for `metric`, row by row."""
    return [pc.delta(r.candidate.get(metric), getattr(r, side).get(metric)) for r in rows]


def draw_panel(ax, rows: list[pc.Row], metric: str) -> None:
    """Two bar series (against master and base) of `metric` on axes `ax`."""
    height = 0.38
    for offset, (label, side, color) in zip((-height / 2, height / 2), SERIES):
        changes = series(rows, metric, side)
        ys = [i + offset for i, c in enumerate(changes) if c is not None]
        xs = [c for c in changes if c is not None]
        ax.barh(ys, xs, height=height, color=color, label=label, edgecolor="white", linewidth=1)
    ax.axvline(0, color=MUTED, linewidth=1)
    ax.set_title(PANEL[metric], color=TEXT, fontsize=10, loc="left")
    ax.grid(axis="x", color=GRID, linewidth=0.8)
    ax.set_axisbelow(True)
    ax.tick_params(colors=MUTED, labelsize=8)
    ax.tick_params(axis="y", length=0)
    for spine in ax.spines.values():
        spine.set_visible(False)


def draw_suite(plt, suite: str, rows: list[pc.Row], subtitle: str, path: Path) -> None:
    """Write the three-panel PNG of `suite` to `path`."""
    fig, axes = plt.subplots(1, len(pc.METRICS), sharey=True,
                             figsize=(15, 1.6 + ROW_INCHES * len(rows)), constrained_layout=True)
    for ax, metric in zip(axes, pc.METRICS):
        draw_panel(ax, rows, metric)
    axes[0].set_yticks(range(len(rows)), [r.case for r in rows], fontsize=8, color=TEXT)
    axes[0].invert_yaxis()
    handles, labels = axes[0].get_legend_handles_labels()
    fig.legend(handles, labels, loc="upper right", ncols=2, frameon=False, fontsize=9)
    fig.suptitle(f"{suite}: candidato × master e × candidato-base (negativo = candidato menor)",
                 x=0.01, ha="left", color=TEXT, fontsize=12)
    if subtitle:
        fig.supxlabel(subtitle, x=0.01, ha="left", color=MUTED, fontsize=7)
    fig.savefig(path, dpi=130, facecolor="white")
    plt.close(fig)


def by_suite(rows: list[pc.Row]) -> dict[str, list[pc.Row]]:
    """`rows` grouped by suite, in suite order, without empty suites."""
    groups = {s: [r for r in rows if r.suite == s] for s in pc.SUITES}
    return {s: g for s, g in groups.items() if g}


def parse(argv: list[str]) -> argparse.Namespace:
    """The command line."""
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for side in ("master", "base", "candidate"):
        p.add_argument(f"--{side}", required=True, help=f"{side} data directory")
    p.add_argument("--out-dir", required=True, help="directory of the PNG files")
    p.add_argument("--subtitle", default="", help="configuration of each side, shown on every chart")
    return p.parse_args(argv)


def main(argv: list[str]) -> int:
    args = parse(argv)
    try:
        import matplotlib
        matplotlib.use("Agg")
        import matplotlib.pyplot as plt
    except ImportError:
        print("erro: perf-compare-charts.py precisa do matplotlib (pip install matplotlib)", file=sys.stderr)
        return 2
    rows = pc.pair_rows(pc.load_master(Path(args.master)), pc.load_candidate(Path(args.base)),
                        pc.load_candidate(Path(args.candidate)))
    out = Path(args.out_dir)
    out.mkdir(parents=True, exist_ok=True)
    for suite, group in by_suite(rows).items():
        draw_suite(plt, suite, group, args.subtitle, out / f"{suite}.png")
        print(out / f"{suite}.png")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
