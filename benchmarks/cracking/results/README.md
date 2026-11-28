# Cracking: Native × Clojure/JVM

[Benchmark catalog](../../README.md) · [Suite guide](../README.md) ·
[CSV](extreme.csv) · [Measurement provenance](../../results/native-jvm-metadata.json)

Measured on **2026-11-28**, compiler
[`73f6dd4`](https://github.com/EwertonDCSilv/clojure-compiler/commit/73f6dd4c485f204a7d9ad18324b5f07787e4d89a).
The official publication command was:

```bash
CARGO_NET_OFFLINE=true make benchmark-page-refresh
```

Ten complete rounds compare all 98 workloads: 60 belong to this suite.
The workflow validates case identity, scale 25, Clojure 1.12.5, statuses and
checksums across every round before publishing per-case medians. It regenerates
`docs/assets/benchmarks/data.js` and invokes `make benchmarks-charts` for all 18 SVGs.
Raw CSVs remain in `target/benchmark-page-refresh.RufklN/`; the provenance file records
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
- Wall time totals: Native **5.10 s**, JVM **23.99 s**.
- CPU totals: Native **4.90 s**, JVM **50.56 s**.
- Median per-case RSS: Native **4.7 MiB**, JVM **119.4 MiB**.
- Native uses less wall time in **60** cases, less CPU in
  **60**, and less RSS in **59**.
- Median ratios JVM/Native: wall **5.881×**,
  CPU **14.208×**, RSS **33.215×**.
- Compilation totals: Native **89866 ms**, JVM AOT
  **31364 ms**.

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
| `01-arrays-and-strings/01-vector-sum.clj` | 0.00 / 0.35 | -100.0% | 0.00 / 0.73 | -100.0% | 1.6 / 98.7 | -98.4% |
| `01-arrays-and-strings/02-reverse-vector.clj` | 0.02 / 0.35 | -94.3% | 0.01 / 0.75 | -98.7% | 16.2 / 109.5 | -85.2% |
| `01-arrays-and-strings/03-rotate-left.clj` | 0.02 / 0.36 | -94.4% | 0.01 / 0.84 | -98.8% | 10.5 / 120.3 | -91.3% |
| `01-arrays-and-strings/04-compact-adjacent.clj` | 0.04 / 0.36 | -90.3% | 0.03 / 0.76 | -96.1% | 16.2 / 115.7 | -86.0% |
| `01-arrays-and-strings/05-matrix-diagonals.clj` | 0.01 / 0.34 | -97.1% | 0.01 / 0.76 | -98.7% | 1.8 / 94.8 | -98.2% |
| `01-arrays-and-strings/06-rolling-hash.clj` | 0.00 / 0.35 | -100.0% | 0.00 / 0.75 | -100.0% | 1.6 / 113.4 | -98.6% |
| `02-linked-lists/01-remove-value.clj` | 0.02 / 0.37 | -94.6% | 0.01 / 0.81 | -98.8% | 4.7 / 120.1 | -96.1% |
| `02-linked-lists/02-kth-from-end.clj` | 0.01 / 0.34 | -97.1% | 0.01 / 0.76 | -98.7% | 1.6 / 94.8 | -98.3% |
| `02-linked-lists/03-stable-partition.clj` | 0.02 / 0.41 | -95.1% | 0.02 / 0.96 | -97.9% | 4.8 / 135.4 | -96.5% |
| `02-linked-lists/04-reversed-digits.clj` | 0.06 / 0.43 | -86.2% | 0.06 / 0.91 | -93.4% | 5.0 / 212.9 | -97.7% |
| `02-linked-lists/05-palindrome-list.clj` | 0.03 / 0.37 | -91.9% | 0.03 / 0.79 | -96.2% | 4.8 / 114.3 | -95.8% |
| `02-linked-lists/06-merge-sorted.clj` | 0.01 / 0.37 | -97.3% | 0.01 / 0.82 | -98.8% | 4.7 / 104.4 | -95.5% |
| `03-stacks-and-queues/01-stack-drain.clj` | 0.01 / 0.37 | -95.9% | 0.01 / 0.78 | -98.7% | 4.6 / 126.5 | -96.3% |
| `03-stacks-and-queues/02-min-stack.clj` | 0.10 / 0.35 | -71.8% | 0.09 / 0.79 | -88.5% | 16.4 / 116.4 | -85.9% |
| `03-stacks-and-queues/03-queue-two-stacks.clj` | 0.29 / 0.43 | -31.4% | 0.28 / 0.89 | -68.0% | 14.4 / 201.3 | -92.8% |
| `03-stacks-and-queues/04-balanced-tokens.clj` | 0.03 / 0.37 | -91.9% | 0.03 / 0.76 | -96.1% | 1.5 / 100.4 | -98.5% |
| `03-stacks-and-queues/05-monotonic-spans.clj` | 0.01 / 0.34 | -97.1% | 0.01 / 0.78 | -98.7% | 1.6 / 97.7 | -98.4% |
| `03-stacks-and-queues/06-round-robin.clj` | 0.12 / 0.51 | -76.5% | 0.12 / 1.01 | -88.2% | 5.0 / 321.7 | -98.5% |
| `04-trees-and-graphs/01-tree-height.clj` | 0.12 / 0.35 | -67.1% | 0.11 / 0.76 | -85.4% | 5.3 / 97.5 | -94.5% |
| `04-trees-and-graphs/02-bst-search.clj` | 0.02 / 0.35 | -94.3% | 0.02 / 0.73 | -97.3% | 1.5 / 93.6 | -98.4% |
| `04-trees-and-graphs/03-level-sums.clj` | 0.02 / 0.34 | -94.1% | 0.02 / 0.76 | -97.4% | 1.5 / 94.6 | -98.4% |
| `04-trees-and-graphs/04-balanced-tree.clj` | 0.07 / 0.35 | -80.3% | 0.06 / 0.81 | -92.5% | 5.4 / 100.1 | -94.6% |
| `04-trees-and-graphs/05-graph-reachability.clj` | 0.05 / 0.47 | -89.2% | 0.04 / 0.98 | -95.9% | 5.4 / 233.2 | -97.7% |
| `04-trees-and-graphs/06-connected-components.clj` | 0.06 / 0.46 | -86.8% | 0.06 / 0.98 | -94.4% | 6.8 / 216.2 | -96.8% |
| `05-bit-manipulation/01-popcount.clj` | 0.13 / 0.48 | -72.9% | 0.13 / 0.92 | -85.9% | 1.6 / 235.2 | -99.3% |
| `05-bit-manipulation/02-bit-parity.clj` | 0.30 / 0.67 | -54.9% | 0.30 / 1.10 | -72.9% | 1.5 / 363.1 | -99.6% |
| `05-bit-manipulation/03-hamming-distance.clj` | 0.11 / 0.45 | -75.6% | 0.11 / 0.90 | -87.7% | 1.5 / 236.0 | -99.4% |
| `05-bit-manipulation/04-reverse-low-bits.clj` | 0.05 / 0.37 | -86.5% | 0.05 / 0.80 | -93.7% | 1.5 / 115.2 | -98.7% |
| `05-bit-manipulation/05-power-of-two.clj` | 0.28 / 0.42 | -34.5% | 0.27 / 0.85 | -68.4% | 1.5 / 231.2 | -99.3% |
| `05-bit-manipulation/06-insert-bit-field.clj` | 0.02 / 0.36 | -94.4% | 0.02 / 0.81 | -97.5% | 1.5 / 115.6 | -98.7% |
| `06-math-and-logic/01-euclidean-gcd.clj` | 0.15 / 0.52 | -71.2% | 0.15 / 0.94 | -84.1% | 1.5 / 361.5 | -99.6% |
| `06-math-and-logic/02-least-common-multiple.clj` | 0.07 / 0.41 | -83.1% | 0.07 / 0.83 | -91.6% | 1.5 / 160.2 | -99.0% |
| `06-math-and-logic/03-prime-count.clj` | 0.04 / 0.36 | -88.9% | 0.04 / 0.79 | -94.9% | 1.5 / 110.6 | -98.6% |
| `06-math-and-logic/04-factorial-trailing-zeros.clj` | 0.04 / 0.41 | -90.4% | 0.04 / 0.83 | -95.2% | 1.5 / 231.5 | -99.3% |
| `06-math-and-logic/05-integer-square-root.clj` | 0.19 / 0.61 | -68.9% | 0.18 / 1.06 | -83.0% | 1.5 / 488.6 | -99.7% |
| `06-math-and-logic/06-modular-power.clj` | 0.13 / 0.51 | -74.5% | 0.13 / 0.95 | -86.4% | 1.5 / 363.0 | -99.6% |
| `07-object-oriented-design/01-point-record.clj` | 0.06 / 0.35 | -82.9% | 0.05 / 0.75 | -93.3% | 58.3 / 106.8 | -45.4% |
| `07-object-oriented-design/02-shape-protocol.clj` | 0.07 / 0.35 | -80.0% | 0.06 / 0.76 | -92.1% | 59.8 / 109.5 | -45.4% |
| `07-object-oriented-design/03-payroll-protocol.clj` | 0.04 / 0.36 | -88.9% | 0.04 / 0.79 | -94.9% | 27.6 / 112.1 | -75.4% |
| `07-object-oriented-design/04-card-records.clj` | 0.13 / 0.35 | -62.9% | 0.12 / 0.77 | -83.8% | 66.0 / 100.9 | -34.6% |
| `07-object-oriented-design/05-file-tree-protocol.clj` | 0.06 / 0.39 | -84.4% | 0.06 / 0.91 | -93.4% | 46.2 / 127.5 | -63.7% |
| `07-object-oriented-design/06-record-updates.clj` | 0.24 / 0.35 | -30.0% | 0.24 / 0.79 | -69.6% | 194.1 / 116.0 | +67.3% |
| `08-recursion-and-dp/01-fibonacci.clj` | 0.08 / 0.37 | -78.4% | 0.08 / 0.80 | -90.0% | 1.5 / 120.9 | -98.7% |
| `08-recursion-and-dp/02-staircase-ways.clj` | 0.02 / 0.34 | -94.1% | 0.02 / 0.72 | -97.2% | 1.6 / 98.9 | -98.3% |
| `08-recursion-and-dp/03-grid-paths.clj` | 0.12 / 0.42 | -70.2% | 0.12 / 0.84 | -86.3% | 18.2 / 230.5 | -92.1% |
| `08-recursion-and-dp/04-coin-change.clj` | 0.24 / 0.51 | -52.5% | 0.23 / 1.01 | -77.3% | 20.6 / 367.2 | -94.4% |
| `08-recursion-and-dp/05-longest-increasing-subsequence.clj` | 0.09 / 0.37 | -77.0% | 0.08 / 0.83 | -90.4% | 8.3 / 116.0 | -92.9% |
| `08-recursion-and-dp/06-subset-sum.clj` | 0.15 / 0.47 | -66.7% | 0.14 / 0.90 | -83.9% | 18.3 / 319.6 | -94.3% |
| `09-sorting-and-searching/01-binary-search.clj` | 0.10 / 0.40 | -73.4% | 0.10 / 0.81 | -87.7% | 1.5 / 127.0 | -98.8% |
| `09-sorting-and-searching/02-insertion-sort.clj` | 0.03 / 0.39 | -92.2% | 0.03 / 0.95 | -96.9% | 4.6 / 125.7 | -96.3% |
| `09-sorting-and-searching/03-bubble-sort-vector.clj` | 0.10 / 0.38 | -73.3% | 0.09 / 0.79 | -88.6% | 18.4 / 159.6 | -88.5% |
| `09-sorting-and-searching/04-merge-sorted-vectors.clj` | 0.04 / 0.38 | -88.2% | 0.04 / 0.89 | -96.0% | 15.6 / 122.8 | -87.3% |
| `09-sorting-and-searching/05-rotated-search.clj` | 0.09 / 0.39 | -76.6% | 0.09 / 0.80 | -88.7% | 1.6 / 118.7 | -98.7% |
| `09-sorting-and-searching/06-frequency-table.clj` | 0.04 / 0.39 | -89.7% | 0.04 / 0.88 | -95.5% | 9.3 / 116.9 | -92.1% |
| `10-moderate-problems/01-maximum-subarray.clj` | 0.24 / 0.34 | -30.4% | 0.24 / 0.74 | -67.6% | 5.4 / 100.3 | -94.6% |
| `10-moderate-problems/02-pair-sum-count.clj` | 0.07 / 0.35 | -80.3% | 0.07 / 0.76 | -90.8% | 1.5 / 98.1 | -98.4% |
| `10-moderate-problems/03-mastermind-score.clj` | 0.09 / 0.41 | -78.3% | 0.09 / 0.94 | -90.5% | 6.1 / 128.0 | -95.3% |
| `10-moderate-problems/04-peak-population.clj` | 0.19 / 0.38 | -50.0% | 0.18 / 0.83 | -77.8% | 6.2 / 114.0 | -94.6% |
| `10-moderate-problems/05-arithmetic-swap.clj` | 0.03 / 0.37 | -91.9% | 0.03 / 0.76 | -96.1% | 1.7 / 169.3 | -99.0% |
| `10-moderate-problems/06-board-lengths.clj` | 0.11 / 0.52 | -78.8% | 0.11 / 1.03 | -89.3% | 8.3 / 287.3 | -97.1% |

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
