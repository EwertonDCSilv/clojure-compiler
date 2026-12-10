# Cracking: Native × Clojure/JVM

[Benchmark catalog](../../README.md) · [Suite guide](../README.md) ·
[CSV](extreme.csv) · [Measurement provenance](../../results/native-jvm-metadata.json)

Measured on **2026-12-10**, compiler
[`39c981e`](https://github.com/EwertonDCSilv/clojure-compiler/commit/39c981eb7ddc46ca75fd955009388e9873b50d39).
The official publication command was:

```bash
make pre-release-check
```

Ten complete rounds compare all 98 workloads: 60 belong to this suite.
The workflow validates case identity, scale 25, Clojure 1.12.5, statuses and
checksums across every round before publishing per-case medians. It regenerates
`docs/assets/benchmarks/data.js` and invokes `make benchmarks-charts` for all 18 SVGs.
Raw CSVs remain in `target/pre-release-check/20261210T181639Z/`; the provenance file records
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
- Wall time totals: Native **3.80 s**, JVM **22.67 s**.
- CPU totals: Native **3.74 s**, JVM **48.32 s**.
- Median per-case RSS: Native **1.9 MiB**, JVM **121.4 MiB**.
- Native uses less wall time in **60** cases, less CPU in
  **60**, and less RSS in **60**.
- Median ratios JVM/Native: wall **9.062×**,
  CPU **19.500×**, RSS **52.507×**.
- Compilation totals: Native **145740 ms**, JVM AOT
  **29078 ms**.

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
| `01-arrays-and-strings/01-vector-sum.clj` | 0.00 / 0.32 | -100.0% | 0.00 / 0.68 | -100.0% | 1.9 / 98.1 | -98.1% |
| `01-arrays-and-strings/02-reverse-vector.clj` | 0.01 / 0.34 | -97.1% | 0.01 / 0.75 | -98.7% | 5.7 / 116.5 | -95.1% |
| `01-arrays-and-strings/03-rotate-left.clj` | 0.01 / 0.34 | -97.0% | 0.01 / 0.79 | -98.7% | 5.8 / 122.0 | -95.3% |
| `01-arrays-and-strings/04-compact-adjacent.clj` | 0.02 / 0.34 | -94.1% | 0.02 / 0.73 | -97.3% | 5.8 / 115.2 | -95.0% |
| `01-arrays-and-strings/05-matrix-diagonals.clj` | 0.01 / 0.33 | -96.9% | 0.01 / 0.72 | -98.6% | 1.9 / 94.7 | -98.0% |
| `01-arrays-and-strings/06-rolling-hash.clj` | 0.00 / 0.33 | -100.0% | 0.00 / 0.71 | -100.0% | 1.9 / 116.3 | -98.3% |
| `02-linked-lists/01-remove-value.clj` | 0.02 / 0.35 | -94.4% | 0.02 / 0.79 | -97.5% | 4.9 / 115.8 | -95.8% |
| `02-linked-lists/02-kth-from-end.clj` | 0.01 / 0.33 | -97.0% | 0.01 / 0.70 | -98.6% | 1.9 / 94.5 | -98.0% |
| `02-linked-lists/03-stable-partition.clj` | 0.04 / 0.39 | -89.6% | 0.04 / 0.96 | -95.8% | 4.9 / 137.1 | -96.5% |
| `02-linked-lists/04-reversed-digits.clj` | 0.07 / 0.40 | -82.5% | 0.07 / 0.82 | -91.5% | 4.8 / 212.8 | -97.7% |
| `02-linked-lists/05-palindrome-list.clj` | 0.03 / 0.34 | -91.2% | 0.03 / 0.76 | -96.1% | 4.8 / 115.4 | -95.8% |
| `02-linked-lists/06-merge-sorted.clj` | 0.01 / 0.34 | -97.1% | 0.01 / 0.76 | -98.7% | 4.9 / 103.3 | -95.2% |
| `03-stacks-and-queues/01-stack-drain.clj` | 0.02 / 0.35 | -94.3% | 0.02 / 0.76 | -97.4% | 4.8 / 130.3 | -96.3% |
| `03-stacks-and-queues/02-min-stack.clj` | 0.05 / 0.33 | -84.8% | 0.05 / 0.73 | -93.2% | 5.8 / 113.9 | -94.9% |
| `03-stacks-and-queues/03-queue-two-stacks.clj` | 0.19 / 0.40 | -52.5% | 0.19 / 0.88 | -78.3% | 5.8 / 203.6 | -97.2% |
| `03-stacks-and-queues/04-balanced-tokens.clj` | 0.03 / 0.34 | -91.2% | 0.03 / 0.71 | -95.8% | 1.8 / 96.2 | -98.1% |
| `03-stacks-and-queues/05-monotonic-spans.clj` | 0.01 / 0.32 | -96.9% | 0.01 / 0.71 | -98.6% | 1.8 / 93.6 | -98.1% |
| `03-stacks-and-queues/06-round-robin.clj` | 0.19 / 0.49 | -61.2% | 0.19 / 1.02 | -81.5% | 4.8 / 323.7 | -98.5% |
| `04-trees-and-graphs/01-tree-height.clj` | 0.02 / 0.33 | -93.9% | 0.02 / 0.73 | -97.3% | 1.8 / 95.4 | -98.1% |
| `04-trees-and-graphs/02-bst-search.clj` | 0.02 / 0.33 | -93.9% | 0.02 / 0.71 | -97.2% | 1.8 / 94.6 | -98.1% |
| `04-trees-and-graphs/03-level-sums.clj` | 0.02 / 0.33 | -93.9% | 0.01 / 0.74 | -98.6% | 1.8 / 100.6 | -98.2% |
| `04-trees-and-graphs/04-balanced-tree.clj` | 0.02 / 0.35 | -94.3% | 0.02 / 0.79 | -97.5% | 1.8 / 99.3 | -98.2% |
| `04-trees-and-graphs/05-graph-reachability.clj` | 0.09 / 0.43 | -79.3% | 0.08 / 0.94 | -91.4% | 5.1 / 227.4 | -97.8% |
| `04-trees-and-graphs/06-connected-components.clj` | 0.09 / 0.42 | -78.8% | 0.09 / 0.92 | -90.2% | 5.9 / 211.3 | -97.2% |
| `05-bit-manipulation/01-popcount.clj` | 0.13 / 0.44 | -70.5% | 0.13 / 0.88 | -85.1% | 1.8 / 235.4 | -99.2% |
| `05-bit-manipulation/02-bit-parity.clj` | 0.30 / 0.64 | -53.1% | 0.30 / 1.08 | -72.4% | 1.8 / 362.9 | -99.5% |
| `05-bit-manipulation/03-hamming-distance.clj` | 0.11 / 0.43 | -74.4% | 0.11 / 0.82 | -86.7% | 1.8 / 232.0 | -99.2% |
| `05-bit-manipulation/04-reverse-low-bits.clj` | 0.05 / 0.35 | -85.7% | 0.05 / 0.74 | -93.3% | 1.9 / 115.0 | -98.4% |
| `05-bit-manipulation/05-power-of-two.clj` | 0.20 / 0.41 | -50.6% | 0.20 / 0.80 | -74.8% | 1.8 / 230.5 | -99.2% |
| `05-bit-manipulation/06-insert-bit-field.clj` | 0.02 / 0.34 | -94.1% | 0.02 / 0.78 | -97.4% | 1.8 / 121.6 | -98.5% |
| `06-math-and-logic/01-euclidean-gcd.clj` | 0.15 / 0.51 | -70.6% | 0.15 / 0.93 | -83.8% | 1.8 / 363.3 | -99.5% |
| `06-math-and-logic/02-least-common-multiple.clj` | 0.06 / 0.38 | -84.0% | 0.06 / 0.81 | -92.5% | 1.8 / 164.9 | -98.9% |
| `06-math-and-logic/03-prime-count.clj` | 0.04 / 0.34 | -88.2% | 0.04 / 0.73 | -94.6% | 1.9 / 113.2 | -98.4% |
| `06-math-and-logic/04-factorial-trailing-zeros.clj` | 0.04 / 0.39 | -89.7% | 0.04 / 0.78 | -94.8% | 1.8 / 230.9 | -99.2% |
| `06-math-and-logic/05-integer-square-root.clj` | 0.20 / 0.59 | -66.9% | 0.19 / 1.01 | -81.3% | 1.8 / 489.9 | -99.6% |
| `06-math-and-logic/06-modular-power.clj` | 0.11 / 0.48 | -77.1% | 0.11 / 0.93 | -88.1% | 1.9 / 363.5 | -99.5% |
| `07-object-oriented-design/01-point-record.clj` | 0.01 / 0.34 | -97.1% | 0.01 / 0.74 | -98.7% | 5.8 / 112.6 | -94.8% |
| `07-object-oriented-design/02-shape-protocol.clj` | 0.01 / 0.34 | -97.0% | 0.01 / 0.73 | -98.6% | 5.8 / 115.4 | -95.0% |
| `07-object-oriented-design/03-payroll-protocol.clj` | 0.01 / 0.33 | -97.0% | 0.01 / 0.72 | -98.6% | 1.8 / 105.9 | -98.3% |
| `07-object-oriented-design/04-card-records.clj` | 0.03 / 0.33 | -90.9% | 0.03 / 0.73 | -95.9% | 1.8 / 101.8 | -98.2% |
| `07-object-oriented-design/05-file-tree-protocol.clj` | 0.02 / 0.36 | -94.4% | 0.02 / 0.89 | -97.7% | 5.4 / 128.8 | -95.8% |
| `07-object-oriented-design/06-record-updates.clj` | 0.07 / 0.34 | -79.4% | 0.07 / 0.78 | -91.0% | 5.8 / 122.6 | -95.3% |
| `08-recursion-and-dp/01-fibonacci.clj` | 0.09 / 0.34 | -73.5% | 0.09 / 0.74 | -87.8% | 1.8 / 116.1 | -98.5% |
| `08-recursion-and-dp/02-staircase-ways.clj` | 0.02 / 0.33 | -93.9% | 0.02 / 0.69 | -97.1% | 1.8 / 97.6 | -98.1% |
| `08-recursion-and-dp/03-grid-paths.clj` | 0.08 / 0.40 | -80.0% | 0.07 / 0.83 | -91.6% | 5.7 / 233.9 | -97.6% |
| `08-recursion-and-dp/04-coin-change.clj` | 0.10 / 0.49 | -79.6% | 0.10 / 0.97 | -89.7% | 5.8 / 367.1 | -98.4% |
| `08-recursion-and-dp/05-longest-increasing-subsequence.clj` | 0.02 / 0.34 | -94.1% | 0.02 / 0.79 | -97.5% | 5.7 / 116.5 | -95.1% |
| `08-recursion-and-dp/06-subset-sum.clj` | 0.08 / 0.44 | -81.8% | 0.08 / 0.90 | -91.1% | 5.7 / 319.4 | -98.2% |
| `09-sorting-and-searching/01-binary-search.clj` | 0.10 / 0.38 | -73.3% | 0.10 / 0.77 | -86.9% | 1.8 / 127.6 | -98.6% |
| `09-sorting-and-searching/02-insertion-sort.clj` | 0.03 / 0.36 | -91.7% | 0.03 / 0.90 | -96.6% | 4.9 / 125.2 | -96.1% |
| `09-sorting-and-searching/03-bubble-sort-vector.clj` | 0.05 / 0.36 | -86.3% | 0.04 / 0.79 | -94.9% | 5.8 / 165.7 | -96.5% |
| `09-sorting-and-searching/04-merge-sorted-vectors.clj` | 0.03 / 0.35 | -91.4% | 0.03 / 0.83 | -96.4% | 5.8 / 123.9 | -95.3% |
| `09-sorting-and-searching/05-rotated-search.clj` | 0.09 / 0.36 | -75.0% | 0.09 / 0.75 | -88.0% | 1.9 / 115.4 | -98.4% |
| `09-sorting-and-searching/06-frequency-table.clj` | 0.06 / 0.36 | -83.6% | 0.06 / 0.82 | -92.7% | 5.8 / 121.2 | -95.2% |
| `10-moderate-problems/01-maximum-subarray.clj` | 0.02 / 0.32 | -93.8% | 0.02 / 0.70 | -97.1% | 1.8 / 95.2 | -98.1% |
| `10-moderate-problems/02-pair-sum-count.clj` | 0.07 / 0.34 | -80.9% | 0.06 / 0.75 | -92.0% | 1.8 / 101.1 | -98.2% |
| `10-moderate-problems/03-mastermind-score.clj` | 0.08 / 0.39 | -79.5% | 0.08 / 0.92 | -91.3% | 5.8 / 131.6 | -95.6% |
| `10-moderate-problems/04-peak-population.clj` | 0.20 / 0.36 | -44.4% | 0.20 / 0.80 | -74.8% | 5.7 / 114.1 | -95.0% |
| `10-moderate-problems/05-arithmetic-swap.clj` | 0.03 / 0.35 | -91.5% | 0.03 / 0.73 | -95.9% | 1.8 / 168.1 | -98.9% |
| `10-moderate-problems/06-board-lengths.clj` | 0.12 / 0.49 | -75.8% | 0.11 / 0.98 | -88.8% | 5.8 / 290.3 | -98.0% |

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
