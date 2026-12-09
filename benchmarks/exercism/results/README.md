# Exercism: Native × Clojure/JVM

[Benchmark catalog](../../README.md) · [Suite guide](../README.md) ·
[CSV](extreme.csv) · [Measurement provenance](../../results/native-jvm-metadata.json)

Measured on **2026-12-08**, compiler
[`e8f104c`](https://github.com/EwertonDCSilv/clojure-compiler/commit/e8f104ca0921b2c6dc001f07f98d85ea8916a5b2).
The official publication command was:

```bash
make benchmark-page-refresh
```

Ten complete rounds compare all 98 workloads: 8 belong to this suite.
The workflow validates case identity, scale 25, Clojure 1.12.5, statuses and
checksums across every round before publishing per-case medians. It regenerates
`docs/assets/benchmarks/data.js` and invokes `make benchmarks-charts` for all 18 SVGs.
Raw CSVs remain in `target/benchmark-page-refresh.9NTp9E/`; the provenance file records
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
- Wall time totals: Native **14.94 s**, JVM **8.38 s**.
- CPU totals: Native **14.90 s**, JVM **12.19 s**.
- Median per-case RSS: Native **5.3 MiB**, JVM **427.2 MiB**.
- Native uses less wall time in **4** cases, less CPU in
  **5**, and less RSS in **8**.
- Median ratios JVM/Native: wall **1.010×**,
  CPU **1.862×**, RSS **80.806×**.
- Compilation totals: Native **19395 ms**, JVM AOT
  **3884 ms**.

Totals above sum the per-case median values. They are not a median of whole-round
sums, and must not be substituted for the ratios from the paired native A/B gate.

## Separate compatibility inventory

The compatibility matrices below retain their original corpus/compiler audit;
this performance publication does not rerun `make exercism-compatibility`.

- 101 public reference implementations compiled.
- 7 passed `clojure-native build`.
- 94 failed at a tracked first blocker.
- All 13 official concept exemplars are versioned as conformance cases; 3 compile, while
  the stricter executable state is 2 active and 11 expected failures.
- Across complete official solutions, the current compiler inventory is 10/114 passing.
- The complete checkout contains 493 Clojure files: 117 build individually and 376
  fail. This includes 101 practice references, 13 concept exemplars, 120 source/stub
  files, 114 tests, 113 `project.clj` files, 30 generators and 2 tooling files.
- For practice references, the largest first-blocker groups are missing core functions
  (`25`), regex (`16`), unavailable namespaces/other compiler gaps (`16`) and missing
  core macros (`8`).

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
| `01-practice/01-accumulate.clj` | 0.51 / 0.71 | -28.2% | 0.51 / 1.18 | -56.8% | 5.8 / 463.8 | -98.8% |
| `01-practice/02-binary-search.clj` | 0.27 / 0.45 | -39.3% | 0.27 / 0.88 | -69.1% | 1.9 / 235.1 | -99.2% |
| `01-practice/03-hello-world.clj` | 0.51 / 0.32 | +59.4% | 0.50 / 0.70 | -29.1% | 7.5 / 99.1 | -92.5% |
| `01-practice/04-knapsack.clj` | 0.63 / 1.15 | -45.2% | 0.63 / 1.72 | -63.4% | 4.8 / 390.6 | -98.8% |
| `01-practice/05-prime-factors.clj` | 8.62 / 3.33 | +158.6% | 8.62 / 3.90 | +120.9% | 5.7 / 921.2 | -99.4% |
| `01-practice/06-square-root.clj` | 0.19 / 0.36 | -47.2% | 0.18 / 0.74 | -75.7% | 1.9 / 113.9 | -98.4% |
| `01-practice/07-two-fer.clj` | 1.68 / 0.81 | +106.1% | 1.68 / 1.32 | +26.8% | 7.8 / 470.8 | -98.3% |
| `02-concept/01-annalyns-infiltration.clj` | 2.53 / 1.24 | +104.0% | 2.52 / 1.75 | +44.4% | 1.9 / 591.5 | -99.7% |
