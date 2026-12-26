# lisp-bench: Native × SBCL × C

[Central benchmark catalog](../README.md) ·
[Program catalog](programs.tsv) ·
[Versioned report](results/report.md) ·
[A/A qualification](results/aa/ab-report.md) ·
[Structural metrics](structure/metrics.tsv)

This suite answers one question: how far is a native executable from a mature
optimizing Lisp compiler on the same algorithms? It is the external reference for
the IR roadmap (epic #1157, issue #1158). The other suites compare Native with
Clojure/JVM.

Each of the 20 programs exists in four versions that print the same text:

| Version | Source | Build |
| --- | --- | --- |
| Native | [`clj/`](clj/) | `clojure-native build` with the default options |
| SBCL generic | [`cl/benches.lisp`](cl/benches.lisp) | SBCL 2.2.9, `(optimize (speed 3) (safety 1))`, no type declarations |
| SBCL typed | [`cl/typed.lisp`](cl/typed.lisp) | SBCL 2.2.9, `fixnum`/`double-float` declarations, `(safety 0)` |
| C | [`c/benches.c`](c/benches.c) | `cc -O2 -lm`; 16 programs, without `deriv`, `hof`, `hmap` and `record` |

The generic SBCL version is the fair reference for Clojure, which has no type
declarations. The typed version and C bound what static types and unchecked
arithmetic can reach.

## Programs

Nine programs make up the 2026-12-23 baseline: `fib`, `tak`, `loop`, `float`,
`cons`, `vec`, `hof`, `hmap` and `record`. The other eleven come from the Gabriel
benchmarks (`takl`, `ctak`, `deriv`, `destructive`, `browse`, `fibfp`), from the
Computer Language Benchmarks Game (`nbody`, `spectral-norm`, `binary-trees`,
`fannkuch`), plus a string builder (`string-build`). All of them are original
implementations of the published algorithms. [`programs.tsv`](programs.tsv)
describes each one.

## Run

```bash
make lisp-bench                                   # every program, 3 runs
make lisp-bench LISP_BENCH_ARGS='--runs 5 --only fib,tak'
make test-lisp-bench                              # offline report and gate tests
make lisp-bench-ab LISP_BENCH_AB_ARGS='--control-compiler /tmp/master/clojure-native --milestone ML1'
```

`run.sh` needs `perf`, `taskset`, GNU `time`, `cc` and Docker. The SBCL image is
built from [`sbcl/Dockerfile`](sbcl/Dockerfile), which pins Ubuntu 24.04 by digest
and the `sbcl` package by version. For each program, the script:

1. builds the four versions; a compilation failure stops the run;
2. checks that every version prints the native output, and stops on a divergence;
3. runs `perf stat -r N -e instructions:u,task-clock` on one CPU (`taskset -c 11`
   by default), then a separate run under `/usr/bin/time -f %M` for maximum RSS;
4. appends the averages to `results/raw.tsv`.

[`report.py`](report.py) then writes `results/report.md`. It has the per-program
Native/SBCL ratios of instructions and CPU time, plus their geometric means over
the baseline programs and over all programs. A ratio above 1 means the native
program is slower.

## A/B gate

[`compare.sh`](compare.sh) compares a control and a candidate build (#1159). The
two sides may differ by compiler binary (`--control-compiler`,
`--candidate-compiler`), by build options (`--control-flags`, `--candidate-flags`),
or by both. The script:

1. builds every selected program on both sides, and stops if their outputs
   differ;
2. measures `instructions:u` and `task-clock` in `--pairs` alternated pairs per
   program (default 7). Odd pairs run the control first, even pairs the
   candidate;
3. measures SBCL generic once per program, because its instruction count is
   deterministic;
4. writes `ab-raw.tsv` and lets [`gate.py`](gate.py) write `ab-report.md`.

The decision, from D15 and D16 of the IR plan:

- **Regression:** a case regresses when every paired candidate/control
  instruction ratio exceeds 1 by more than the noise. The noise is the larger of
  0.5% and the control's own relative spread. One regression rejects the
  candidate.
- **Time:** it uses the same rule with a 2% floor, and is only reported.
- **Milestone:** `--milestone ML` checks a target from
  [`milestones.tsv`](milestones.tsv), which holds the targets of epic #1157 in
  candidate/SBCL generic instructions over the nine baseline programs. A
  milestone without limits (`-`) means no worse than the control in aggregate. A
  run without every baseline program reports the milestone as not checked, and
  is rejected.
- **Cormen:** `--cormen-report` appends the report of
  [`../cormen/compare-ir.sh`](../cormen/compare-ir.sh). An epic PR then carries a
  single A/B report.

Both compilers default to `target/release/clojure-native`. The script refuses
to compare a binary with itself under the same options, unless `--aa` asks for an
A/A run. It exits with 1 when the candidate is rejected. The A/A qualification in
[`results/aa/`](results/aa/ab-report.md) runs both sides on the same compiler
with `--aa`, and records the noise of each case.

## Structural baseline

[`structure.sh`](structure.sh) builds every program with `--ir-stats` and
`--link-report` (#492). [`structure.py`](structure.py) then collects one row per
program, scope, function and metric into
[`structure/baseline.tsv`](structure/baseline.tsv):

| Scope | Rows | Origin |
| --- | --- | --- |
| `fn` | each compiled function of the program itself | x86-64 sentinels of [`scripts/asm-patterns.py`](../../scripts/asm-patterns.py) |
| `lambda` | the sum over `__lambda_N`, whose numbering is not stable | x86-64 sentinels |
| `core` | the sum over compiled `clojure_*` namespaces | x86-64 sentinels |
| `ir` | the whole object | portable `--ir-stats` counters |
| `manifest` | runtime modules linked | `--link-report` |

[`structure/metrics.tsv`](structure/metrics.tsv) defines each metric, its unit,
origin and limit. The limit is the allowed relative increase per row: `0` means
the row must not grow, and `-` marks an informational metric, whose changes are
reported and never reject. Specialization counters are informational, for
example, because their growth is the goal.

`make lisp-structure` checks a fresh collection against the baseline. It rejects
the run in three cases:

- a row grows beyond its limit;
- a baseline row is missing, such as a lost function symbol;
- the toolchain, Cranelift version, target, build options or objdump version
  differ from the baseline header.

The check never writes the baseline. Regenerating it is the explicit `make
lisp-structure-baseline`, and its diff belongs in the PR that changes the
generated code. To compare a candidate with a control compiler, write a
baseline with `CLJN_NATIVE=<control> benchmarks/lisp/structure.sh
--write-baseline --baseline /tmp/control.tsv`. Then check the candidate with
`--baseline /tmp/control.tsv`.

The x86 sentinels are heuristics over AT&T `objdump` text. A linear scan tracks
which registers hold a `lea`-materialized symbol, and ignores control flow.
They count what remains after Cranelift, so they differ from the portable
counters by design. For example, `gc_sp_stores` counts the stores to the
`gc_sp` global left in the code, while `--ir-stats` `gc_sp_global_stores` counts
what codegen emits. Likewise, `gc_stack_stores` counts every shadow-stack write,
while `root_stores` counts only the fixed local slots. Neither kind sets a
universal target, such as one `lea` per function or zero register calls.
Static counts are structural evidence, not time: the A/B gate measures
execution.

## Interpreting results

- Instruction counts are the stable signal across runs. CPU time depends on the
  machine, its frequency scaling and its load. Compare results only from the same
  machine and revision.
- An SBCL executable maps its whole image (15–75 MiB RSS here), so RSS ratios
  against SBCL measure the runtime footprint, not the program.
- Short programs include process start-up: the native runtime initialization and
  the SBCL core mapping.
- C and typed SBCL are lower bounds, not targets: they drop Clojure semantics such
  as overflow checks, boxing and persistent collections.

## Baseline reproduction (2026-12-25)

The [versioned report](results/report.md) reproduces the 2026-12-23 baseline by
instruction count: the geometric mean of Native/SBCL generic over the nine
baseline programs is 5.38×, against 5.31× then (+1.3%), and SBCL counts are
identical. The time mean is 3.14×, against 3.9× then. The difference is `hof`
alone: with about the same instruction count, the baseline measured it at
2277 ms and 5187 ms in two runs, and this suite measures 459 ms (±0.5%). Without
`hof`, the two time means are 2.97× and 2.82× (−5%); without `hof` and `hmap`,
both are 2.65×. The old `hof` time therefore came from the machine, not from the
generated code.
