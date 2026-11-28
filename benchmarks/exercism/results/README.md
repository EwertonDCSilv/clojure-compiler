# Exercism: Native × Clojure/JVM

[Benchmark catalog](../../README.md) · [Suite guide](../README.md) ·
[CSV](extreme.csv) · [Measurement provenance](../../results/native-jvm-metadata.json)

Measured on **2026-11-28**, compiler
[`73f6dd4`](https://github.com/EwertonDCSilv/clojure-compiler/commit/73f6dd4c485f204a7d9ad18324b5f07787e4d89a).
The official publication command was:

```bash
CARGO_NET_OFFLINE=true make benchmark-page-refresh
```

Ten complete rounds compare all 98 workloads: 8 belong to this suite.
The workflow validates case identity, scale 25, Clojure 1.12.5, statuses and
checksums across every round before publishing per-case medians. It regenerates
`docs/assets/benchmarks/data.js` and invokes `make benchmarks-charts` for all 18 SVGs.
Raw CSVs remain in `target/benchmark-page-refresh.RufklN/`; the provenance file records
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
- Wall time totals: Native **18.72 s**, JVM **8.68 s**.
- CPU totals: Native **18.66 s**, JVM **12.65 s**.
- Median per-case RSS: Native **7.8 MiB**, JVM **429.1 MiB**.
- Native uses less wall time in **3** cases, less CPU in
  **4**, and less RSS in **7**.
- Median ratios JVM/Native: wall **0.594×**,
  CPU **1.166×**, RSS **59.058×**.
- Compilation totals: Native **12027 ms**, JVM AOT
  **4149 ms**.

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
| `01-practice/01-accumulate.clj` | 0.55 / 0.73 | -24.7% | 0.55 / 1.22 | -55.3% | 8.2 / 467.4 | -98.2% |
| `01-practice/02-binary-search.clj` | 0.28 / 0.47 | -40.4% | 0.27 / 0.90 | -69.8% | 1.6 / 233.4 | -99.3% |
| `01-practice/03-hello-world.clj` | 0.47 / 0.34 | +39.7% | 0.47 / 0.73 | -36.1% | 7.6 / 100.8 | -92.4% |
| `01-practice/04-knapsack.clj` | 3.45 / 1.16 | +197.4% | 3.44 / 1.77 | +94.4% | 1736.5 / 390.8 | +344.3% |
| `01-practice/05-prime-factors.clj` | 9.07 / 3.47 | +161.4% | 9.05 / 4.06 | +122.9% | 16.0 / 949.9 | -98.3% |
| `01-practice/06-square-root.clj` | 0.18 / 0.37 | -51.4% | 0.18 / 0.80 | -77.4% | 1.5 / 120.8 | -98.7% |
| `01-practice/07-two-fer.clj` | 1.77 / 0.84 | +111.3% | 1.77 / 1.36 | +30.1% | 8.0 / 470.3 | -98.3% |
| `02-concept/01-annalyns-infiltration.clj` | 2.94 / 1.30 | +125.8% | 2.94 / 1.81 | +62.2% | 1.5 / 594.8 | -99.7% |
