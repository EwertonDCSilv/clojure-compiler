# Cracking: Native × Clojure/JVM

[Benchmark catalog](../../README.md) · [Suite guide](../README.md) ·
[CSV](extreme.csv) · [Measurement provenance](../../results/native-jvm-metadata.json)

Measured on **2026-12-30**, compiler
[`68ba56e`](https://github.com/EwertonDCSilv/clojure-compiler/commit/68ba56e6566937a3af68aa32eee8220288410f3e).
The official publication command was:

```bash
make pre-release-check
```

Ten complete rounds compare all 98 workloads: 60 belong to this suite.
The workflow validates case identity, scale 25, Clojure 1.12.5, statuses and
checksums across every round before publishing per-case medians. It regenerates
`docs/assets/benchmarks/data.js` and invokes `make benchmarks-charts` for all 18 SVGs.
Raw CSVs remain in the check's local work directory (not versioned); the provenance file records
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
- Wall time totals: Native **1.77 s**, JVM **22.39 s**.
- CPU totals: Native **1.72 s**, JVM **47.78 s**.
- Median per-case RSS: Native **2.0 MiB**, JVM **120.1 MiB**.
- Native uses less wall time in **60** cases, less CPU in
  **60**, and less RSS in **60**.
- Median ratios JVM/Native: wall **16.500×**,
  CPU **32.125×**, RSS **48.768×**.
- Compilation totals: Native **10048 ms**, JVM AOT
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
| `01-arrays-and-strings/01-vector-sum.clj` | 0.00 / 0.32 | -100.0% | 0.00 / 0.69 | -100.0% | 2.0 / 97.9 | -98.0% |
| `01-arrays-and-strings/02-reverse-vector.clj` | 0.00 / 0.32 | -100.0% | 0.00 / 0.71 | -100.0% | 5.0 / 111.8 | -95.6% |
| `01-arrays-and-strings/03-rotate-left.clj` | 0.01 / 0.34 | -97.1% | 0.00 / 0.79 | -100.0% | 5.0 / 119.8 | -95.9% |
| `01-arrays-and-strings/04-compact-adjacent.clj` | 0.01 / 0.34 | -97.0% | 0.01 / 0.73 | -98.6% | 4.9 / 121.0 | -95.9% |
| `01-arrays-and-strings/05-matrix-diagonals.clj` | 0.00 / 0.32 | -100.0% | 0.00 / 0.71 | -100.0% | 2.0 / 94.1 | -97.9% |
| `01-arrays-and-strings/06-rolling-hash.clj` | 0.00 / 0.32 | -100.0% | 0.00 / 0.71 | -100.0% | 2.0 / 115.9 | -98.3% |
| `02-linked-lists/01-remove-value.clj` | 0.01 / 0.34 | -97.0% | 0.01 / 0.74 | -98.7% | 5.1 / 115.8 | -95.6% |
| `02-linked-lists/02-kth-from-end.clj` | 0.01 / 0.32 | -96.9% | 0.01 / 0.71 | -99.3% | 1.9 / 94.8 | -98.0% |
| `02-linked-lists/03-stable-partition.clj` | 0.02 / 0.38 | -94.7% | 0.02 / 0.95 | -97.9% | 5.1 / 143.7 | -96.5% |
| `02-linked-lists/04-reversed-digits.clj` | 0.04 / 0.41 | -90.1% | 0.04 / 0.85 | -95.9% | 5.0 / 213.2 | -97.6% |
| `02-linked-lists/05-palindrome-list.clj` | 0.02 / 0.33 | -93.9% | 0.02 / 0.73 | -97.3% | 5.0 / 120.4 | -95.8% |
| `02-linked-lists/06-merge-sorted.clj` | 0.01 / 0.34 | -97.0% | 0.00 / 0.77 | -100.0% | 4.9 / 105.3 | -95.3% |
| `03-stacks-and-queues/01-stack-drain.clj` | 0.01 / 0.34 | -97.1% | 0.01 / 0.76 | -98.7% | 5.0 / 127.2 | -96.1% |
| `03-stacks-and-queues/02-min-stack.clj` | 0.01 / 0.33 | -97.0% | 0.01 / 0.75 | -98.7% | 5.0 / 114.6 | -95.7% |
| `03-stacks-and-queues/03-queue-two-stacks.clj` | 0.06 / 0.40 | -84.8% | 0.06 / 0.87 | -93.1% | 5.0 / 203.6 | -97.5% |
| `03-stacks-and-queues/04-balanced-tokens.clj` | 0.01 / 0.33 | -97.0% | 0.01 / 0.72 | -98.6% | 1.9 / 101.1 | -98.1% |
| `03-stacks-and-queues/05-monotonic-spans.clj` | 0.00 / 0.32 | -100.0% | 0.00 / 0.69 | -100.0% | 2.0 / 96.8 | -97.9% |
| `03-stacks-and-queues/06-round-robin.clj` | 0.12 / 0.49 | -75.5% | 0.12 / 1.03 | -88.3% | 5.0 / 321.9 | -98.5% |
| `04-trees-and-graphs/01-tree-height.clj` | 0.01 / 0.33 | -96.9% | 0.01 / 0.69 | -98.6% | 1.9 / 94.6 | -97.9% |
| `04-trees-and-graphs/02-bst-search.clj` | 0.01 / 0.32 | -96.9% | 0.01 / 0.73 | -98.6% | 2.0 / 102.0 | -98.1% |
| `04-trees-and-graphs/03-level-sums.clj` | 0.01 / 0.32 | -96.9% | 0.01 / 0.69 | -98.6% | 2.0 / 93.9 | -97.9% |
| `04-trees-and-graphs/04-balanced-tree.clj` | 0.01 / 0.33 | -97.0% | 0.01 / 0.76 | -98.7% | 2.0 / 97.6 | -98.0% |
| `04-trees-and-graphs/05-graph-reachability.clj` | 0.05 / 0.43 | -88.5% | 0.05 / 0.90 | -94.4% | 5.1 / 227.6 | -97.7% |
| `04-trees-and-graphs/06-connected-components.clj` | 0.06 / 0.42 | -86.9% | 0.05 / 0.92 | -94.6% | 5.0 / 216.1 | -97.7% |
| `05-bit-manipulation/01-popcount.clj` | 0.05 / 0.44 | -88.6% | 0.05 / 0.83 | -94.0% | 2.0 / 230.9 | -99.1% |
| `05-bit-manipulation/02-bit-parity.clj` | 0.10 / 0.62 | -84.0% | 0.10 / 1.05 | -90.5% | 2.0 / 363.1 | -99.5% |
| `05-bit-manipulation/03-hamming-distance.clj` | 0.05 / 0.43 | -88.4% | 0.05 / 0.85 | -94.1% | 1.9 / 236.8 | -99.2% |
| `05-bit-manipulation/04-reverse-low-bits.clj` | 0.02 / 0.35 | -94.3% | 0.02 / 0.76 | -97.4% | 2.1 / 119.7 | -98.3% |
| `05-bit-manipulation/05-power-of-two.clj` | 0.03 / 0.41 | -92.7% | 0.03 / 0.79 | -96.2% | 1.9 / 234.8 | -99.2% |
| `05-bit-manipulation/06-insert-bit-field.clj` | 0.01 / 0.34 | -97.0% | 0.01 / 0.76 | -98.7% | 1.9 / 122.3 | -98.4% |
| `06-math-and-logic/01-euclidean-gcd.clj` | 0.11 / 0.50 | -78.0% | 0.11 / 0.91 | -87.9% | 2.0 / 370.0 | -99.5% |
| `06-math-and-logic/02-least-common-multiple.clj` | 0.04 / 0.37 | -89.2% | 0.04 / 0.76 | -94.7% | 1.9 / 160.3 | -98.8% |
| `06-math-and-logic/03-prime-count.clj` | 0.02 / 0.33 | -93.9% | 0.02 / 0.73 | -97.3% | 2.0 / 113.5 | -98.3% |
| `06-math-and-logic/04-factorial-trailing-zeros.clj` | 0.02 / 0.40 | -94.9% | 0.02 / 0.80 | -97.5% | 2.0 / 236.2 | -99.2% |
| `06-math-and-logic/05-integer-square-root.clj` | 0.07 / 0.58 | -87.9% | 0.07 / 1.01 | -93.1% | 2.0 / 506.2 | -99.6% |
| `06-math-and-logic/06-modular-power.clj` | 0.04 / 0.47 | -91.5% | 0.04 / 0.89 | -95.5% | 1.9 / 364.2 | -99.5% |
| `07-object-oriented-design/01-point-record.clj` | 0.00 / 0.33 | -100.0% | 0.00 / 0.72 | -100.0% | 5.0 / 106.8 | -95.4% |
| `07-object-oriented-design/02-shape-protocol.clj` | 0.01 / 0.34 | -97.1% | 0.01 / 0.71 | -98.6% | 5.0 / 108.4 | -95.4% |
| `07-object-oriented-design/03-payroll-protocol.clj` | 0.01 / 0.34 | -97.0% | 0.01 / 0.74 | -98.7% | 2.0 / 109.8 | -98.2% |
| `07-object-oriented-design/04-card-records.clj` | 0.01 / 0.32 | -96.9% | 0.01 / 0.72 | -98.6% | 2.0 / 100.2 | -98.0% |
| `07-object-oriented-design/05-file-tree-protocol.clj` | 0.01 / 0.35 | -97.1% | 0.01 / 0.85 | -98.8% | 5.0 / 127.8 | -96.1% |
| `07-object-oriented-design/06-record-updates.clj` | 0.04 / 0.34 | -88.2% | 0.04 / 0.75 | -94.7% | 5.1 / 115.3 | -95.6% |
| `08-recursion-and-dp/01-fibonacci.clj` | 0.03 / 0.34 | -91.2% | 0.03 / 0.74 | -95.9% | 2.0 / 113.6 | -98.3% |
| `08-recursion-and-dp/02-staircase-ways.clj` | 0.01 / 0.32 | -96.9% | 0.01 / 0.70 | -98.6% | 2.0 / 97.2 | -98.0% |
| `08-recursion-and-dp/03-grid-paths.clj` | 0.04 / 0.39 | -89.7% | 0.04 / 0.81 | -95.1% | 4.9 / 233.4 | -97.9% |
| `08-recursion-and-dp/04-coin-change.clj` | 0.05 / 0.49 | -89.8% | 0.05 / 0.96 | -94.8% | 5.0 / 369.1 | -98.7% |
| `08-recursion-and-dp/05-longest-increasing-subsequence.clj` | 0.01 / 0.34 | -97.0% | 0.01 / 0.79 | -98.7% | 5.0 / 116.6 | -95.7% |
| `08-recursion-and-dp/06-subset-sum.clj` | 0.04 / 0.43 | -90.7% | 0.04 / 0.84 | -95.2% | 5.0 / 320.2 | -98.4% |
| `09-sorting-and-searching/01-binary-search.clj` | 0.05 / 0.37 | -86.5% | 0.05 / 0.75 | -93.3% | 2.0 / 126.6 | -98.5% |
| `09-sorting-and-searching/02-insertion-sort.clj` | 0.01 / 0.36 | -97.2% | 0.01 / 0.87 | -98.9% | 5.0 / 124.7 | -96.0% |
| `09-sorting-and-searching/03-bubble-sort-vector.clj` | 0.03 / 0.36 | -91.7% | 0.03 / 0.79 | -96.2% | 5.0 / 167.4 | -97.0% |
| `09-sorting-and-searching/04-merge-sorted-vectors.clj` | 0.02 / 0.35 | -94.3% | 0.01 / 0.81 | -98.8% | 4.9 / 120.6 | -95.9% |
| `09-sorting-and-searching/05-rotated-search.clj` | 0.05 / 0.36 | -86.1% | 0.05 / 0.74 | -93.3% | 1.9 / 115.8 | -98.3% |
| `09-sorting-and-searching/06-frequency-table.clj` | 0.03 / 0.36 | -91.7% | 0.03 / 0.82 | -96.4% | 5.0 / 118.4 | -95.8% |
| `10-moderate-problems/01-maximum-subarray.clj` | 0.01 / 0.32 | -96.9% | 0.01 / 0.69 | -98.5% | 2.0 / 93.3 | -97.9% |
| `10-moderate-problems/02-pair-sum-count.clj` | 0.04 / 0.34 | -89.7% | 0.03 / 0.73 | -95.9% | 2.0 / 95.9 | -98.0% |
| `10-moderate-problems/03-mastermind-score.clj` | 0.04 / 0.39 | -89.7% | 0.04 / 0.92 | -95.6% | 4.9 / 131.9 | -96.3% |
| `10-moderate-problems/04-peak-population.clj` | 0.10 / 0.36 | -72.2% | 0.10 / 0.79 | -87.3% | 4.9 / 115.0 | -95.7% |
| `10-moderate-problems/05-arithmetic-swap.clj` | 0.01 / 0.35 | -97.1% | 0.01 / 0.75 | -98.7% | 1.9 / 175.1 | -98.9% |
| `10-moderate-problems/06-board-lengths.clj` | 0.08 / 0.49 | -83.7% | 0.08 / 1.00 | -92.0% | 4.9 / 289.8 | -98.3% |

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
