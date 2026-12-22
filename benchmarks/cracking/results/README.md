# Cracking: Native × Clojure/JVM

[Benchmark catalog](../../README.md) · [Suite guide](../README.md) ·
[CSV](extreme.csv) · [Measurement provenance](../../results/native-jvm-metadata.json)

Measured on **2026-12-22**, compiler
[`1200b86`](https://github.com/EwertonDCSilv/clojure-compiler/commit/1200b86b7e3c14569e3ea643e7d3dfb492b4745b).
The official publication command was:

```bash
make pre-release-check
```

Ten complete rounds compare all 98 workloads: 60 belong to this suite.
The workflow validates case identity, scale 25, Clojure 1.12.5, statuses and
checksums across every round before publishing per-case medians. It regenerates
`docs/assets/benchmarks/data.js` and invokes `make benchmarks-charts` for all 18 SVGs.
Raw CSVs remain in `target/pre-release-check/20261222T013229Z/`; the provenance file records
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
- Wall time totals: Native **2.94 s**, JVM **22.39 s**.
- CPU totals: Native **2.88 s**, JVM **47.78 s**.
- Median per-case RSS: Native **1.9 MiB**, JVM **120.1 MiB**.
- Native uses less wall time in **60** cases, less CPU in
  **60**, and less RSS in **60**.
- Median ratios JVM/Native: wall **10.834×**,
  CPU **24.500×**, RSS **52.536×**.
- Compilation totals: Native **27021 ms**, JVM AOT
  **28843 ms**.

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
| `01-arrays-and-strings/01-vector-sum.clj` | 0.00 / 0.32 | -100.0% | 0.00 / 0.69 | -100.0% | 1.8 / 97.9 | -98.2% |
| `01-arrays-and-strings/02-reverse-vector.clj` | 0.01 / 0.32 | -96.9% | 0.01 / 0.71 | -98.6% | 4.7 / 111.8 | -95.8% |
| `01-arrays-and-strings/03-rotate-left.clj` | 0.01 / 0.34 | -97.1% | 0.01 / 0.79 | -98.7% | 4.7 / 119.8 | -96.1% |
| `01-arrays-and-strings/04-compact-adjacent.clj` | 0.02 / 0.34 | -94.0% | 0.02 / 0.73 | -97.3% | 4.7 / 121.0 | -96.1% |
| `01-arrays-and-strings/05-matrix-diagonals.clj` | 0.01 / 0.32 | -96.9% | 0.00 / 0.71 | -100.0% | 1.8 / 94.1 | -98.1% |
| `01-arrays-and-strings/06-rolling-hash.clj` | 0.00 / 0.32 | -100.0% | 0.00 / 0.71 | -100.0% | 1.8 / 115.9 | -98.4% |
| `02-linked-lists/01-remove-value.clj` | 0.02 / 0.34 | -94.0% | 0.02 / 0.74 | -97.3% | 4.8 / 115.8 | -95.8% |
| `02-linked-lists/02-kth-from-end.clj` | 0.01 / 0.32 | -96.9% | 0.01 / 0.71 | -98.6% | 1.8 / 94.8 | -98.1% |
| `02-linked-lists/03-stable-partition.clj` | 0.03 / 0.38 | -92.1% | 0.03 / 0.95 | -97.4% | 5.0 / 143.7 | -96.5% |
| `02-linked-lists/04-reversed-digits.clj` | 0.07 / 0.41 | -82.7% | 0.07 / 0.85 | -91.8% | 4.9 / 213.2 | -97.7% |
| `02-linked-lists/05-palindrome-list.clj` | 0.04 / 0.33 | -87.9% | 0.03 / 0.73 | -95.9% | 4.7 / 120.4 | -96.1% |
| `02-linked-lists/06-merge-sorted.clj` | 0.01 / 0.34 | -97.0% | 0.01 / 0.77 | -98.7% | 4.7 / 105.3 | -95.5% |
| `03-stacks-and-queues/01-stack-drain.clj` | 0.02 / 0.34 | -94.2% | 0.01 / 0.76 | -98.0% | 4.7 / 127.2 | -96.3% |
| `03-stacks-and-queues/02-min-stack.clj` | 0.02 / 0.33 | -93.9% | 0.02 / 0.75 | -97.3% | 4.8 / 114.6 | -95.8% |
| `03-stacks-and-queues/03-queue-two-stacks.clj` | 0.11 / 0.40 | -72.2% | 0.11 / 0.87 | -87.4% | 4.9 / 203.6 | -97.6% |
| `03-stacks-and-queues/04-balanced-tokens.clj` | 0.02 / 0.33 | -93.9% | 0.02 / 0.72 | -97.2% | 1.8 / 101.1 | -98.2% |
| `03-stacks-and-queues/05-monotonic-spans.clj` | 0.01 / 0.32 | -96.9% | 0.01 / 0.69 | -98.6% | 1.8 / 96.8 | -98.2% |
| `03-stacks-and-queues/06-round-robin.clj` | 0.14 / 0.49 | -70.4% | 0.14 / 1.03 | -86.4% | 4.8 / 321.9 | -98.5% |
| `04-trees-and-graphs/01-tree-height.clj` | 0.02 / 0.33 | -93.8% | 0.02 / 0.69 | -97.1% | 1.8 / 94.6 | -98.1% |
| `04-trees-and-graphs/02-bst-search.clj` | 0.01 / 0.32 | -96.9% | 0.01 / 0.73 | -98.6% | 1.9 / 102.0 | -98.2% |
| `04-trees-and-graphs/03-level-sums.clj` | 0.01 / 0.32 | -96.9% | 0.01 / 0.69 | -98.6% | 1.8 / 93.9 | -98.1% |
| `04-trees-and-graphs/04-balanced-tree.clj` | 0.02 / 0.33 | -93.9% | 0.02 / 0.76 | -97.4% | 1.8 / 97.6 | -98.2% |
| `04-trees-and-graphs/05-graph-reachability.clj` | 0.05 / 0.43 | -88.5% | 0.05 / 0.90 | -94.4% | 4.8 / 227.6 | -97.9% |
| `04-trees-and-graphs/06-connected-components.clj` | 0.06 / 0.42 | -85.7% | 0.06 / 0.92 | -93.5% | 4.9 / 216.1 | -97.8% |
| `05-bit-manipulation/01-popcount.clj` | 0.07 / 0.44 | -84.1% | 0.06 / 0.83 | -92.8% | 1.8 / 230.9 | -99.2% |
| `05-bit-manipulation/02-bit-parity.clj` | 0.15 / 0.62 | -76.0% | 0.15 / 1.05 | -85.7% | 1.8 / 363.1 | -99.5% |
| `05-bit-manipulation/03-hamming-distance.clj` | 0.06 / 0.43 | -86.0% | 0.06 / 0.85 | -92.9% | 1.7 / 236.8 | -99.3% |
| `05-bit-manipulation/04-reverse-low-bits.clj` | 0.03 / 0.35 | -91.4% | 0.03 / 0.76 | -96.0% | 1.8 / 119.7 | -98.5% |
| `05-bit-manipulation/05-power-of-two.clj` | 0.14 / 0.41 | -65.9% | 0.14 / 0.79 | -82.3% | 1.8 / 234.8 | -99.2% |
| `05-bit-manipulation/06-insert-bit-field.clj` | 0.02 / 0.34 | -94.0% | 0.02 / 0.76 | -97.4% | 1.8 / 122.3 | -98.5% |
| `06-math-and-logic/01-euclidean-gcd.clj` | 0.13 / 0.50 | -74.0% | 0.13 / 0.91 | -85.7% | 1.9 / 370.0 | -99.5% |
| `06-math-and-logic/02-least-common-multiple.clj` | 0.06 / 0.37 | -83.8% | 0.06 / 0.76 | -92.1% | 1.8 / 160.3 | -98.9% |
| `06-math-and-logic/03-prime-count.clj` | 0.03 / 0.33 | -90.9% | 0.03 / 0.73 | -95.9% | 1.8 / 113.5 | -98.4% |
| `06-math-and-logic/04-factorial-trailing-zeros.clj` | 0.04 / 0.40 | -89.9% | 0.04 / 0.80 | -95.0% | 1.9 / 236.2 | -99.2% |
| `06-math-and-logic/05-integer-square-root.clj` | 0.15 / 0.58 | -74.1% | 0.14 / 1.01 | -85.6% | 1.9 / 506.2 | -99.6% |
| `06-math-and-logic/06-modular-power.clj` | 0.09 / 0.47 | -80.9% | 0.09 / 0.89 | -89.8% | 1.8 / 364.2 | -99.5% |
| `07-object-oriented-design/01-point-record.clj` | 0.01 / 0.33 | -97.0% | 0.01 / 0.72 | -98.6% | 4.8 / 106.8 | -95.5% |
| `07-object-oriented-design/02-shape-protocol.clj` | 0.01 / 0.34 | -97.1% | 0.01 / 0.71 | -98.6% | 4.8 / 108.4 | -95.6% |
| `07-object-oriented-design/03-payroll-protocol.clj` | 0.01 / 0.34 | -97.0% | 0.01 / 0.74 | -98.7% | 1.8 / 109.8 | -98.4% |
| `07-object-oriented-design/04-card-records.clj` | 0.03 / 0.32 | -90.6% | 0.03 / 0.72 | -95.8% | 1.8 / 100.2 | -98.2% |
| `07-object-oriented-design/05-file-tree-protocol.clj` | 0.02 / 0.35 | -94.3% | 0.02 / 0.85 | -97.7% | 4.8 / 127.8 | -96.3% |
| `07-object-oriented-design/06-record-updates.clj` | 0.06 / 0.34 | -82.4% | 0.06 / 0.75 | -92.0% | 4.8 / 115.3 | -95.8% |
| `08-recursion-and-dp/01-fibonacci.clj` | 0.05 / 0.34 | -85.3% | 0.05 / 0.74 | -93.2% | 1.7 / 113.6 | -98.5% |
| `08-recursion-and-dp/02-staircase-ways.clj` | 0.02 / 0.32 | -93.8% | 0.02 / 0.70 | -97.2% | 1.9 / 97.2 | -98.0% |
| `08-recursion-and-dp/03-grid-paths.clj` | 0.07 / 0.39 | -82.1% | 0.07 / 0.81 | -91.4% | 4.7 / 233.4 | -98.0% |
| `08-recursion-and-dp/04-coin-change.clj` | 0.10 / 0.49 | -79.6% | 0.09 / 0.96 | -90.7% | 4.8 / 369.1 | -98.7% |
| `08-recursion-and-dp/05-longest-increasing-subsequence.clj` | 0.02 / 0.34 | -94.0% | 0.02 / 0.79 | -97.5% | 4.7 / 116.6 | -96.0% |
| `08-recursion-and-dp/06-subset-sum.clj` | 0.08 / 0.43 | -81.4% | 0.08 / 0.84 | -90.5% | 4.8 / 320.2 | -98.5% |
| `09-sorting-and-searching/01-binary-search.clj` | 0.08 / 0.37 | -78.4% | 0.08 / 0.75 | -89.3% | 1.9 / 126.6 | -98.5% |
| `09-sorting-and-searching/02-insertion-sort.clj` | 0.03 / 0.36 | -91.7% | 0.03 / 0.87 | -96.6% | 4.7 / 124.7 | -96.2% |
| `09-sorting-and-searching/03-bubble-sort-vector.clj` | 0.04 / 0.36 | -88.9% | 0.04 / 0.79 | -94.9% | 4.7 / 167.4 | -97.2% |
| `09-sorting-and-searching/04-merge-sorted-vectors.clj` | 0.03 / 0.35 | -91.4% | 0.03 / 0.81 | -96.3% | 4.9 / 120.6 | -96.0% |
| `09-sorting-and-searching/05-rotated-search.clj` | 0.07 / 0.36 | -80.6% | 0.07 / 0.74 | -90.6% | 1.9 / 115.8 | -98.3% |
| `09-sorting-and-searching/06-frequency-table.clj` | 0.04 / 0.36 | -88.9% | 0.04 / 0.82 | -95.2% | 4.8 / 118.4 | -96.0% |
| `10-moderate-problems/01-maximum-subarray.clj` | 0.02 / 0.32 | -93.8% | 0.02 / 0.69 | -97.1% | 1.8 / 93.3 | -98.0% |
| `10-moderate-problems/02-pair-sum-count.clj` | 0.05 / 0.34 | -85.3% | 0.05 / 0.73 | -93.2% | 1.8 / 95.9 | -98.2% |
| `10-moderate-problems/03-mastermind-score.clj` | 0.06 / 0.39 | -84.6% | 0.06 / 0.92 | -93.4% | 4.7 / 131.9 | -96.4% |
| `10-moderate-problems/04-peak-population.clj` | 0.20 / 0.36 | -44.4% | 0.20 / 0.79 | -74.5% | 4.7 / 115.0 | -95.9% |
| `10-moderate-problems/05-arithmetic-swap.clj` | 0.02 / 0.35 | -94.3% | 0.02 / 0.75 | -97.3% | 1.8 / 175.1 | -99.0% |
| `10-moderate-problems/06-board-lengths.clj` | 0.12 / 0.49 | -75.5% | 0.12 / 1.00 | -88.0% | 4.8 / 289.8 | -98.3% |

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
