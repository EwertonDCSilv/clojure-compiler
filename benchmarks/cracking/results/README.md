# Cracking: Native × Clojure/JVM

[Benchmark catalog](../../README.md) · [Suite guide](../README.md) ·
[CSV](extreme.csv) · [Measurement provenance](../../results/native-jvm-metadata.json)

Measured on **2026-12-11**, compiler
[`74b43d6`](https://github.com/EwertonDCSilv/clojure-compiler/commit/74b43d656b525b93b469ccb4da711357da7d4774).
The official publication command was:

```bash
make pre-release-check
```

Ten complete rounds compare all 98 workloads: 60 belong to this suite.
The workflow validates case identity, scale 25, Clojure 1.12.5, statuses and
checksums across every round before publishing per-case medians. It regenerates
`docs/assets/benchmarks/data.js` and invokes `make benchmarks-charts` for all 18 SVGs.
Raw CSVs remain in `target/pre-release-check/20261211T201033Z/`; the provenance file records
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
- Wall time totals: Native **3.30 s**, JVM **22.39 s**.
- CPU totals: Native **3.22 s**, JVM **47.79 s**.
- Median per-case RSS: Native **1.9 MiB**, JVM **120.1 MiB**.
- Native uses less wall time in **60** cases, less CPU in
  **60**, and less RSS in **60**.
- Median ratios JVM/Native: wall **10.271×**,
  CPU **22.000×**, RSS **52.517×**.
- Compilation totals: Native **157354 ms**, JVM AOT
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
| `01-arrays-and-strings/01-vector-sum.clj` | 0.00 / 0.32 | -100.0% | 0.00 / 0.69 | -100.0% | 1.8 / 97.9 | -98.1% |
| `01-arrays-and-strings/02-reverse-vector.clj` | 0.01 / 0.32 | -96.9% | 0.01 / 0.71 | -98.6% | 5.7 / 111.8 | -94.9% |
| `01-arrays-and-strings/03-rotate-left.clj` | 0.01 / 0.34 | -97.1% | 0.01 / 0.79 | -98.7% | 5.7 / 119.8 | -95.3% |
| `01-arrays-and-strings/04-compact-adjacent.clj` | 0.02 / 0.34 | -94.0% | 0.02 / 0.73 | -97.3% | 5.9 / 121.0 | -95.1% |
| `01-arrays-and-strings/05-matrix-diagonals.clj` | 0.01 / 0.32 | -96.9% | 0.00 / 0.71 | -100.0% | 1.8 / 94.1 | -98.1% |
| `01-arrays-and-strings/06-rolling-hash.clj` | 0.00 / 0.32 | -100.0% | 0.00 / 0.71 | -100.0% | 1.9 / 115.9 | -98.3% |
| `02-linked-lists/01-remove-value.clj` | 0.02 / 0.34 | -94.0% | 0.02 / 0.74 | -97.3% | 4.8 / 115.8 | -95.8% |
| `02-linked-lists/02-kth-from-end.clj` | 0.01 / 0.32 | -96.9% | 0.01 / 0.71 | -98.6% | 1.8 / 94.8 | -98.1% |
| `02-linked-lists/03-stable-partition.clj` | 0.04 / 0.38 | -89.5% | 0.04 / 0.95 | -96.3% | 4.8 / 143.7 | -96.6% |
| `02-linked-lists/04-reversed-digits.clj` | 0.07 / 0.41 | -82.7% | 0.07 / 0.85 | -91.8% | 4.8 / 213.2 | -97.7% |
| `02-linked-lists/05-palindrome-list.clj` | 0.03 / 0.33 | -90.9% | 0.03 / 0.73 | -95.9% | 4.9 / 120.4 | -95.9% |
| `02-linked-lists/06-merge-sorted.clj` | 0.01 / 0.34 | -97.0% | 0.01 / 0.77 | -98.7% | 4.8 / 105.3 | -95.4% |
| `03-stacks-and-queues/01-stack-drain.clj` | 0.02 / 0.34 | -94.2% | 0.01 / 0.76 | -98.7% | 4.9 / 127.2 | -96.1% |
| `03-stacks-and-queues/02-min-stack.clj` | 0.03 / 0.33 | -90.9% | 0.03 / 0.75 | -96.0% | 5.8 / 114.6 | -94.9% |
| `03-stacks-and-queues/03-queue-two-stacks.clj` | 0.12 / 0.40 | -69.6% | 0.12 / 0.87 | -86.8% | 5.8 / 203.6 | -97.2% |
| `03-stacks-and-queues/04-balanced-tokens.clj` | 0.02 / 0.33 | -93.9% | 0.02 / 0.72 | -97.2% | 1.8 / 101.1 | -98.3% |
| `03-stacks-and-queues/05-monotonic-spans.clj` | 0.01 / 0.32 | -96.9% | 0.01 / 0.69 | -98.6% | 1.8 / 96.8 | -98.1% |
| `03-stacks-and-queues/06-round-robin.clj` | 0.19 / 0.49 | -61.2% | 0.19 / 1.03 | -81.6% | 4.8 / 321.9 | -98.5% |
| `04-trees-and-graphs/01-tree-height.clj` | 0.02 / 0.33 | -93.8% | 0.02 / 0.69 | -97.1% | 1.9 / 94.6 | -98.0% |
| `04-trees-and-graphs/02-bst-search.clj` | 0.02 / 0.32 | -93.8% | 0.01 / 0.73 | -97.9% | 1.7 / 102.0 | -98.3% |
| `04-trees-and-graphs/03-level-sums.clj` | 0.02 / 0.32 | -93.8% | 0.01 / 0.69 | -97.8% | 1.8 / 93.9 | -98.1% |
| `04-trees-and-graphs/04-balanced-tree.clj` | 0.02 / 0.33 | -93.9% | 0.02 / 0.76 | -97.4% | 1.8 / 97.6 | -98.2% |
| `04-trees-and-graphs/05-graph-reachability.clj` | 0.09 / 0.43 | -79.3% | 0.09 / 0.90 | -90.0% | 5.0 / 227.6 | -97.8% |
| `04-trees-and-graphs/06-connected-components.clj` | 0.10 / 0.42 | -76.2% | 0.10 / 0.92 | -89.1% | 5.9 / 216.1 | -97.3% |
| `05-bit-manipulation/01-popcount.clj` | 0.10 / 0.44 | -78.4% | 0.09 / 0.83 | -89.2% | 1.8 / 230.9 | -99.2% |
| `05-bit-manipulation/02-bit-parity.clj` | 0.22 / 0.62 | -64.8% | 0.22 / 1.05 | -79.0% | 1.7 / 363.1 | -99.5% |
| `05-bit-manipulation/03-hamming-distance.clj` | 0.08 / 0.43 | -81.4% | 0.08 / 0.85 | -90.6% | 1.8 / 236.8 | -99.2% |
| `05-bit-manipulation/04-reverse-low-bits.clj` | 0.04 / 0.35 | -88.6% | 0.04 / 0.76 | -94.7% | 1.8 / 119.7 | -98.5% |
| `05-bit-manipulation/05-power-of-two.clj` | 0.15 / 0.41 | -63.4% | 0.15 / 0.79 | -81.0% | 1.8 / 234.8 | -99.2% |
| `05-bit-manipulation/06-insert-bit-field.clj` | 0.02 / 0.34 | -94.0% | 0.02 / 0.76 | -97.4% | 1.8 / 122.3 | -98.5% |
| `06-math-and-logic/01-euclidean-gcd.clj` | 0.13 / 0.50 | -74.0% | 0.12 / 0.91 | -86.8% | 1.7 / 370.0 | -99.5% |
| `06-math-and-logic/02-least-common-multiple.clj` | 0.05 / 0.37 | -86.5% | 0.05 / 0.76 | -93.4% | 1.9 / 160.3 | -98.8% |
| `06-math-and-logic/03-prime-count.clj` | 0.03 / 0.33 | -90.9% | 0.03 / 0.73 | -95.9% | 1.9 / 113.5 | -98.4% |
| `06-math-and-logic/04-factorial-trailing-zeros.clj` | 0.04 / 0.40 | -89.9% | 0.04 / 0.80 | -95.0% | 1.8 / 236.2 | -99.2% |
| `06-math-and-logic/05-integer-square-root.clj` | 0.17 / 0.58 | -70.7% | 0.17 / 1.01 | -83.2% | 1.8 / 506.2 | -99.7% |
| `06-math-and-logic/06-modular-power.clj` | 0.09 / 0.47 | -80.9% | 0.09 / 0.89 | -89.8% | 1.7 / 364.2 | -99.5% |
| `07-object-oriented-design/01-point-record.clj` | 0.01 / 0.33 | -97.0% | 0.00 / 0.72 | -100.0% | 5.8 / 106.8 | -94.6% |
| `07-object-oriented-design/02-shape-protocol.clj` | 0.01 / 0.34 | -97.1% | 0.01 / 0.71 | -98.6% | 5.8 / 108.4 | -94.6% |
| `07-object-oriented-design/03-payroll-protocol.clj` | 0.01 / 0.34 | -97.0% | 0.01 / 0.74 | -98.7% | 1.8 / 109.8 | -98.4% |
| `07-object-oriented-design/04-card-records.clj` | 0.03 / 0.32 | -90.6% | 0.03 / 0.72 | -95.8% | 1.8 / 100.2 | -98.2% |
| `07-object-oriented-design/05-file-tree-protocol.clj` | 0.02 / 0.35 | -94.3% | 0.02 / 0.85 | -97.7% | 5.3 / 127.8 | -95.9% |
| `07-object-oriented-design/06-record-updates.clj` | 0.06 / 0.34 | -82.4% | 0.06 / 0.75 | -92.0% | 5.8 / 115.3 | -95.0% |
| `08-recursion-and-dp/01-fibonacci.clj` | 0.05 / 0.34 | -85.3% | 0.05 / 0.74 | -93.2% | 1.8 / 113.6 | -98.4% |
| `08-recursion-and-dp/02-staircase-ways.clj` | 0.02 / 0.32 | -93.8% | 0.02 / 0.70 | -97.2% | 1.8 / 97.2 | -98.2% |
| `08-recursion-and-dp/03-grid-paths.clj` | 0.07 / 0.39 | -82.1% | 0.07 / 0.81 | -91.4% | 5.7 / 233.4 | -97.6% |
| `08-recursion-and-dp/04-coin-change.clj` | 0.10 / 0.49 | -79.6% | 0.10 / 0.96 | -89.6% | 5.8 / 369.1 | -98.4% |
| `08-recursion-and-dp/05-longest-increasing-subsequence.clj` | 0.02 / 0.34 | -94.0% | 0.02 / 0.79 | -97.5% | 5.8 / 116.6 | -95.0% |
| `08-recursion-and-dp/06-subset-sum.clj` | 0.08 / 0.43 | -81.4% | 0.08 / 0.84 | -90.5% | 5.8 / 320.2 | -98.2% |
| `09-sorting-and-searching/01-binary-search.clj` | 0.09 / 0.37 | -75.7% | 0.09 / 0.75 | -88.0% | 1.8 / 126.6 | -98.6% |
| `09-sorting-and-searching/02-insertion-sort.clj` | 0.03 / 0.36 | -91.7% | 0.03 / 0.87 | -96.6% | 4.8 / 124.7 | -96.2% |
| `09-sorting-and-searching/03-bubble-sort-vector.clj` | 0.04 / 0.36 | -88.9% | 0.04 / 0.79 | -94.9% | 5.8 / 167.4 | -96.5% |
| `09-sorting-and-searching/04-merge-sorted-vectors.clj` | 0.03 / 0.35 | -91.4% | 0.03 / 0.81 | -96.9% | 5.7 / 120.6 | -95.3% |
| `09-sorting-and-searching/05-rotated-search.clj` | 0.08 / 0.36 | -77.8% | 0.08 / 0.74 | -89.3% | 1.8 / 115.8 | -98.4% |
| `09-sorting-and-searching/06-frequency-table.clj` | 0.05 / 0.36 | -86.1% | 0.05 / 0.82 | -93.9% | 5.9 / 118.4 | -95.1% |
| `10-moderate-problems/01-maximum-subarray.clj` | 0.02 / 0.32 | -93.8% | 0.02 / 0.69 | -97.1% | 1.8 / 93.3 | -98.1% |
| `10-moderate-problems/02-pair-sum-count.clj` | 0.05 / 0.34 | -85.3% | 0.05 / 0.73 | -93.2% | 1.8 / 95.9 | -98.1% |
| `10-moderate-problems/03-mastermind-score.clj` | 0.08 / 0.39 | -79.5% | 0.07 / 0.92 | -92.3% | 5.7 / 131.9 | -95.7% |
| `10-moderate-problems/04-peak-population.clj` | 0.20 / 0.36 | -44.4% | 0.20 / 0.79 | -74.5% | 5.7 / 115.0 | -95.1% |
| `10-moderate-problems/05-arithmetic-swap.clj` | 0.03 / 0.35 | -91.4% | 0.03 / 0.75 | -96.0% | 1.8 / 175.1 | -99.0% |
| `10-moderate-problems/06-board-lengths.clj` | 0.12 / 0.49 | -75.5% | 0.12 / 1.00 | -88.5% | 5.8 / 289.8 | -98.0% |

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
