# Exercism: Native × Clojure/JVM

[Benchmark catalog](../../README.md) · [Suite guide](../README.md) ·
[CSV](extreme.csv) · [Measurement provenance](../../results/native-jvm-metadata.json)

Measured on **2026-12-30**, compiler
[`68ba56e`](https://github.com/EwertonDCSilv/clojure-compiler/commit/68ba56e6566937a3af68aa32eee8220288410f3e).
The official publication command was:

```bash
make pre-release-check
```

Ten complete rounds compare all 98 workloads: 8 belong to this suite.
The workflow validates case identity, scale 25, Clojure 1.12.5, statuses and
checksums across every round before publishing per-case medians. It regenerates
`docs/assets/benchmarks/data.js` and invokes `make benchmarks-charts` for all 18 SVGs.
Raw CSVs remain in the check's local work directory (not versioned); the provenance file records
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
- Wall time totals: Native **5.77 s**, JVM **8.16 s**.
- CPU totals: Native **5.75 s**, JVM **11.88 s**.
- Median per-case RSS: Native **5.0 MiB**, JVM **428.9 MiB**.
- Native uses less wall time in **6** cases, less CPU in
  **8**, and less RSS in **8**.
- Median ratios JVM/Native: wall **2.250×**,
  CPU **3.563×**, RSS **93.935×**.
- Compilation totals: Native **1342 ms**, JVM AOT
  **3784 ms**.

Totals above sum the per-case median values. They are not a median of whole-round
sums, and must not be substituted for the ratios from the paired native A/B gate.

## Separate compatibility inventory

The compatibility matrices below come from the same `make pre-release-check` run
on compiler `68ba56e` as this performance publication.

- 101 public reference implementations were attempted. 79 passed and 22 failed
  at a tracked first blocker.
- 11/13 concept exemplars compile; executable conformance has
  10 active cases and 3 expected failures.
- Across complete official solutions, 90/114 compile.
- Across the checkout, 225/493 Clojure files build individually.
- Practice reference first blockers: other compiler gaps (`14`), missing core functions
  (`7`) and missing arities (`1`).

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
| `01-practice/01-accumulate.clj` | 0.23 / 0.69 | -66.4% | 0.23 / 1.16 | -80.2% | 5.0 / 466.6 | -98.9% |
| `01-practice/02-binary-search.clj` | 0.14 / 0.45 | -69.7% | 0.13 / 0.85 | -84.8% | 1.9 / 231.4 | -99.2% |
| `01-practice/03-hello-world.clj` | 0.33 / 0.32 | +4.8% | 0.33 / 0.68 | -52.2% | 5.0 / 96.4 | -94.8% |
| `01-practice/04-knapsack.clj` | 0.40 / 1.08 | -63.6% | 0.39 / 1.68 | -76.7% | 5.0 / 391.1 | -98.7% |
| `01-practice/05-prime-factors.clj` | 2.59 / 3.25 | -20.3% | 2.59 / 3.78 | -31.5% | 4.9 / 996.3 | -99.5% |
| `01-practice/06-square-root.clj` | 0.06 / 0.35 | -83.1% | 0.06 / 0.75 | -92.0% | 2.0 / 120.1 | -98.4% |
| `01-practice/07-two-fer.clj` | 0.45 / 0.78 | -42.9% | 0.45 / 1.26 | -64.7% | 5.0 / 469.6 | -98.9% |
| `02-concept/01-annalyns-infiltration.clj` | 1.58 / 1.25 | +26.8% | 1.58 / 1.72 | -7.6% | 1.9 / 595.4 | -99.7% |
