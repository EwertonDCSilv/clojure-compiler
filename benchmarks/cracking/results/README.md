# Cracking: Native × Clojure/JVM

[Benchmark catalog](../../README.md) · [Suite guide](../README.md) ·
[CSV](extreme.csv) · [Measurement provenance](../../results/native-jvm-metadata.json)

Measured on **2026-12-11**, compiler
[`f1f9100`](https://github.com/EwertonDCSilv/clojure-compiler/commit/f1f9100d5a3b0958a032e6527d0171a21821877e).
The official publication command was:

```bash
make pre-release-check
```

Ten complete rounds compare all 98 workloads: 60 belong to this suite.
The workflow validates case identity, scale 25, Clojure 1.12.5, statuses and
checksums across every round before publishing per-case medians. It regenerates
`docs/assets/benchmarks/data.js` and invokes `make benchmarks-charts` for all 18 SVGs.
Raw CSVs remain in `target/pre-release-check/20261211T053253Z/`; the provenance file records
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
- Wall time totals: Native **3.25 s**, JVM **22.04 s**.
- CPU totals: Native **3.19 s**, JVM **46.88 s**.
- Median per-case RSS: Native **1.9 MiB**, JVM **118.4 MiB**.
- Native uses less wall time in **60** cases, less CPU in
  **60**, and less RSS in **60**.
- Median ratios JVM/Native: wall **10.208×**,
  CPU **23.500×**, RSS **51.653×**.
- Compilation totals: Native **150160 ms**, JVM AOT
  **28356 ms**.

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
| `01-arrays-and-strings/01-vector-sum.clj` | 0.00 / 0.32 | -100.0% | 0.00 / 0.67 | -100.0% | 1.9 / 93.9 | -98.0% |
| `01-arrays-and-strings/02-reverse-vector.clj` | 0.01 / 0.33 | -96.9% | 0.01 / 0.71 | -98.6% | 5.7 / 109.4 | -94.8% |
| `01-arrays-and-strings/03-rotate-left.clj` | 0.01 / 0.33 | -97.0% | 0.01 / 0.77 | -98.7% | 5.7 / 116.6 | -95.1% |
| `01-arrays-and-strings/04-compact-adjacent.clj` | 0.02 / 0.33 | -93.9% | 0.02 / 0.73 | -97.3% | 5.8 / 123.0 | -95.3% |
| `01-arrays-and-strings/05-matrix-diagonals.clj` | 0.01 / 0.32 | -96.9% | 0.01 / 0.69 | -98.5% | 1.8 / 97.6 | -98.1% |
| `01-arrays-and-strings/06-rolling-hash.clj` | 0.00 / 0.32 | -100.0% | 0.00 / 0.70 | -100.0% | 1.9 / 114.6 | -98.4% |
| `02-linked-lists/01-remove-value.clj` | 0.02 / 0.34 | -94.1% | 0.02 / 0.75 | -97.3% | 4.8 / 116.5 | -95.9% |
| `02-linked-lists/02-kth-from-end.clj` | 0.01 / 0.32 | -96.9% | 0.01 / 0.70 | -98.6% | 1.9 / 96.4 | -98.0% |
| `02-linked-lists/03-stable-partition.clj` | 0.04 / 0.38 | -89.5% | 0.04 / 0.95 | -96.3% | 4.8 / 148.8 | -96.8% |
| `02-linked-lists/04-reversed-digits.clj` | 0.07 / 0.40 | -82.5% | 0.07 / 0.83 | -91.6% | 4.8 / 219.5 | -97.8% |
| `02-linked-lists/05-palindrome-list.clj` | 0.03 / 0.33 | -90.9% | 0.03 / 0.72 | -95.9% | 4.8 / 115.6 | -95.9% |
| `02-linked-lists/06-merge-sorted.clj` | 0.01 / 0.33 | -97.0% | 0.01 / 0.74 | -98.6% | 4.8 / 104.1 | -95.4% |
| `03-stacks-and-queues/01-stack-drain.clj` | 0.02 / 0.34 | -94.1% | 0.02 / 0.73 | -97.3% | 4.8 / 130.6 | -96.3% |
| `03-stacks-and-queues/02-min-stack.clj` | 0.03 / 0.32 | -90.6% | 0.03 / 0.72 | -95.8% | 5.8 / 119.7 | -95.1% |
| `03-stacks-and-queues/03-queue-two-stacks.clj` | 0.12 / 0.39 | -69.2% | 0.12 / 0.84 | -85.7% | 5.9 / 202.6 | -97.1% |
| `03-stacks-and-queues/04-balanced-tokens.clj` | 0.02 / 0.32 | -93.8% | 0.02 / 0.70 | -97.1% | 1.7 / 97.8 | -98.3% |
| `03-stacks-and-queues/05-monotonic-spans.clj` | 0.01 / 0.31 | -96.8% | 0.01 / 0.68 | -98.5% | 1.8 / 95.4 | -98.1% |
| `03-stacks-and-queues/06-round-robin.clj` | 0.19 / 0.48 | -60.4% | 0.18 / 1.00 | -81.5% | 4.8 / 322.3 | -98.5% |
| `04-trees-and-graphs/01-tree-height.clj` | 0.02 / 0.32 | -93.8% | 0.02 / 0.68 | -97.0% | 1.8 / 95.0 | -98.1% |
| `04-trees-and-graphs/02-bst-search.clj` | 0.02 / 0.32 | -93.8% | 0.01 / 0.71 | -98.6% | 1.9 / 95.5 | -98.0% |
| `04-trees-and-graphs/03-level-sums.clj` | 0.01 / 0.32 | -96.8% | 0.01 / 0.70 | -98.6% | 1.9 / 94.5 | -98.0% |
| `04-trees-and-graphs/04-balanced-tree.clj` | 0.02 / 0.33 | -93.9% | 0.02 / 0.74 | -97.3% | 1.7 / 97.9 | -98.3% |
| `04-trees-and-graphs/05-graph-reachability.clj` | 0.08 / 0.43 | -81.4% | 0.08 / 0.90 | -91.1% | 5.0 / 234.3 | -97.8% |
| `04-trees-and-graphs/06-connected-components.clj` | 0.09 / 0.42 | -78.8% | 0.09 / 0.91 | -90.1% | 5.7 / 216.4 | -97.4% |
| `05-bit-manipulation/01-popcount.clj` | 0.10 / 0.43 | -76.7% | 0.09 / 0.85 | -89.5% | 1.7 / 232.0 | -99.3% |
| `05-bit-manipulation/02-bit-parity.clj` | 0.22 / 0.60 | -63.3% | 0.22 / 1.05 | -79.0% | 1.7 / 370.8 | -99.5% |
| `05-bit-manipulation/03-hamming-distance.clj` | 0.08 / 0.41 | -80.5% | 0.08 / 0.81 | -90.1% | 1.7 / 232.2 | -99.3% |
| `05-bit-manipulation/04-reverse-low-bits.clj` | 0.04 / 0.34 | -88.2% | 0.04 / 0.72 | -94.5% | 1.7 / 115.9 | -98.5% |
| `05-bit-manipulation/05-power-of-two.clj` | 0.15 / 0.39 | -61.5% | 0.15 / 0.78 | -80.8% | 1.8 / 232.2 | -99.2% |
| `05-bit-manipulation/06-insert-bit-field.clj` | 0.02 / 0.33 | -93.9% | 0.02 / 0.73 | -97.3% | 1.8 / 119.3 | -98.5% |
| `06-math-and-logic/01-euclidean-gcd.clj` | 0.12 / 0.49 | -75.5% | 0.12 / 0.88 | -86.4% | 1.9 / 362.2 | -99.5% |
| `06-math-and-logic/02-least-common-multiple.clj` | 0.05 / 0.36 | -86.1% | 0.05 / 0.77 | -93.5% | 1.8 / 167.1 | -98.9% |
| `06-math-and-logic/03-prime-count.clj` | 0.03 / 0.33 | -90.9% | 0.03 / 0.70 | -95.7% | 1.7 / 107.9 | -98.4% |
| `06-math-and-logic/04-factorial-trailing-zeros.clj` | 0.04 / 0.39 | -89.7% | 0.04 / 0.74 | -94.6% | 1.9 / 230.7 | -99.2% |
| `06-math-and-logic/05-integer-square-root.clj` | 0.17 / 0.57 | -70.2% | 0.17 / 1.00 | -83.0% | 1.7 / 495.4 | -99.6% |
| `06-math-and-logic/06-modular-power.clj` | 0.09 / 0.48 | -81.2% | 0.09 / 0.89 | -89.8% | 1.7 / 361.9 | -99.5% |
| `07-object-oriented-design/01-point-record.clj` | 0.01 / 0.33 | -97.0% | 0.00 / 0.70 | -100.0% | 5.7 / 108.5 | -94.7% |
| `07-object-oriented-design/02-shape-protocol.clj` | 0.01 / 0.33 | -97.0% | 0.01 / 0.72 | -98.6% | 5.8 / 115.7 | -95.0% |
| `07-object-oriented-design/03-payroll-protocol.clj` | 0.01 / 0.32 | -96.9% | 0.01 / 0.74 | -98.7% | 1.7 / 113.5 | -98.5% |
| `07-object-oriented-design/04-card-records.clj` | 0.03 / 0.32 | -90.6% | 0.03 / 0.71 | -95.8% | 1.8 / 101.2 | -98.2% |
| `07-object-oriented-design/05-file-tree-protocol.clj` | 0.02 / 0.35 | -94.3% | 0.02 / 0.82 | -97.6% | 5.3 / 127.7 | -95.8% |
| `07-object-oriented-design/06-record-updates.clj` | 0.06 / 0.33 | -81.8% | 0.06 / 0.74 | -91.9% | 5.8 / 117.5 | -95.1% |
| `08-recursion-and-dp/01-fibonacci.clj` | 0.05 / 0.33 | -84.8% | 0.05 / 0.69 | -92.8% | 1.9 / 113.8 | -98.4% |
| `08-recursion-and-dp/02-staircase-ways.clj` | 0.02 / 0.31 | -93.5% | 0.02 / 0.69 | -97.1% | 1.9 / 99.1 | -98.1% |
| `08-recursion-and-dp/03-grid-paths.clj` | 0.07 / 0.39 | -81.8% | 0.07 / 0.82 | -91.5% | 5.7 / 237.7 | -97.6% |
| `08-recursion-and-dp/04-coin-change.clj` | 0.10 / 0.48 | -79.2% | 0.10 / 0.95 | -89.5% | 5.8 / 367.3 | -98.4% |
| `08-recursion-and-dp/05-longest-increasing-subsequence.clj` | 0.02 / 0.33 | -93.9% | 0.02 / 0.77 | -97.4% | 5.7 / 116.9 | -95.1% |
| `08-recursion-and-dp/06-subset-sum.clj` | 0.08 / 0.43 | -81.4% | 0.08 / 0.86 | -90.7% | 5.9 / 325.3 | -98.2% |
| `09-sorting-and-searching/01-binary-search.clj` | 0.09 / 0.36 | -75.0% | 0.09 / 0.75 | -88.0% | 1.7 / 129.1 | -98.7% |
| `09-sorting-and-searching/02-insertion-sort.clj` | 0.03 / 0.36 | -91.7% | 0.03 / 0.87 | -96.6% | 4.9 / 125.0 | -96.1% |
| `09-sorting-and-searching/03-bubble-sort-vector.clj` | 0.04 / 0.35 | -88.6% | 0.04 / 0.76 | -94.7% | 5.7 / 164.6 | -96.5% |
| `09-sorting-and-searching/04-merge-sorted-vectors.clj` | 0.03 / 0.35 | -91.4% | 0.03 / 0.81 | -96.9% | 5.9 / 123.7 | -95.2% |
| `09-sorting-and-searching/05-rotated-search.clj` | 0.08 / 0.35 | -77.1% | 0.08 / 0.71 | -88.8% | 1.8 / 115.4 | -98.4% |
| `09-sorting-and-searching/06-frequency-table.clj` | 0.05 / 0.36 | -86.1% | 0.04 / 0.80 | -95.0% | 5.8 / 117.0 | -95.0% |
| `10-moderate-problems/01-maximum-subarray.clj` | 0.02 / 0.31 | -93.5% | 0.02 / 0.67 | -97.0% | 1.8 / 97.1 | -98.2% |
| `10-moderate-problems/02-pair-sum-count.clj` | 0.05 / 0.33 | -84.8% | 0.05 / 0.73 | -93.2% | 1.7 / 100.5 | -98.3% |
| `10-moderate-problems/03-mastermind-score.clj` | 0.07 / 0.38 | -81.6% | 0.07 / 0.89 | -92.1% | 5.8 / 131.3 | -95.6% |
| `10-moderate-problems/04-peak-population.clj` | 0.20 / 0.35 | -42.9% | 0.20 / 0.76 | -73.7% | 5.7 / 115.0 | -95.1% |
| `10-moderate-problems/05-arithmetic-swap.clj` | 0.03 / 0.35 | -91.4% | 0.03 / 0.75 | -96.0% | 1.9 / 174.9 | -98.9% |
| `10-moderate-problems/06-board-lengths.clj` | 0.11 / 0.48 | -77.1% | 0.11 / 0.95 | -88.5% | 5.8 / 288.4 | -98.0% |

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
