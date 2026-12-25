#!/usr/bin/env python3
"""Differential fuzzing of core-macro expansion (#1202), the `macroexpand`
profile of the fuzz targets (`make fuzz-macroexpand`, beside `fuzz-reader`).

Each case draws a program from the grammar in `scripts/macro_fuzz/grammar.py`
with its own seed, derived from `--seed` and the case index, and runs it on
the pinned JVM Clojure, as a compiled program and on the bootstrap
interpreter. An expression whose printed result differs between the engines
is shrunk to a local minimum (`scripts/macro_fuzz/shrink.py`) and written to
`--out` as a draft fixture: `input.clj`, the JVM's `expected.stdout`, every
engine's result in `outcomes.txt` and a `case.toml.draft` to complete with
its tracking issue before it moves under `tests/conformance/`.

`--replay CASE_SEED` reruns one reported case; `--print` shows its program.
Without a JVM classpath (`--no-jvm`, or no pinned jars under
`target/benchmark-clojure/`), only the two native engines are compared. The
exit status is 1 when a case diverged, 0 otherwise.
"""

from __future__ import annotations

import argparse
from pathlib import Path
import random
import sys
from typing import Callable

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts" / "macro_fuzz"))

from engines import Engines, Outcome, absent, divergent_ids  # noqa: E402
from grammar import Generator, Tree, program, render  # noqa: E402
from shrink import shrink  # noqa: E402

PINNED_JVM = ROOT / "target" / "benchmark-clojure" / "clojure-1.12.5"
"""The pinned Clojure 1.12.5 jars the benchmark and oracle scripts install."""

MASK64 = (1 << 64) - 1


def case_seed(seed: int, index: int) -> int:
    """The SplitMix64 seed of case `index` of a run seeded with `seed`."""
    z = (seed + (index + 1) * 0x9E3779B97F4A7C15) & MASK64
    z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & MASK64
    z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & MASK64
    return z ^ (z >> 31)


def expressions(seed: int, count: int, max_depth: int) -> list[Tree]:
    """The `count` expressions of the case with seed `seed`."""
    generator = Generator(random.Random(seed), max_depth)
    return [generator.expression() for _ in range(count)]


def describe(outcomes: dict[str, Outcome], index: int) -> str:
    """One line per engine: its result for expression `index` or its failure."""
    lines = []
    for name, outcome in outcomes.items():
        result = outcome.results.get(index, f"<ausente: {outcome.failure or 'sem saída'}>")
        lines.append(f"{name}: {result}")
    return "\n".join(lines)


def draft_manifest(name: str, outcomes: dict[str, Outcome]) -> str:
    """A `case.toml` draft for finding `name`, its reason the engine results."""
    summary = "; ".join(f"{engine} {outcome.results.get(0, outcome.failure)}"
                        for engine, outcome in outcomes.items())
    return "\n".join([
        f'id = "b.macros.fuzz_{name.replace("-", "_")}"',
        'level = "B"', 'area = "semantics/macros"', 'status = "xfail"', 'class = "spec"',
        'target = "build-run"', 'engines = ["aot", "bootstrap"]', 'oracle = "equal"',
        "timeout_ms = 15000", "gc_stress = false",
        f'reason = "Macroexpansion fuzz finding (#1202): {summary.replace(chr(34), chr(39))}."',
        'tracking = "<issue URL>"', "",
    ])


def record(out: Path, name: str, tree: Tree, outcomes: dict[str, Outcome]) -> Path:
    """Writes the shrunk finding `tree` as draft fixture `name` under `out`."""
    directory = out / name
    directory.mkdir(parents=True, exist_ok=True)
    (directory / "input.clj").write_text(program([tree]), encoding="utf-8")
    if "jvm" in outcomes and 0 in outcomes["jvm"].results:
        (directory / "expected.stdout").write_text(f"0 {outcomes['jvm'].results[0]}\n", encoding="utf-8")
    (directory / "outcomes.txt").write_text(describe(outcomes, 0) + "\n", encoding="utf-8")
    (directory / "case.toml.draft").write_text(draft_manifest(name, outcomes), encoding="utf-8")
    return directory


def alone(engines: Engines, tree: Tree) -> dict[str, Outcome]:
    """The outcomes of a program holding only `tree`, as expression 0."""
    return engines.run(program([tree]))


def same_divergence(engines: Engines, signature: frozenset[str]) -> Callable[[Tree], bool]:
    """Whether a candidate diverges with the engines of `signature`, and only
    them, printing no result: a reduction that breaks the program on another
    engine, the JVM above all, is a different finding."""
    def check(candidate: Tree) -> bool:
        outcomes = alone(engines, candidate)
        return bool(divergent_ids(outcomes, range(1))) and absent(outcomes, 0) == signature
    return check


def shrink_finding(seed: int, index: int, tree: Tree, args: argparse.Namespace,
                   engines: Engines) -> bool:
    """Confirms expression `index` of case `seed` diverges alone, as a whole
    program that fails on one engine hides the others' results, then shrinks
    and records it. Returns whether it was a finding."""
    outcomes = alone(engines, tree)
    if not divergent_ids(outcomes, range(1)):
        return False
    shrunk, spent = shrink(tree, same_divergence(engines, absent(outcomes, 0)), args.shrink_budget)
    final = alone(engines, shrunk) if shrunk is not tree else outcomes
    name = f"{seed:016x}-{index}"
    directory = record(Path(args.out), name, shrunk, final)
    print(f"divergência {name} ({spent} reduções): {render(shrunk)}\n"
          f"{describe(final, 0)}\n  -> {directory}")
    return True


def run_case(seed: int, args: argparse.Namespace, engines: Engines) -> int:
    """Runs case `seed`, then shrinks and records each expression that
    diverges alone; returns the number of findings."""
    trees = expressions(seed, args.expressions, args.max_depth)
    if args.print:
        print(program(trees), end="")
    outcomes = engines.run(program(trees))
    return sum(shrink_finding(seed, index, trees[index], args, engines)
               for index in divergent_ids(outcomes, range(len(trees))))


def parse_args(argv: list[str]) -> argparse.Namespace:
    """The command line of the fuzzer."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--compiler", default=str(ROOT / "target" / "release" / "clojure-native"))
    parser.add_argument("--jvm-classpath", default=f"{PINNED_JVM}/*" if PINNED_JVM.is_dir() else None)
    parser.add_argument("--no-jvm", action="store_true", help="compare only the native engines")
    parser.add_argument("--seed", type=lambda text: int(text, 0), default=0xC10E5EED89)
    parser.add_argument("--iterations", type=int, default=20)
    parser.add_argument("--replay", type=lambda text: int(text, 0), help="rerun one case seed")
    parser.add_argument("--print", action="store_true", help="print each case's program")
    parser.add_argument("--expressions", type=int, default=12, help="expressions per program")
    parser.add_argument("--max-depth", type=int, default=4)
    parser.add_argument("--shrink-budget", type=int, default=40)
    parser.add_argument("--timeout", type=float, default=60.0)
    parser.add_argument("--out", default=str(ROOT / "target" / "fuzz-macroexpand"))
    return parser.parse_args(argv)


def main(argv: list[str]) -> int:
    """Runs the requested cases; 1 when any diverged."""
    args = parse_args(argv)
    classpath = None if args.no_jvm else args.jvm_classpath
    engines = Engines(Path(args.compiler), classpath, args.timeout)
    seeds = [args.replay] if args.replay is not None else \
        [case_seed(args.seed, index) for index in range(args.iterations)]
    findings = 0
    for seed in seeds:
        print(f"caso {seed:#018x}", flush=True)
        findings += run_case(seed, args, engines)
    print(f"{len(seeds)} casos, {findings} divergências; motores: {', '.join(engines.names())}")
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
