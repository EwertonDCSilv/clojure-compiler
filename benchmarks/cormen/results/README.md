# Cormen/CLRS: Native × Clojure/JVM

[Benchmark catalog](../../README.md) · [Suite guide](../README.md) ·
[CSV](extreme.csv) · [Measurement provenance](../../results/native-jvm-metadata.json)

Measured on **2026-12-08**, compiler
[`e8f104c`](https://github.com/EwertonDCSilv/clojure-compiler/commit/e8f104ca0921b2c6dc001f07f98d85ea8916a5b2).
The official publication command was:

```bash
make benchmark-page-refresh
```

Ten complete rounds compare all 98 workloads: 30 belong to this suite.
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

- **30/30** workloads: OK, matching Native/JVM checksums in all ten rounds.
- Wall time totals: Native **11.42 s**, JVM **16.64 s**.
- CPU totals: Native **11.34 s**, JVM **31.25 s**.
- Median per-case RSS: Native **5.7 MiB**, JVM **271.0 MiB**.
- Native uses less wall time in **26** cases, less CPU in
  **30**, and less RSS in **30**.
- Median ratios JVM/Native: wall **1.811×**,
  CPU **3.494×**, RSS **63.008×**.
- Compilation totals: Native **72678 ms**, JVM AOT
  **14755 ms**.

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
| `01-foundations-and-divide-conquer/01-binary-exponentiation.clj` | 0.03 / 0.38 | -92.1% | 0.03 / 0.78 | -96.1% | 1.9 / 139.0 | -98.6% |
| `01-foundations-and-divide-conquer/02-horner-polynomial.clj` | 0.04 / 0.38 | -89.3% | 0.04 / 0.79 | -94.9% | 1.9 / 165.8 | -98.9% |
| `01-foundations-and-divide-conquer/03-prefix-range-sums.clj` | 0.04 / 0.42 | -90.5% | 0.04 / 0.87 | -95.4% | 5.7 / 236.6 | -97.6% |
| `01-foundations-and-divide-conquer/04-iterative-binary-search.clj` | 0.10 / 0.39 | -75.6% | 0.09 / 0.81 | -89.0% | 1.9 / 121.2 | -98.5% |
| `01-foundations-and-divide-conquer/05-maximum-subarray-divide.clj` | 0.33 / 0.46 | -28.3% | 0.32 / 0.93 | -65.6% | 5.6 / 197.2 | -97.2% |
| `02-sorting-and-order-statistics/01-insertion-sort.clj` | 0.22 / 0.53 | -58.1% | 0.22 / 0.96 | -77.2% | 5.7 / 366.4 | -98.4% |
| `02-sorting-and-order-statistics/02-selection-sort.clj` | 0.15 / 0.46 | -67.4% | 0.15 / 0.90 | -83.3% | 5.7 / 230.4 | -97.5% |
| `02-sorting-and-order-statistics/03-counting-sort.clj` | 0.11 / 0.52 | -78.6% | 0.11 / 0.98 | -88.8% | 5.8 / 370.8 | -98.4% |
| `02-sorting-and-order-statistics/04-merge-sort.clj` | 0.47 / 0.58 | -19.0% | 0.47 / 1.23 | -62.2% | 5.9 / 397.0 | -98.5% |
| `02-sorting-and-order-statistics/05-quickselect.clj` | 0.66 / 0.90 | -26.3% | 0.66 / 1.83 | -64.0% | 5.1 / 524.9 | -99.0% |
| `03-data-structures/01-build-max-heap.clj` | 0.13 / 0.43 | -70.1% | 0.12 / 0.89 | -86.5% | 5.7 / 233.4 | -97.5% |
| `03-data-structures/02-disjoint-set-union.clj` | 0.39 / 0.50 | -22.0% | 0.39 / 0.97 | -60.0% | 5.7 / 238.5 | -97.6% |
| `03-data-structures/03-chained-hash-table.clj` | 0.28 / 0.58 | -51.7% | 0.28 / 1.14 | -75.4% | 5.9 / 371.8 | -98.4% |
| `03-data-structures/04-circular-queue.clj` | 0.11 / 0.56 | -80.4% | 0.11 / 0.99 | -88.9% | 5.8 / 365.0 | -98.4% |
| `03-data-structures/05-binary-search-tree.clj` | 0.87 / 0.46 | +89.1% | 0.87 / 0.92 | -5.4% | 5.8 / 258.6 | -97.7% |
| `04-dynamic-programming-and-greedy/01-rod-cutting.clj` | 0.30 / 0.53 | -42.9% | 0.30 / 0.95 | -68.6% | 5.8 / 255.2 | -97.7% |
| `04-dynamic-programming-and-greedy/02-matrix-chain-order.clj` | 0.41 / 0.57 | -28.1% | 0.41 / 1.05 | -61.0% | 5.7 / 366.9 | -98.4% |
| `04-dynamic-programming-and-greedy/03-longest-common-subsequence.clj` | 1.24 / 0.81 | +52.5% | 1.23 / 1.34 | -8.6% | 5.8 / 464.9 | -98.8% |
| `04-dynamic-programming-and-greedy/04-zero-one-knapsack.clj` | 0.32 / 0.70 | -54.3% | 0.32 / 1.18 | -72.9% | 5.7 / 466.8 | -98.8% |
| `04-dynamic-programming-and-greedy/05-activity-selection.clj` | 0.03 / 0.34 | -91.2% | 0.03 / 0.73 | -95.9% | 1.9 / 113.2 | -98.3% |
| `05-graph-algorithms/01-breadth-first-search.clj` | 0.41 / 0.49 | -16.3% | 0.40 / 0.96 | -58.5% | 5.9 / 294.0 | -98.0% |
| `05-graph-algorithms/02-depth-first-search.clj` | 0.40 / 0.48 | -16.7% | 0.40 / 0.99 | -60.1% | 5.9 / 283.5 | -97.9% |
| `05-graph-algorithms/03-topological-sort.clj` | 0.54 / 0.56 | -3.6% | 0.54 / 1.05 | -49.0% | 5.9 / 367.7 | -98.4% |
| `05-graph-algorithms/04-bellman-ford.clj` | 0.23 / 0.44 | -46.6% | 0.23 / 0.88 | -73.9% | 5.8 / 177.2 | -96.7% |
| `05-graph-algorithms/05-floyd-warshall.clj` | 0.31 / 0.48 | -36.1% | 0.31 / 0.98 | -68.4% | 5.9 / 235.4 | -97.5% |
| `06-number-theory-and-string-matching/01-extended-euclid.clj` | 0.86 / 0.51 | +71.3% | 0.86 / 0.96 | -10.9% | 5.7 / 369.2 | -98.4% |
| `06-number-theory-and-string-matching/02-sieve-of-eratosthenes.clj` | 1.94 / 1.81 | +7.2% | 1.93 / 2.43 | -20.6% | 5.8 / 898.7 | -99.4% |
| `06-number-theory-and-string-matching/03-naive-string-matching.clj` | 0.25 / 0.40 | -36.7% | 0.25 / 0.82 | -69.7% | 1.9 / 118.2 | -98.4% |
| `06-number-theory-and-string-matching/04-rabin-karp.clj` | 0.16 / 0.61 | -73.8% | 0.15 / 1.11 | -86.0% | 1.9 / 364.3 | -99.5% |
| `06-number-theory-and-string-matching/05-knuth-morris-pratt.clj` | 0.09 / 0.39 | -76.9% | 0.09 / 0.80 | -88.8% | 5.8 / 142.6 | -95.9% |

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
