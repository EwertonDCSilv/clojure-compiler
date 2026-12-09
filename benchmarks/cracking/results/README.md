# Cracking: Native × Clojure/JVM

[Benchmark catalog](../../README.md) · [Suite guide](../README.md) ·
[CSV](extreme.csv) · [Measurement provenance](../../results/native-jvm-metadata.json)

Measured on **2026-12-08**, compiler
[`e8f104c`](https://github.com/EwertonDCSilv/clojure-compiler/commit/e8f104ca0921b2c6dc001f07f98d85ea8916a5b2).
The official publication command was:

```bash
make benchmark-page-refresh
```

Ten complete rounds compare all 98 workloads: 60 belong to this suite.
The workflow validates case identity, scale 25, Clojure 1.12.5, statuses and
checksums across every round before publishing per-case medians. It regenerates
`docs/assets/benchmarks/data.js` and invokes `make benchmarks-charts` for all 18 SVGs.
Raw CSVs remain in `target/benchmark-page-refresh.9NTp9E/`; the provenance file records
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
- Wall time totals: Native **3.92 s**, JVM **22.95 s**.
- CPU totals: Native **3.84 s**, JVM **48.60 s**.
- Median per-case RSS: Native **4.9 MiB**, JVM **117.9 MiB**.
- Native uses less wall time in **60** cases, less CPU in
  **60**, and less RSS in **60**.
- Median ratios JVM/Native: wall **8.375×**,
  CPU **18.375×**, RSS **50.738×**.
- Compilation totals: Native **145265 ms**, JVM AOT
  **29388 ms**.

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
| `01-arrays-and-strings/01-vector-sum.clj` | 0.00 / 0.33 | -100.0% | 0.00 / 0.71 | -100.0% | 1.9 / 95.3 | -98.0% |
| `01-arrays-and-strings/02-reverse-vector.clj` | 0.01 / 0.34 | -97.0% | 0.01 / 0.72 | -98.6% | 5.7 / 109.9 | -94.8% |
| `01-arrays-and-strings/03-rotate-left.clj` | 0.02 / 0.34 | -94.2% | 0.01 / 0.82 | -98.8% | 5.9 / 116.2 | -95.0% |
| `01-arrays-and-strings/04-compact-adjacent.clj` | 0.02 / 0.34 | -94.1% | 0.02 / 0.73 | -97.3% | 5.7 / 118.2 | -95.1% |
| `01-arrays-and-strings/05-matrix-diagonals.clj` | 0.01 / 0.33 | -97.0% | 0.01 / 0.72 | -98.6% | 1.9 / 95.5 | -98.0% |
| `01-arrays-and-strings/06-rolling-hash.clj` | 0.00 / 0.33 | -100.0% | 0.00 / 0.72 | -100.0% | 1.9 / 117.1 | -98.4% |
| `02-linked-lists/01-remove-value.clj` | 0.02 / 0.35 | -94.3% | 0.02 / 0.79 | -97.5% | 5.0 / 123.1 | -95.9% |
| `02-linked-lists/02-kth-from-end.clj` | 0.01 / 0.33 | -97.0% | 0.01 / 0.74 | -98.7% | 1.9 / 101.2 | -98.2% |
| `02-linked-lists/03-stable-partition.clj` | 0.04 / 0.40 | -90.0% | 0.04 / 0.98 | -95.9% | 5.1 / 148.4 | -96.5% |
| `02-linked-lists/04-reversed-digits.clj` | 0.07 / 0.41 | -82.9% | 0.07 / 0.85 | -91.8% | 5.1 / 218.2 | -97.7% |
| `02-linked-lists/05-palindrome-list.clj` | 0.04 / 0.34 | -88.2% | 0.04 / 0.74 | -94.6% | 5.0 / 117.3 | -95.7% |
| `02-linked-lists/06-merge-sorted.clj` | 0.01 / 0.35 | -97.1% | 0.01 / 0.78 | -98.7% | 4.9 / 104.6 | -95.3% |
| `03-stacks-and-queues/01-stack-drain.clj` | 0.02 / 0.35 | -94.3% | 0.02 / 0.76 | -97.4% | 4.9 / 128.5 | -96.2% |
| `03-stacks-and-queues/02-min-stack.clj` | 0.06 / 0.33 | -81.8% | 0.05 / 0.73 | -93.2% | 5.8 / 115.3 | -94.9% |
| `03-stacks-and-queues/03-queue-two-stacks.clj` | 0.19 / 0.41 | -53.1% | 0.19 / 0.88 | -78.3% | 5.9 / 200.9 | -97.1% |
| `03-stacks-and-queues/04-balanced-tokens.clj` | 0.03 / 0.33 | -90.9% | 0.03 / 0.73 | -95.9% | 1.9 / 98.8 | -98.1% |
| `03-stacks-and-queues/05-monotonic-spans.clj` | 0.01 / 0.32 | -96.9% | 0.01 / 0.70 | -98.6% | 1.9 / 94.6 | -98.0% |
| `03-stacks-and-queues/06-round-robin.clj` | 0.21 / 0.51 | -58.8% | 0.21 / 1.02 | -79.5% | 5.2 / 321.4 | -98.4% |
| `04-trees-and-graphs/01-tree-height.clj` | 0.02 / 0.34 | -94.2% | 0.02 / 0.73 | -97.3% | 1.9 / 94.5 | -98.0% |
| `04-trees-and-graphs/02-bst-search.clj` | 0.02 / 0.34 | -94.1% | 0.02 / 0.73 | -97.3% | 1.9 / 100.6 | -98.2% |
| `04-trees-and-graphs/03-level-sums.clj` | 0.01 / 0.33 | -95.5% | 0.01 / 0.73 | -98.6% | 1.9 / 98.5 | -98.1% |
| `04-trees-and-graphs/04-balanced-tree.clj` | 0.02 / 0.34 | -94.1% | 0.02 / 0.76 | -97.4% | 1.9 / 100.6 | -98.1% |
| `04-trees-and-graphs/05-graph-reachability.clj` | 0.10 / 0.44 | -77.3% | 0.10 / 0.94 | -89.4% | 5.6 / 233.4 | -97.6% |
| `04-trees-and-graphs/06-connected-components.clj` | 0.11 / 0.44 | -75.0% | 0.11 / 0.94 | -88.4% | 5.9 / 215.3 | -97.3% |
| `05-bit-manipulation/01-popcount.clj` | 0.13 / 0.44 | -70.5% | 0.13 / 0.85 | -84.8% | 1.9 / 233.0 | -99.2% |
| `05-bit-manipulation/02-bit-parity.clj` | 0.31 / 0.64 | -51.6% | 0.30 / 1.05 | -71.4% | 1.9 / 362.7 | -99.5% |
| `05-bit-manipulation/03-hamming-distance.clj` | 0.11 / 0.44 | -75.0% | 0.11 / 0.85 | -87.1% | 1.8 / 232.6 | -99.2% |
| `05-bit-manipulation/04-reverse-low-bits.clj` | 0.05 / 0.36 | -86.1% | 0.05 / 0.77 | -93.5% | 1.9 / 114.4 | -98.4% |
| `05-bit-manipulation/05-power-of-two.clj` | 0.20 / 0.41 | -50.6% | 0.20 / 0.81 | -75.3% | 1.9 / 231.6 | -99.2% |
| `05-bit-manipulation/06-insert-bit-field.clj` | 0.02 / 0.34 | -94.1% | 0.02 / 0.75 | -97.3% | 1.9 / 114.9 | -98.4% |
| `06-math-and-logic/01-euclidean-gcd.clj` | 0.15 / 0.51 | -70.6% | 0.15 / 0.94 | -84.0% | 1.9 / 367.3 | -99.5% |
| `06-math-and-logic/02-least-common-multiple.clj` | 0.06 / 0.39 | -84.4% | 0.06 / 0.81 | -92.5% | 1.9 / 165.5 | -98.9% |
| `06-math-and-logic/03-prime-count.clj` | 0.04 / 0.34 | -88.2% | 0.04 / 0.73 | -94.5% | 1.9 / 107.8 | -98.3% |
| `06-math-and-logic/04-factorial-trailing-zeros.clj` | 0.04 / 0.41 | -90.1% | 0.04 / 0.80 | -95.0% | 1.9 / 232.1 | -99.2% |
| `06-math-and-logic/05-integer-square-root.clj` | 0.20 / 0.60 | -67.5% | 0.19 / 1.04 | -81.7% | 1.9 / 488.4 | -99.6% |
| `06-math-and-logic/06-modular-power.clj` | 0.12 / 0.49 | -76.5% | 0.11 / 0.91 | -87.9% | 1.9 / 366.8 | -99.5% |
| `07-object-oriented-design/01-point-record.clj` | 0.01 / 0.34 | -97.1% | 0.01 / 0.74 | -98.6% | 5.9 / 110.9 | -94.7% |
| `07-object-oriented-design/02-shape-protocol.clj` | 0.01 / 0.34 | -97.0% | 0.01 / 0.73 | -98.6% | 5.9 / 107.9 | -94.5% |
| `07-object-oriented-design/03-payroll-protocol.clj` | 0.02 / 0.33 | -93.9% | 0.01 / 0.74 | -98.6% | 5.7 / 105.6 | -94.6% |
| `07-object-oriented-design/04-card-records.clj` | 0.04 / 0.33 | -87.9% | 0.04 / 0.73 | -94.5% | 5.7 / 101.6 | -94.3% |
| `07-object-oriented-design/05-file-tree-protocol.clj` | 0.02 / 0.36 | -94.4% | 0.02 / 0.85 | -97.6% | 5.5 / 128.3 | -95.7% |
| `07-object-oriented-design/06-record-updates.clj` | 0.07 / 0.34 | -79.4% | 0.07 / 0.77 | -90.9% | 5.9 / 116.6 | -95.0% |
| `08-recursion-and-dp/01-fibonacci.clj` | 0.09 / 0.35 | -74.3% | 0.09 / 0.74 | -87.9% | 1.9 / 114.0 | -98.4% |
| `08-recursion-and-dp/02-staircase-ways.clj` | 0.02 / 0.33 | -93.9% | 0.02 / 0.72 | -97.2% | 1.9 / 98.3 | -98.1% |
| `08-recursion-and-dp/03-grid-paths.clj` | 0.08 / 0.41 | -80.2% | 0.07 / 0.85 | -91.8% | 5.7 / 230.4 | -97.5% |
| `08-recursion-and-dp/04-coin-change.clj` | 0.10 / 0.50 | -80.0% | 0.10 / 0.98 | -89.8% | 5.8 / 364.8 | -98.4% |
| `08-recursion-and-dp/05-longest-increasing-subsequence.clj` | 0.02 / 0.35 | -94.3% | 0.02 / 0.80 | -97.5% | 5.8 / 116.1 | -95.0% |
| `08-recursion-and-dp/06-subset-sum.clj` | 0.08 / 0.45 | -82.2% | 0.08 / 0.92 | -91.3% | 5.7 / 319.7 | -98.2% |
| `09-sorting-and-searching/01-binary-search.clj` | 0.10 / 0.38 | -73.3% | 0.10 / 0.79 | -87.3% | 1.9 / 134.1 | -98.6% |
| `09-sorting-and-searching/02-insertion-sort.clj` | 0.03 / 0.37 | -91.9% | 0.03 / 0.89 | -96.6% | 5.0 / 124.5 | -96.0% |
| `09-sorting-and-searching/03-bubble-sort-vector.clj` | 0.05 / 0.37 | -86.5% | 0.04 / 0.81 | -95.1% | 5.7 / 166.6 | -96.6% |
| `09-sorting-and-searching/04-merge-sorted-vectors.clj` | 0.03 / 0.37 | -91.9% | 0.03 / 0.85 | -96.5% | 5.7 / 120.8 | -95.2% |
| `09-sorting-and-searching/05-rotated-search.clj` | 0.09 / 0.36 | -75.0% | 0.09 / 0.75 | -88.0% | 1.9 / 115.3 | -98.4% |
| `09-sorting-and-searching/06-frequency-table.clj` | 0.06 / 0.37 | -83.8% | 0.06 / 0.81 | -92.6% | 5.9 / 117.7 | -95.0% |
| `10-moderate-problems/01-maximum-subarray.clj` | 0.02 / 0.33 | -93.9% | 0.02 / 0.69 | -97.1% | 1.8 / 95.4 | -98.1% |
| `10-moderate-problems/02-pair-sum-count.clj` | 0.07 / 0.35 | -80.0% | 0.06 / 0.73 | -91.8% | 1.9 / 97.0 | -98.1% |
| `10-moderate-problems/03-mastermind-score.clj` | 0.09 / 0.39 | -76.9% | 0.09 / 0.91 | -90.1% | 5.8 / 129.1 | -95.5% |
| `10-moderate-problems/04-peak-population.clj` | 0.21 / 0.36 | -41.7% | 0.21 / 0.80 | -73.6% | 5.8 / 118.6 | -95.1% |
| `10-moderate-problems/05-arithmetic-swap.clj` | 0.03 / 0.35 | -91.4% | 0.03 / 0.73 | -95.9% | 1.9 / 168.6 | -98.9% |
| `10-moderate-problems/06-board-lengths.clj` | 0.11 / 0.51 | -78.2% | 0.11 / 0.98 | -88.8% | 5.8 / 284.1 | -98.0% |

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
