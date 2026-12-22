# Exercism: Native × Clojure/JVM

[Benchmark catalog](../../README.md) · [Suite guide](../README.md) ·
[CSV](extreme.csv) · [Measurement provenance](../../results/native-jvm-metadata.json)

Measured on **2026-12-22**, compiler
[`1200b86`](https://github.com/EwertonDCSilv/clojure-compiler/commit/1200b86b7e3c14569e3ea643e7d3dfb492b4745b).
The official publication command was:

```bash
make pre-release-check
```

Ten complete rounds compare all 98 workloads: 8 belong to this suite.
The workflow validates case identity, scale 25, Clojure 1.12.5, statuses and
checksums across every round before publishing per-case medians. It regenerates
`docs/assets/benchmarks/data.js` and invokes `make benchmarks-charts` for all 18 SVGs.
Raw CSVs remain in `target/pre-release-check/20261222T013229Z/`; the provenance file records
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
- Wall time totals: Native **7.51 s**, JVM **8.16 s**.
- CPU totals: Native **7.49 s**, JVM **11.88 s**.
- Median per-case RSS: Native **4.7 MiB**, JVM **428.9 MiB**.
- Native uses less wall time in **5** cases, less CPU in
  **7**, and less RSS in **8**.
- Median ratios JVM/Native: wall **1.735×**,
  CPU **2.872×**, RSS **98.368×**.
- Compilation totals: Native **3596 ms**, JVM AOT
  **3784 ms**.

Totals above sum the per-case median values. They are not a median of whole-round
sums, and must not be substituted for the ratios from the paired native A/B gate.

## Separate compatibility inventory

The compatibility matrices below come from the same `make pre-release-check` run
on compiler `1200b86` as this performance publication.

- 101 public reference implementations were attempted. 68 passed and 33 failed
  at a tracked first blocker.
- 11/13 concept exemplars compile; executable conformance has
  10 active cases and 3 expected failures.
- Across complete official solutions, 79/114 compile.
- Across the checkout, 213/493 Clojure files build individually.
- Practice reference first blockers: other compiler gaps (`15`), missing core functions
  (`15`), missing arities (`2`) and missing symbols (`1`).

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
| `01-practice/01-accumulate.clj` | 0.39 / 0.69 | -43.1% | 0.39 / 1.16 | -66.4% | 4.8 / 466.6 | -99.0% |
| `01-practice/02-binary-search.clj` | 0.19 / 0.45 | -57.3% | 0.19 / 0.85 | -77.8% | 1.8 / 231.4 | -99.2% |
| `01-practice/03-hello-world.clj` | 0.33 / 0.32 | +4.8% | 0.32 / 0.68 | -52.9% | 4.7 / 96.4 | -95.1% |
| `01-practice/04-knapsack.clj` | 0.42 / 1.08 | -61.3% | 0.42 / 1.68 | -74.9% | 4.7 / 391.1 | -98.8% |
| `01-practice/05-prime-factors.clj` | 3.47 / 3.25 | +6.8% | 3.46 / 3.78 | -8.5% | 4.7 / 996.3 | -99.5% |
| `01-practice/06-square-root.clj` | 0.17 / 0.35 | -52.1% | 0.17 / 0.75 | -77.3% | 1.7 / 120.1 | -98.6% |
| `01-practice/07-two-fer.clj` | 0.46 / 0.78 | -41.7% | 0.46 / 1.26 | -63.9% | 4.8 / 469.6 | -99.0% |
| `02-concept/01-annalyns-infiltration.clj` | 2.08 / 1.25 | +66.8% | 2.08 / 1.72 | +21.3% | 1.8 / 595.4 | -99.7% |
