# Cormen/CLRS: Native × Clojure/JVM

[Benchmark catalog](../../README.md) · [Suite guide](../README.md) ·
[CSV](extreme.csv) · [Measurement provenance](../../results/native-jvm-metadata.json)

Measured on **2026-12-11**, compiler
[`74b43d6`](https://github.com/EwertonDCSilv/clojure-compiler/commit/74b43d656b525b93b469ccb4da711357da7d4774).
The official publication command was:

```bash
make pre-release-check
```

Ten complete rounds compare all 98 workloads: 30 belong to this suite.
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

- **30/30** workloads: OK, matching Native/JVM checksums in all ten rounds.
- Wall time totals: Native **9.36 s**, JVM **16.20 s**.
- CPU totals: Native **9.26 s**, JVM **30.45 s**.
- Median per-case RSS: Native **5.7 MiB**, JVM **273.0 MiB**.
- Native uses less wall time in **28** cases, less CPU in
  **30**, and less RSS in **30**.
- Median ratios JVM/Native: wall **1.895×**,
  CPU **3.715×**, RSS **63.209×**.
- Compilation totals: Native **78736 ms**, JVM AOT
  **14321 ms**.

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
| `01-foundations-and-divide-conquer/01-binary-exponentiation.clj` | 0.02 / 0.36 | -94.4% | 0.02 / 0.77 | -97.4% | 1.8 / 140.6 | -98.7% |
| `01-foundations-and-divide-conquer/02-horner-polynomial.clj` | 0.04 / 0.37 | -89.2% | 0.04 / 0.77 | -94.8% | 1.8 / 167.1 | -98.9% |
| `01-foundations-and-divide-conquer/03-prefix-range-sums.clj` | 0.04 / 0.41 | -90.4% | 0.03 / 0.82 | -96.4% | 5.9 / 231.3 | -97.5% |
| `01-foundations-and-divide-conquer/04-iterative-binary-search.clj` | 0.09 / 0.38 | -76.3% | 0.08 / 0.80 | -89.9% | 1.7 / 120.3 | -98.6% |
| `01-foundations-and-divide-conquer/05-maximum-subarray-divide.clj` | 0.30 / 0.46 | -34.8% | 0.29 / 0.92 | -67.8% | 4.8 / 197.5 | -97.6% |
| `02-sorting-and-order-statistics/01-insertion-sort.clj` | 0.22 / 0.50 | -56.0% | 0.21 / 0.92 | -77.2% | 5.8 / 363.4 | -98.4% |
| `02-sorting-and-order-statistics/02-selection-sort.clj` | 0.15 / 0.44 | -65.9% | 0.15 / 0.88 | -82.9% | 5.7 / 234.9 | -97.6% |
| `02-sorting-and-order-statistics/03-counting-sort.clj` | 0.10 / 0.49 | -78.6% | 0.10 / 0.95 | -89.5% | 5.9 / 370.0 | -98.4% |
| `02-sorting-and-order-statistics/04-merge-sort.clj` | 0.47 / 0.56 | -17.7% | 0.47 / 1.20 | -61.1% | 5.8 / 397.5 | -98.5% |
| `02-sorting-and-order-statistics/05-quickselect.clj` | 0.66 / 0.90 | -26.3% | 0.66 / 1.88 | -64.8% | 4.9 / 521.2 | -99.1% |
| `03-data-structures/01-build-max-heap.clj` | 0.12 / 0.42 | -71.4% | 0.12 / 0.90 | -86.6% | 5.9 / 238.6 | -97.5% |
| `03-data-structures/02-disjoint-set-union.clj` | 0.30 / 0.49 | -38.8% | 0.30 / 0.93 | -67.6% | 5.7 / 231.7 | -97.5% |
| `03-data-structures/03-chained-hash-table.clj` | 0.22 / 0.57 | -61.4% | 0.21 / 1.10 | -81.0% | 5.8 / 367.4 | -98.4% |
| `03-data-structures/04-circular-queue.clj` | 0.11 / 0.54 | -79.6% | 0.10 / 0.98 | -89.3% | 5.8 / 366.9 | -98.4% |
| `03-data-structures/05-binary-search-tree.clj` | 0.30 / 0.45 | -33.3% | 0.30 / 0.92 | -67.4% | 5.8 / 264.0 | -97.8% |
| `04-dynamic-programming-and-greedy/01-rod-cutting.clj` | 0.29 / 0.51 | -43.1% | 0.28 / 0.95 | -70.7% | 5.9 / 262.4 | -97.7% |
| `04-dynamic-programming-and-greedy/02-matrix-chain-order.clj` | 0.37 / 0.55 | -32.7% | 0.36 / 1.02 | -64.9% | 5.7 / 368.6 | -98.5% |
| `04-dynamic-programming-and-greedy/03-longest-common-subsequence.clj` | 1.10 / 0.77 | +42.9% | 1.10 / 1.28 | -14.1% | 5.8 / 467.3 | -98.8% |
| `04-dynamic-programming-and-greedy/04-zero-one-knapsack.clj` | 0.32 / 0.68 | -52.9% | 0.32 / 1.13 | -71.7% | 5.7 / 471.4 | -98.8% |
| `04-dynamic-programming-and-greedy/05-activity-selection.clj` | 0.03 / 0.34 | -91.2% | 0.03 / 0.71 | -95.8% | 1.7 / 114.2 | -98.5% |
| `05-graph-algorithms/01-breadth-first-search.clj` | 0.28 / 0.47 | -41.1% | 0.28 / 0.93 | -69.7% | 5.8 / 287.9 | -98.0% |
| `05-graph-algorithms/02-depth-first-search.clj` | 0.25 / 0.47 | -46.8% | 0.25 / 0.96 | -74.0% | 5.8 / 282.0 | -97.9% |
| `05-graph-algorithms/03-topological-sort.clj` | 0.43 / 0.54 | -20.4% | 0.42 / 1.00 | -57.5% | 5.8 / 364.2 | -98.4% |
| `05-graph-algorithms/04-bellman-ford.clj` | 0.22 / 0.42 | -47.6% | 0.22 / 0.85 | -74.1% | 5.7 / 171.8 | -96.7% |
| `05-graph-algorithms/05-floyd-warshall.clj` | 0.29 / 0.49 | -40.8% | 0.28 / 0.95 | -70.7% | 5.8 / 238.8 | -97.6% |
| `06-number-theory-and-string-matching/01-extended-euclid.clj` | 0.31 / 0.49 | -36.7% | 0.31 / 0.94 | -67.0% | 5.7 / 367.8 | -98.5% |
| `06-number-theory-and-string-matching/02-sieve-of-eratosthenes.clj` | 1.89 / 1.75 | +7.7% | 1.88 / 2.33 | -19.5% | 5.7 / 961.4 | -99.4% |
| `06-number-theory-and-string-matching/03-naive-string-matching.clj` | 0.22 / 0.39 | -42.9% | 0.22 / 0.79 | -72.2% | 1.8 / 119.4 | -98.5% |
| `06-number-theory-and-string-matching/04-rabin-karp.clj` | 0.15 / 0.59 | -74.6% | 0.15 / 1.09 | -86.3% | 1.8 / 366.0 | -99.5% |
| `06-number-theory-and-string-matching/05-knuth-morris-pratt.clj` | 0.07 / 0.39 | -82.1% | 0.07 / 0.80 | -91.2% | 5.8 / 142.9 | -95.9% |

## Per-chapter totals

| Chapter | Native/JVM wall (s) | Native/JVM CPU (s) |
| --- | ---: | ---: |
| 01-foundations-and-divide-conquer | 0.49 / 1.98 | 0.46 / 4.06 |
| 02-sorting-and-order-statistics | 1.60 / 2.89 | 1.58 / 5.82 |
| 03-data-structures | 1.05 / 2.47 | 1.03 / 4.83 |
| 04-dynamic-programming-and-greedy | 2.11 / 2.85 | 2.09 / 5.10 |
| 05-graph-algorithms | 1.47 / 2.39 | 1.46 / 4.69 |
| 06-number-theory-and-string-matching | 2.63 / 3.60 | 2.63 / 5.95 |

## Historical experiments

These separately dated experiments retain their original measurements and inputs.
They were not rerun by this Native/JVM publication.

### Experimento Cranelift `none` contra `speed`

Arquivos:

- [`cranelift-none-control.csv`](cranelift-none-control.csv)
- [`cranelift-speed.csv`](cranelift-speed.csv)

Os dois níveis foram executados pelo mesmo compilador release, na mesma máquina e com a
mesma escala:

```bash
benchmarks/cormen/compare-clojure.sh --scale 25 --opt-level none \
  --csv benchmarks/cormen/results/cranelift-none-control.csv

benchmarks/cormen/compare-clojure.sh --scale 25 --opt-level speed \
  --csv benchmarks/cormen/results/cranelift-speed.csv
```

| Métrica agregada | `none` | `speed` | Razão `none / speed` |
| --- | ---: | ---: | ---: |
| Tempo de parede | 93,08 s | 97,74 s | 0,952× |
| Tempo de CPU | 92,84 s | 97,49 s | 0,952× |

`speed` foi mais rápido em 5 casos e `none` em 25. A mediana da razão
`none / speed` foi 0,944× tanto para parede quanto para CPU, isto é, a configuração
`speed` apresentou regressão mediana de aproximadamente 5,9%.

A inspeção do KMP mostrou um efeito coerente com pressão de registradores: o frame de
`kmp-count` passou de 96 para 1.312 bytes e o símbolo cresceu de 5.024 para 7.208 bytes
(aproximadamente 44%). O assembly contém spills adicionais. Por isso, o gate rejeita
`speed` como padrão neste estágio; o nível continua disponível de forma explícita para
investigar e corrigir o IR do frontend.

### Validação do fast path de multiplicação

Comparação do baseline `18f58cc` com o commit candidato
`ADR-0006: fast path de fixnum para *`, ambos construídos em release e executados com
`--scale 25 --opt-level none`:

- [`mul-fastpath-before.csv`](mul-fastpath-before.csv)
- [`mul-fastpath-after.csv`](mul-fastpath-after.csv)

| Métrica | Antes | Depois | Variação |
| --- | ---: | ---: | ---: |
| Tempo de parede acumulado | 91,01 s | 91,93 s | +1,01% |
| Tempo de CPU acumulado | 90,78 s | 91,64 s | +0,95% |
| Compilação acumulada | 2.638 ms | 2.659 ms | +0,80% |

O resultado global ficou ligeiramente mais lento: 13 casos melhoraram, 15 pioraram e 2
empataram. A mediana por caso variou +0,37% em parede e 0,00% em CPU, portanto o delta
agregado de 1% deve ser tratado como pequeno e sujeito a ruído. O caso diretamente
favorável mais claro foi `binary-exponentiation`, de 0,20 s para 0,17 s (-15%).

Somando as duas suítes, o tempo de parede passou de 113,58 s para 114,43 s (+0,75%) e o
tempo de CPU de 113,15 s para 113,86 s (+0,63%). O fast path ajuda cargas concentradas
em multiplicação, mas não produziu ganho global mensurável nesta rodada.
