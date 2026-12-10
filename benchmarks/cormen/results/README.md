# Cormen/CLRS: Native × Clojure/JVM

[Benchmark catalog](../../README.md) · [Suite guide](../README.md) ·
[CSV](extreme.csv) · [Measurement provenance](../../results/native-jvm-metadata.json)

Measured on **2026-12-10**, compiler
[`39c981e`](https://github.com/EwertonDCSilv/clojure-compiler/commit/39c981eb7ddc46ca75fd955009388e9873b50d39).
The official publication command was:

```bash
make pre-release-check
```

Ten complete rounds compare all 98 workloads: 30 belong to this suite.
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

- **30/30** workloads: OK, matching Native/JVM checksums in all ten rounds.
- Wall time totals: Native **11.25 s**, JVM **16.35 s**.
- CPU totals: Native **11.18 s**, JVM **30.97 s**.
- Median per-case RSS: Native **5.7 MiB**, JVM **270.5 MiB**.
- Native uses less wall time in **26** cases, less CPU in
  **30**, and less RSS in **30**.
- Median ratios JVM/Native: wall **1.883×**,
  CPU **3.552×**, RSS **63.465×**.
- Compilation totals: Native **72610 ms**, JVM AOT
  **14660 ms**.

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
| `01-foundations-and-divide-conquer/01-binary-exponentiation.clj` | 0.03 / 0.36 | -91.8% | 0.03 / 0.78 | -96.1% | 1.9 / 143.7 | -98.7% |
| `01-foundations-and-divide-conquer/02-horner-polynomial.clj` | 0.04 / 0.37 | -89.2% | 0.04 / 0.76 | -94.7% | 1.9 / 161.4 | -98.9% |
| `01-foundations-and-divide-conquer/03-prefix-range-sums.clj` | 0.04 / 0.42 | -90.5% | 0.03 / 0.85 | -96.5% | 5.8 / 238.1 | -97.6% |
| `01-foundations-and-divide-conquer/04-iterative-binary-search.clj` | 0.10 / 0.39 | -75.6% | 0.09 / 0.81 | -88.9% | 1.8 / 120.6 | -98.5% |
| `01-foundations-and-divide-conquer/05-maximum-subarray-divide.clj` | 0.30 / 0.46 | -33.0% | 0.30 / 0.93 | -67.2% | 4.8 / 197.3 | -97.6% |
| `02-sorting-and-order-statistics/01-insertion-sort.clj` | 0.22 / 0.51 | -56.9% | 0.22 / 0.97 | -77.4% | 5.7 / 367.4 | -98.4% |
| `02-sorting-and-order-statistics/02-selection-sort.clj` | 0.15 / 0.44 | -65.9% | 0.15 / 0.89 | -83.1% | 5.7 / 238.6 | -97.6% |
| `02-sorting-and-order-statistics/03-counting-sort.clj` | 0.11 / 0.50 | -78.0% | 0.11 / 0.94 | -88.4% | 5.8 / 365.7 | -98.4% |
| `02-sorting-and-order-statistics/04-merge-sort.clj` | 0.47 / 0.57 | -18.4% | 0.46 / 1.21 | -62.0% | 5.8 / 396.8 | -98.5% |
| `02-sorting-and-order-statistics/05-quickselect.clj` | 0.66 / 0.86 | -23.7% | 0.66 / 1.82 | -63.8% | 5.0 / 525.3 | -99.0% |
| `03-data-structures/01-build-max-heap.clj` | 0.12 / 0.42 | -71.4% | 0.12 / 0.89 | -86.5% | 5.8 / 233.6 | -97.5% |
| `03-data-structures/02-disjoint-set-union.clj` | 0.35 / 0.51 | -29.7% | 0.35 / 0.97 | -64.1% | 5.7 / 234.6 | -97.6% |
| `03-data-structures/03-chained-hash-table.clj` | 0.28 / 0.58 | -51.7% | 0.28 / 1.12 | -75.1% | 5.8 / 371.1 | -98.4% |
| `03-data-structures/04-circular-queue.clj` | 0.11 / 0.54 | -79.4% | 0.11 / 0.97 | -88.7% | 5.7 / 363.9 | -98.4% |
| `03-data-structures/05-binary-search-tree.clj` | 0.87 / 0.45 | +93.3% | 0.86 / 0.90 | -4.4% | 5.8 / 259.5 | -97.8% |
| `04-dynamic-programming-and-greedy/01-rod-cutting.clj` | 0.29 / 0.53 | -44.8% | 0.29 / 0.99 | -70.7% | 5.7 / 259.7 | -97.8% |
| `04-dynamic-programming-and-greedy/02-matrix-chain-order.clj` | 0.41 / 0.55 | -25.5% | 0.40 / 1.06 | -62.3% | 5.8 / 371.3 | -98.4% |
| `04-dynamic-programming-and-greedy/03-longest-common-subsequence.clj` | 1.22 / 0.78 | +56.4% | 1.22 / 1.31 | -6.9% | 5.8 / 469.0 | -98.8% |
| `04-dynamic-programming-and-greedy/04-zero-one-knapsack.clj` | 0.32 / 0.68 | -52.6% | 0.32 / 1.16 | -72.8% | 5.7 / 472.0 | -98.8% |
| `04-dynamic-programming-and-greedy/05-activity-selection.clj` | 0.03 / 0.35 | -91.4% | 0.03 / 0.75 | -96.0% | 1.8 / 114.9 | -98.4% |
| `05-graph-algorithms/01-breadth-first-search.clj` | 0.40 / 0.49 | -19.2% | 0.40 / 0.96 | -58.5% | 5.8 / 287.8 | -98.0% |
| `05-graph-algorithms/02-depth-first-search.clj` | 0.40 / 0.47 | -16.8% | 0.39 / 0.98 | -60.2% | 5.8 / 281.4 | -97.9% |
| `05-graph-algorithms/03-topological-sort.clj` | 0.53 / 0.55 | -2.8% | 0.53 / 1.04 | -49.3% | 5.9 / 364.2 | -98.4% |
| `05-graph-algorithms/04-bellman-ford.clj` | 0.23 / 0.44 | -48.9% | 0.23 / 0.87 | -74.1% | 5.8 / 173.0 | -96.6% |
| `05-graph-algorithms/05-floyd-warshall.clj` | 0.29 / 0.49 | -40.8% | 0.28 / 0.97 | -70.8% | 5.7 / 237.8 | -97.6% |
| `06-number-theory-and-string-matching/01-extended-euclid.clj` | 0.87 / 0.50 | +74.0% | 0.87 / 0.94 | -7.0% | 5.7 / 364.7 | -98.4% |
| `06-number-theory-and-string-matching/02-sieve-of-eratosthenes.clj` | 1.93 / 1.78 | +8.1% | 1.92 / 2.38 | -19.3% | 5.7 / 931.9 | -99.4% |
| `06-number-theory-and-string-matching/03-naive-string-matching.clj` | 0.25 / 0.38 | -34.2% | 0.25 / 0.81 | -69.1% | 1.8 / 120.9 | -98.5% |
| `06-number-theory-and-string-matching/04-rabin-karp.clj` | 0.15 / 0.60 | -74.4% | 0.15 / 1.10 | -86.4% | 1.8 / 363.8 | -99.5% |
| `06-number-theory-and-string-matching/05-knuth-morris-pratt.clj` | 0.09 / 0.39 | -76.6% | 0.09 / 0.81 | -88.8% | 5.9 / 147.3 | -96.0% |

## Per-chapter totals

| Chapter | Native/JVM wall (s) | Native/JVM CPU (s) |
| --- | ---: | ---: |
| 01-foundations-and-divide-conquer | 1.11 / 2.12 | 1.10 / 4.37 |
| 02-sorting-and-order-statistics | 2.49 / 3.09 | 2.44 / 6.20 |
| 03-data-structures | 3.11 / 2.64 | 3.08 / 5.14 |
| 04-dynamic-programming-and-greedy | 6.01 / 3.05 | 5.98 / 5.48 |
| 05-graph-algorithms | 3.76 / 2.57 | 3.70 / 5.08 |
| 06-number-theory-and-string-matching | 6.92 / 3.85 | 6.89 / 6.36 |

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
