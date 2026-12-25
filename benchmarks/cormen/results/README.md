# Cormen/CLRS: Native × Clojure/JVM

[Benchmark catalog](../../README.md) · [Suite guide](../README.md) ·
[CSV](extreme.csv) · [Measurement provenance](../../results/native-jvm-metadata.json)

Measured on **2026-12-25**, compiler
[`12dc182`](https://github.com/EwertonDCSilv/clojure-compiler/commit/12dc18260369f6bf1682c1173e9e51a7c0d862b7).
The official publication command was:

```bash
make pre-release-check
```

Ten complete rounds compare all 98 workloads: 30 belong to this suite.
The workflow validates case identity, scale 25, Clojure 1.12.5, statuses and
checksums across every round before publishing per-case medians. It regenerates
`docs/assets/benchmarks/data.js` and invokes `make benchmarks-charts` for all 18 SVGs.
Raw CSVs remain in `target/pre-release-1376c/`; the provenance file records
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
- Wall time totals: Native **6.75 s**, JVM **16.20 s**.
- CPU totals: Native **6.67 s**, JVM **30.45 s**.
- Median per-case RSS: Native **5.0 MiB**, JVM **273.0 MiB**.
- Native uses less wall time in **30** cases, less CPU in
  **30**, and less RSS in **30**.
- Median ratios JVM/Native: wall **2.679×**,
  CPU **4.912×**, RSS **65.730×**.
- Compilation totals: Native **4991 ms**, JVM AOT
  **14320 ms**.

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
| `01-foundations-and-divide-conquer/01-binary-exponentiation.clj` | 0.02 / 0.36 | -94.4% | 0.02 / 0.77 | -97.4% | 2.0 / 140.6 | -98.6% |
| `01-foundations-and-divide-conquer/02-horner-polynomial.clj` | 0.04 / 0.37 | -89.2% | 0.04 / 0.77 | -94.8% | 2.0 / 167.1 | -98.8% |
| `01-foundations-and-divide-conquer/03-prefix-range-sums.clj` | 0.03 / 0.41 | -92.8% | 0.03 / 0.82 | -96.4% | 5.0 / 231.3 | -97.8% |
| `01-foundations-and-divide-conquer/04-iterative-binary-search.clj` | 0.08 / 0.38 | -78.9% | 0.08 / 0.80 | -89.9% | 2.0 / 120.3 | -98.3% |
| `01-foundations-and-divide-conquer/05-maximum-subarray-divide.clj` | 0.29 / 0.46 | -37.0% | 0.28 / 0.92 | -68.9% | 5.0 / 197.5 | -97.5% |
| `02-sorting-and-order-statistics/01-insertion-sort.clj` | 0.17 / 0.50 | -66.0% | 0.17 / 0.92 | -81.5% | 5.0 / 363.4 | -98.6% |
| `02-sorting-and-order-statistics/02-selection-sort.clj` | 0.13 / 0.44 | -70.5% | 0.12 / 0.88 | -86.3% | 5.0 / 234.9 | -97.9% |
| `02-sorting-and-order-statistics/03-counting-sort.clj` | 0.09 / 0.49 | -81.6% | 0.09 / 0.95 | -91.1% | 5.0 / 370.0 | -98.7% |
| `02-sorting-and-order-statistics/04-merge-sort.clj` | 0.26 / 0.56 | -54.0% | 0.26 / 1.20 | -78.7% | 5.0 / 397.5 | -98.7% |
| `02-sorting-and-order-statistics/05-quickselect.clj` | 0.47 / 0.90 | -47.5% | 0.47 / 1.88 | -74.9% | 5.0 / 521.2 | -99.0% |
| `03-data-structures/01-build-max-heap.clj` | 0.10 / 0.42 | -76.2% | 0.10 / 0.90 | -88.8% | 5.0 / 238.6 | -97.9% |
| `03-data-structures/02-disjoint-set-union.clj` | 0.26 / 0.49 | -46.9% | 0.26 / 0.93 | -71.9% | 5.0 / 231.7 | -97.8% |
| `03-data-structures/03-chained-hash-table.clj` | 0.16 / 0.57 | -71.9% | 0.16 / 1.10 | -85.5% | 5.0 / 367.4 | -98.6% |
| `03-data-structures/04-circular-queue.clj` | 0.10 / 0.54 | -81.5% | 0.10 / 0.98 | -89.8% | 5.0 / 366.9 | -98.6% |
| `03-data-structures/05-binary-search-tree.clj` | 0.20 / 0.45 | -55.6% | 0.20 / 0.92 | -78.3% | 5.1 / 264.0 | -98.1% |
| `04-dynamic-programming-and-greedy/01-rod-cutting.clj` | 0.26 / 0.51 | -49.0% | 0.25 / 0.95 | -73.8% | 5.0 / 262.4 | -98.1% |
| `04-dynamic-programming-and-greedy/02-matrix-chain-order.clj` | 0.29 / 0.55 | -47.3% | 0.28 / 1.02 | -72.7% | 5.0 / 368.6 | -98.6% |
| `04-dynamic-programming-and-greedy/03-longest-common-subsequence.clj` | 0.70 / 0.77 | -9.1% | 0.69 / 1.28 | -46.1% | 5.1 / 467.3 | -98.9% |
| `04-dynamic-programming-and-greedy/04-zero-one-knapsack.clj` | 0.25 / 0.68 | -63.2% | 0.25 / 1.13 | -77.9% | 5.0 / 471.4 | -98.9% |
| `04-dynamic-programming-and-greedy/05-activity-selection.clj` | 0.03 / 0.34 | -91.2% | 0.03 / 0.71 | -95.8% | 2.0 / 114.2 | -98.3% |
| `05-graph-algorithms/01-breadth-first-search.clj` | 0.18 / 0.47 | -62.1% | 0.18 / 0.93 | -80.5% | 5.0 / 287.9 | -98.3% |
| `05-graph-algorithms/02-depth-first-search.clj` | 0.16 / 0.47 | -66.0% | 0.16 / 0.96 | -83.3% | 5.1 / 282.0 | -98.2% |
| `05-graph-algorithms/03-topological-sort.clj` | 0.27 / 0.54 | -50.9% | 0.26 / 1.00 | -74.0% | 5.0 / 364.2 | -98.6% |
| `05-graph-algorithms/04-bellman-ford.clj` | 0.21 / 0.42 | -50.0% | 0.21 / 0.85 | -75.3% | 5.0 / 171.8 | -97.1% |
| `05-graph-algorithms/05-floyd-warshall.clj` | 0.27 / 0.49 | -44.9% | 0.26 / 0.95 | -72.8% | 5.0 / 238.8 | -97.9% |
| `06-number-theory-and-string-matching/01-extended-euclid.clj` | 0.23 / 0.49 | -53.1% | 0.22 / 0.94 | -76.6% | 5.0 / 367.8 | -98.6% |
| `06-number-theory-and-string-matching/02-sieve-of-eratosthenes.clj` | 1.07 / 1.75 | -38.9% | 1.07 / 2.33 | -54.2% | 5.0 / 961.4 | -99.5% |
| `06-number-theory-and-string-matching/03-naive-string-matching.clj` | 0.21 / 0.39 | -45.5% | 0.21 / 0.79 | -73.4% | 2.0 / 119.4 | -98.4% |
| `06-number-theory-and-string-matching/04-rabin-karp.clj` | 0.15 / 0.59 | -74.6% | 0.15 / 1.09 | -86.3% | 2.0 / 366.0 | -99.5% |
| `06-number-theory-and-string-matching/05-knuth-morris-pratt.clj` | 0.07 / 0.39 | -82.1% | 0.07 / 0.80 | -91.2% | 5.0 / 142.9 | -96.5% |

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
