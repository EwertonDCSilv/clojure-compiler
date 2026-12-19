# Cracking: Native × Clojure/JVM

[Benchmark catalog](../../README.md) · [Suite guide](../README.md) ·
[CSV](extreme.csv) · [Measurement provenance](../../results/native-jvm-metadata.json)

Measured on **2026-12-18**, compiler
[`83651dc`](https://github.com/EwertonDCSilv/clojure-compiler/commit/83651dc50e16c06f2c26e177d4433c5a2778644e).
The official publication command was:

```bash
make pre-release-check
```

Ten complete rounds compare all 98 workloads: 60 belong to this suite.
The workflow validates case identity, scale 25, Clojure 1.12.5, statuses and
checksums across every round before publishing per-case medians. It regenerates
`docs/assets/benchmarks/data.js` and invokes `make benchmarks-charts` for all 18 SVGs.
Raw CSVs remain in `target/pre-release-check/20261218T150721Z/`; the provenance file records
all 30 raw CSV hashes, source inputs and the verified release-compiler hash.

The earlier [native-only Cormen A/B](../../cormen/results/issue-196/README.md) remains
a separate experiment; its unpromoted optimization result is not replaced here.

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

- **60/60** workloads: OK, matching Native/JVM checksums in all ten rounds.
- Wall time totals: Native **2.95 s**, JVM **22.09 s**.
- CPU totals: Native **2.90 s**, JVM **47.38 s**.
- Median per-case RSS: Native **2.2 MiB**, JVM **120.9 MiB**.
- Native uses less wall time in **60** cases, less CPU in
  **60**, and less RSS in **60**.
- Median ratios JVM/Native: wall **10.834×**,
  CPU **24.084×**, RSS **45.794×**.
- Compilation totals: Native **27370 ms**, JVM AOT
  **28042 ms**.

Totals above sum the per-case median values. They are not a median of whole-round
sums, and must not be substituted for the ratios from the paired native A/B gate.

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
| `01-arrays-and-strings/01-vector-sum.clj` | 0.00 / 0.32 | -100.0% | 0.00 / 0.70 | -100.0% | 2.1 / 101.7 | -97.9% |
| `01-arrays-and-strings/02-reverse-vector.clj` | 0.01 / 0.32 | -96.9% | 0.01 / 0.71 | -98.6% | 5.2 / 115.5 | -95.5% |
| `01-arrays-and-strings/03-rotate-left.clj` | 0.01 / 0.33 | -97.0% | 0.01 / 0.79 | -98.7% | 5.2 / 116.3 | -95.6% |
| `01-arrays-and-strings/04-compact-adjacent.clj` | 0.02 / 0.33 | -93.9% | 0.02 / 0.70 | -97.2% | 5.1 / 117.5 | -95.6% |
| `01-arrays-and-strings/05-matrix-diagonals.clj` | 0.01 / 0.32 | -96.9% | 0.01 / 0.69 | -98.6% | 2.1 / 94.5 | -97.7% |
| `01-arrays-and-strings/06-rolling-hash.clj` | 0.00 / 0.32 | -100.0% | 0.00 / 0.71 | -100.0% | 2.1 / 120.4 | -98.2% |
| `02-linked-lists/01-remove-value.clj` | 0.02 / 0.33 | -93.9% | 0.02 / 0.76 | -97.4% | 5.2 / 121.5 | -95.7% |
| `02-linked-lists/02-kth-from-end.clj` | 0.01 / 0.32 | -96.9% | 0.01 / 0.70 | -98.6% | 2.1 / 97.0 | -97.8% |
| `02-linked-lists/03-stable-partition.clj` | 0.03 / 0.38 | -92.1% | 0.03 / 0.95 | -96.9% | 5.2 / 149.7 | -96.5% |
| `02-linked-lists/04-reversed-digits.clj` | 0.07 / 0.39 | -82.1% | 0.07 / 0.81 | -91.4% | 5.1 / 212.0 | -97.6% |
| `02-linked-lists/05-palindrome-list.clj` | 0.04 / 0.33 | -87.9% | 0.03 / 0.72 | -95.9% | 5.1 / 114.6 | -95.5% |
| `02-linked-lists/06-merge-sorted.clj` | 0.01 / 0.33 | -97.0% | 0.01 / 0.76 | -98.7% | 5.2 / 104.8 | -95.1% |
| `03-stacks-and-queues/01-stack-drain.clj` | 0.02 / 0.34 | -94.0% | 0.01 / 0.74 | -98.6% | 5.2 / 132.7 | -96.1% |
| `03-stacks-and-queues/02-min-stack.clj` | 0.03 / 0.33 | -90.9% | 0.03 / 0.74 | -95.9% | 5.2 / 116.4 | -95.6% |
| `03-stacks-and-queues/03-queue-two-stacks.clj` | 0.12 / 0.39 | -69.2% | 0.12 / 0.84 | -85.8% | 5.2 / 201.5 | -97.4% |
| `03-stacks-and-queues/04-balanced-tokens.clj` | 0.02 / 0.33 | -93.8% | 0.02 / 0.72 | -97.2% | 2.2 / 99.8 | -97.8% |
| `03-stacks-and-queues/05-monotonic-spans.clj` | 0.01 / 0.31 | -96.8% | 0.01 / 0.69 | -98.6% | 2.2 / 95.4 | -97.7% |
| `03-stacks-and-queues/06-round-robin.clj` | 0.14 / 0.49 | -71.4% | 0.14 / 1.02 | -86.3% | 5.1 / 321.9 | -98.4% |
| `04-trees-and-graphs/01-tree-height.clj` | 0.02 / 0.32 | -93.8% | 0.02 / 0.72 | -97.2% | 2.2 / 101.5 | -97.9% |
| `04-trees-and-graphs/02-bst-search.clj` | 0.01 / 0.33 | -96.9% | 0.01 / 0.72 | -98.6% | 2.1 / 98.8 | -97.8% |
| `04-trees-and-graphs/03-level-sums.clj` | 0.01 / 0.32 | -96.8% | 0.01 / 0.71 | -98.6% | 2.1 / 99.8 | -97.9% |
| `04-trees-and-graphs/04-balanced-tree.clj` | 0.02 / 0.33 | -93.8% | 0.02 / 0.71 | -97.2% | 2.2 / 96.6 | -97.8% |
| `04-trees-and-graphs/05-graph-reachability.clj` | 0.05 / 0.43 | -88.4% | 0.04 / 0.91 | -95.6% | 5.2 / 233.8 | -97.8% |
| `04-trees-and-graphs/06-connected-components.clj` | 0.06 / 0.41 | -85.5% | 0.06 / 0.89 | -93.3% | 5.2 / 211.5 | -97.6% |
| `05-bit-manipulation/01-popcount.clj` | 0.07 / 0.43 | -83.9% | 0.07 / 0.84 | -91.7% | 2.2 / 237.4 | -99.1% |
| `05-bit-manipulation/02-bit-parity.clj` | 0.15 / 0.61 | -75.4% | 0.15 / 1.04 | -85.6% | 2.2 / 368.2 | -99.4% |
| `05-bit-manipulation/03-hamming-distance.clj` | 0.06 / 0.42 | -85.9% | 0.06 / 0.81 | -92.6% | 2.2 / 233.4 | -99.1% |
| `05-bit-manipulation/04-reverse-low-bits.clj` | 0.03 / 0.34 | -91.2% | 0.03 / 0.76 | -96.0% | 2.2 / 119.0 | -98.2% |
| `05-bit-manipulation/05-power-of-two.clj` | 0.14 / 0.39 | -64.1% | 0.14 / 0.78 | -82.1% | 2.2 / 233.5 | -99.1% |
| `05-bit-manipulation/06-insert-bit-field.clj` | 0.02 / 0.33 | -93.9% | 0.02 / 0.72 | -97.2% | 2.2 / 115.7 | -98.1% |
| `06-math-and-logic/01-euclidean-gcd.clj` | 0.13 / 0.49 | -73.7% | 0.13 / 0.91 | -85.7% | 2.2 / 369.7 | -99.4% |
| `06-math-and-logic/02-least-common-multiple.clj` | 0.06 / 0.36 | -83.3% | 0.06 / 0.78 | -92.3% | 2.2 / 167.6 | -98.7% |
| `06-math-and-logic/03-prime-count.clj` | 0.03 / 0.33 | -90.9% | 0.03 / 0.72 | -95.8% | 2.2 / 114.2 | -98.1% |
| `06-math-and-logic/04-factorial-trailing-zeros.clj` | 0.04 / 0.39 | -89.7% | 0.04 / 0.79 | -94.9% | 2.2 / 234.8 | -99.1% |
| `06-math-and-logic/05-integer-square-root.clj` | 0.15 / 0.59 | -74.6% | 0.15 / 1.01 | -85.1% | 2.1 / 498.1 | -99.6% |
| `06-math-and-logic/06-modular-power.clj` | 0.09 / 0.47 | -81.1% | 0.09 / 0.92 | -90.2% | 2.2 / 370.1 | -99.4% |
| `07-object-oriented-design/01-point-record.clj` | 0.01 / 0.32 | -96.9% | 0.01 / 0.73 | -98.6% | 5.2 / 110.2 | -95.3% |
| `07-object-oriented-design/02-shape-protocol.clj` | 0.01 / 0.33 | -96.9% | 0.01 / 0.70 | -98.6% | 5.1 / 107.8 | -95.2% |
| `07-object-oriented-design/03-payroll-protocol.clj` | 0.01 / 0.32 | -96.9% | 0.01 / 0.72 | -98.6% | 2.2 / 108.1 | -98.0% |
| `07-object-oriented-design/04-card-records.clj` | 0.03 / 0.32 | -90.6% | 0.03 / 0.72 | -95.8% | 2.2 / 107.1 | -98.0% |
| `07-object-oriented-design/05-file-tree-protocol.clj` | 0.02 / 0.35 | -94.3% | 0.02 / 0.84 | -97.6% | 5.1 / 128.4 | -96.0% |
| `07-object-oriented-design/06-record-updates.clj` | 0.06 / 0.33 | -81.8% | 0.06 / 0.75 | -92.0% | 5.1 / 120.2 | -95.7% |
| `08-recursion-and-dp/01-fibonacci.clj` | 0.05 / 0.34 | -85.1% | 0.05 / 0.73 | -93.2% | 2.2 / 118.7 | -98.2% |
| `08-recursion-and-dp/02-staircase-ways.clj` | 0.02 / 0.32 | -93.8% | 0.02 / 0.69 | -97.1% | 2.2 / 98.4 | -97.8% |
| `08-recursion-and-dp/03-grid-paths.clj` | 0.07 / 0.39 | -82.1% | 0.07 / 0.81 | -91.3% | 5.2 / 238.5 | -97.8% |
| `08-recursion-and-dp/04-coin-change.clj` | 0.09 / 0.49 | -81.6% | 0.09 / 0.96 | -90.6% | 5.2 / 369.4 | -98.6% |
| `08-recursion-and-dp/05-longest-increasing-subsequence.clj` | 0.02 / 0.33 | -93.9% | 0.02 / 0.80 | -97.5% | 5.1 / 118.9 | -95.7% |
| `08-recursion-and-dp/06-subset-sum.clj` | 0.07 / 0.44 | -83.0% | 0.07 / 0.88 | -92.0% | 5.2 / 323.0 | -98.4% |
| `09-sorting-and-searching/01-binary-search.clj` | 0.08 / 0.35 | -77.5% | 0.08 / 0.74 | -89.2% | 2.1 / 126.8 | -98.3% |
| `09-sorting-and-searching/02-insertion-sort.clj` | 0.03 / 0.35 | -91.5% | 0.03 / 0.87 | -96.6% | 5.2 / 124.6 | -95.8% |
| `09-sorting-and-searching/03-bubble-sort-vector.clj` | 0.04 / 0.35 | -88.6% | 0.04 / 0.75 | -94.7% | 5.1 / 160.4 | -96.8% |
| `09-sorting-and-searching/04-merge-sorted-vectors.clj` | 0.03 / 0.35 | -91.4% | 0.03 / 0.83 | -96.4% | 5.2 / 124.7 | -95.9% |
| `09-sorting-and-searching/05-rotated-search.clj` | 0.07 / 0.35 | -78.6% | 0.07 / 0.74 | -90.6% | 2.2 / 121.4 | -98.2% |
| `09-sorting-and-searching/06-frequency-table.clj` | 0.04 / 0.36 | -88.9% | 0.04 / 0.81 | -95.1% | 5.1 / 122.6 | -95.8% |
| `10-moderate-problems/01-maximum-subarray.clj` | 0.02 / 0.32 | -93.7% | 0.02 / 0.69 | -97.1% | 2.1 / 93.3 | -97.7% |
| `10-moderate-problems/02-pair-sum-count.clj` | 0.05 / 0.33 | -84.8% | 0.05 / 0.72 | -93.1% | 2.1 / 99.7 | -97.9% |
| `10-moderate-problems/03-mastermind-score.clj` | 0.06 / 0.38 | -84.2% | 0.06 / 0.90 | -93.3% | 5.1 / 132.4 | -96.2% |
| `10-moderate-problems/04-peak-population.clj` | 0.20 / 0.34 | -42.0% | 0.20 / 0.77 | -73.9% | 5.1 / 116.8 | -95.6% |
| `10-moderate-problems/05-arithmetic-swap.clj` | 0.03 / 0.35 | -91.4% | 0.02 / 0.73 | -97.3% | 2.2 / 175.6 | -98.8% |
| `10-moderate-problems/06-board-lengths.clj` | 0.12 / 0.48 | -75.0% | 0.12 / 0.99 | -87.9% | 5.1 / 285.3 | -98.2% |

## Historical experiments

These separately dated experiments retain their original measurements and inputs.
They were not rerun by this Native/JVM publication.

### Validação do fast path de multiplicação

Comparação do baseline `18f58cc` com o commit candidato
`ADR-0006: fast path de fixnum para *`, ambos construídos em release e executados com
`--scale 25 --opt-level none`:

- [`mul-fastpath-before.csv`](mul-fastpath-before.csv)
- [`mul-fastpath-after.csv`](mul-fastpath-after.csv)

| Métrica | Antes | Depois | Variação |
| --- | ---: | ---: | ---: |
| Tempo de parede acumulado | 22,57 s | 22,50 s | -0,31% |
| Tempo de CPU acumulado | 22,37 s | 22,22 s | -0,67% |
| Compilação acumulada | 5.216 ms | 5.215 ms | -0,02% |

O resultado global ficou essencialmente estável: 18 casos melhoraram, 17 pioraram e 25
empataram na resolução de 0,01 s do runner. Nos 27 arquivos que contêm multiplicação
direta, o tempo acumulado caiu de 7,53 s para 7,29 s (-3,19%). Os ganhos mais claros
foram `least-common-multiple` (0,34 → 0,29 s), `factorial-trailing-zeros`
(0,23 → 0,20 s) e `modular-power` (0,59 → 0,53 s).
