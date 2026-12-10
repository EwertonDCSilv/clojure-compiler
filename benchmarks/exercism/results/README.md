# Exercism: Native × Clojure/JVM

[Benchmark catalog](../../README.md) · [Suite guide](../README.md) ·
[CSV](extreme.csv) · [Measurement provenance](../../results/native-jvm-metadata.json)

Measured on **2026-12-10**, compiler
[`39c981e`](https://github.com/EwertonDCSilv/clojure-compiler/commit/39c981eb7ddc46ca75fd955009388e9873b50d39).
The official publication command was:

```bash
make pre-release-check
```

Ten complete rounds compare all 98 workloads: 8 belong to this suite.
The workflow validates case identity, scale 25, Clojure 1.12.5, statuses and
checksums across every round before publishing per-case medians. It regenerates
`docs/assets/benchmarks/data.js` and invokes `make benchmarks-charts` for all 18 SVGs.
Raw CSVs remain in `target/pre-release-check/20261210T181639Z/`; the provenance file records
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
- Wall time totals: Native **14.57 s**, JVM **8.25 s**.
- CPU totals: Native **14.55 s**, JVM **12.09 s**.
- Median per-case RSS: Native **5.2 MiB**, JVM **428.8 MiB**.
- Native uses less wall time in **4** cases, less CPU in
  **5**, and less RSS in **8**.
- Median ratios JVM/Native: wall **1.128×**,
  CPU **2.069×**, RSS **80.734×**.
- Compilation totals: Native **19364 ms**, JVM AOT
  **3822 ms**.

Totals above sum the per-case median values. They are not a median of whole-round
sums, and must not be substituted for the ratios from the paired native A/B gate.

## Separate compatibility inventory

The compatibility matrices below come from `make exercism-compatibility`, rerun on
compiler `39c981e` right after this performance publication.

- 101 public reference implementations compiled.
- 40 passed `clojure-native build`.
- 61 failed at a tracked first blocker.
- All 13 official concept exemplars are versioned as conformance cases; 10 compile, while
  the stricter executable state is 9 active and 4 expected failures.
- Across complete official solutions, the current compiler inventory is 50/114 passing.
- The complete checkout contains 493 Clojure files: 177 build individually and 316
  fail. This includes 101 practice references, 13 concept exemplars, 120 source/stub
  files, 114 tests, 113 `project.clj` files, 30 generators and 2 tooling files.
- For practice references, the largest first-blocker groups are missing core functions
  (`34`), unavailable namespaces/other compiler gaps (`18`), missing arities (`5`) and
  missing symbols (`4`).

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
| `01-practice/01-accumulate.clj` | 0.42 / 0.67 | -37.3% | 0.41 / 1.14 | -63.6% | 5.9 / 464.6 | -98.7% |
| `01-practice/02-binary-search.clj` | 0.27 / 0.43 | -37.9% | 0.27 / 0.85 | -68.2% | 1.8 / 231.3 | -99.2% |
| `01-practice/03-hello-world.clj` | 0.50 / 0.33 | +51.5% | 0.50 / 0.72 | -31.0% | 7.4 / 102.3 | -92.8% |
| `01-practice/04-knapsack.clj` | 0.62 / 1.10 | -43.2% | 0.62 / 1.68 | -62.8% | 4.8 / 393.1 | -98.8% |
| `01-practice/05-prime-factors.clj` | 8.54 / 3.34 | +155.7% | 8.54 / 3.91 | +118.3% | 5.7 / 938.1 | -99.4% |
| `01-practice/06-square-root.clj` | 0.18 / 0.35 | -48.6% | 0.18 / 0.73 | -75.5% | 1.8 / 113.7 | -98.4% |
| `01-practice/07-two-fer.clj` | 1.52 / 0.79 | +94.3% | 1.51 / 1.27 | +18.8% | 7.8 / 471.7 | -98.3% |
| `02-concept/01-annalyns-infiltration.clj` | 2.51 / 1.24 | +102.4% | 2.51 / 1.77 | +41.4% | 1.8 / 598.4 | -99.7% |
