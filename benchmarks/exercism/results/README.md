# Exercism: Native × Clojure/JVM

[Benchmark catalog](../../README.md) · [Suite guide](../README.md) ·
[CSV](extreme.csv) · [Measurement provenance](../../results/native-jvm-metadata.json)

Measured on **2026-12-11**, compiler
[`74b43d6`](https://github.com/EwertonDCSilv/clojure-compiler/commit/74b43d656b525b93b469ccb4da711357da7d4774).
The official publication command was:

```bash
make pre-release-check
```

Ten complete rounds compare all 98 workloads: 8 belong to this suite.
The workflow validates case identity, scale 25, Clojure 1.12.5, statuses and
checksums across every round before publishing per-case medians. It regenerates
`docs/assets/benchmarks/data.js` and invokes `make benchmarks-charts` for all 18 SVGs.
Raw CSVs remain in `target/pre-release-check/20261211T201033Z/`; the provenance file records
all 30 raw CSV hashes, source inputs and the verified release-compiler hash.

The earlier [native-only Cormen A/B](../../cormen/results/issue-196/README.md) remains
a separate experiment; its unpromoted optimization result is not replaced here.

[Upstream attribution](../UPSTREAM.md) · [Practice inventory](compilation.tsv) ·
[All-files inventory](all-files.tsv) · [Implementation plan](../IMPLEMENTATION_PLAN.md)

Pinned upstream: `exercism/clojure` revision `4a4c4fd0eb5a232ad1e5f2b81c751bfbfcbd0190`.

## Environment and methodology

| Item | Value |
| --- | --- |
| Host | Linux 6.14.0-37-generic, x86_64 |
| CPU | AMD Ryzen 5 8600G, 6 cores / 12 threads |
| Affinity / governor | 0-11 / performance |
| Rust / C | Rust 1.97.1 / GCC 14.2.0 |
| JVM | OpenJDK 21.0.9, Clojure 1.12.5 AOT, HotSpot enabled |
| Native compiler | Cargo release; IR none; Cranelift none; C runtime -O3 |
| Workload | scale 25, normal GC, ten complete rounds |

Compilation and execution are measured separately. Execution includes process
startup; the JVM can use parallel JIT/GC. This is a fresh Native/JVM comparison,
not a paired cross-commit experiment establishing an optimization's causal effect.
A native duration below the timer resolution can be zero; its time ratio remains
blank rather than being replaced with a fabricated minimum.

## Result

- **8/8** workloads: OK, matching Native/JVM checksums in all ten rounds.
- Wall time totals: Native **9.08 s**, JVM **8.16 s**.
- CPU totals: Native **9.06 s**, JVM **11.88 s**.
- Median per-case RSS: Native **5.3 MiB**, JVM **428.9 MiB**.
- Native uses less wall time in **5** cases, less CPU in
  **6**, and less RSS in **8**.
- Median ratios JVM/Native: wall **1.605×**,
  CPU **2.687×**, RSS **80.822×**.
- Compilation totals: Native **20986 ms**, JVM AOT
  **3785 ms**.

Totals above sum the per-case median values. They are not a median of whole-round
sums, and must not be substituted for the ratios from the paired native A/B gate.

## Separate compatibility inventory

The compatibility matrices below come from `make exercism-compatibility`, rerun on
compiler `74b43d6` in the same `make pre-release-check` run as this performance publication.

- 101 public reference implementations compiled.
- 42 passed `clojure-native build`.
- 59 failed at a tracked first blocker.
- All 13 official concept exemplars are versioned as conformance cases; 10 compile, while
  the stricter executable state is 9 active and 4 expected failures.
- Across complete official solutions, the current compiler inventory is 52/114 passing.
- The complete checkout contains 493 Clojure files: 179 build individually and 314
  fail. This includes 101 practice references, 13 concept exemplars, 120 source/stub
  files, 114 tests, 113 `project.clj` files, 30 generators and 2 tooling files.
- For practice references, the largest first-blocker groups are missing core functions
  (`34`), unavailable namespaces/other compiler gaps (`18`), missing symbols (`4`) and
  missing arities (`3`).

## Charts

Generated from this CSV by the Makefile:

### Wall time

[![Native/JVM wall time by case](charts/wall-time.svg)](charts/wall-time.svg)

### Total CPU

[![Native/JVM CPU by case](charts/cpu-time.svg)](charts/cpu-time.svg)

### Peak RSS

[![Native/JVM peak RSS by case](charts/memory-rss.svg)](charts/memory-rss.svg)

## Per-case summary

Generated with `LC_ALL=C benchmarks/render-benchmark-summary.sh`.
`N/J` denotes Native/JVM; delta is `(Native - JVM) / JVM`.

| Caso | Tempo N/J (s) | Δ tempo | CPU N/J (s) | Δ CPU | RSS N/J (MiB) | Δ RSS |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `01-practice/01-accumulate.clj` | 0.41 / 0.69 | -39.4% | 0.41 / 1.16 | -64.7% | 5.8 / 466.6 | -98.8% |
| `01-practice/02-binary-search.clj` | 0.21 / 0.45 | -52.8% | 0.21 / 0.85 | -75.4% | 1.9 / 231.4 | -99.2% |
| `01-practice/03-hello-world.clj` | 0.34 / 0.32 | +7.9% | 0.34 / 0.68 | -50.0% | 5.8 / 96.4 | -94.0% |
| `01-practice/04-knapsack.clj` | 0.54 / 1.08 | -50.2% | 0.54 / 1.68 | -67.8% | 4.9 / 391.1 | -98.8% |
| `01-practice/05-prime-factors.clj` | 4.77 / 3.25 | +46.8% | 4.76 / 3.78 | +25.9% | 5.7 / 996.3 | -99.4% |
| `01-practice/06-square-root.clj` | 0.18 / 0.35 | -49.3% | 0.18 / 0.75 | -76.0% | 1.8 / 120.1 | -98.5% |
| `01-practice/07-two-fer.clj` | 0.50 / 0.78 | -35.9% | 0.49 / 1.26 | -60.7% | 5.8 / 469.6 | -98.8% |
| `02-concept/01-annalyns-infiltration.clj` | 2.13 / 1.25 | +70.4% | 2.13 / 1.72 | +24.2% | 1.7 / 595.4 | -99.7% |
