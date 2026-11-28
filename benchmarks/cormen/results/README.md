# Cormen/CLRS: Native × Clojure/JVM

[Benchmark catalog](../../README.md) · [Suite guide](../README.md) ·
[CSV](extreme.csv) · [Measurement provenance](../../results/native-jvm-metadata.json)

Measured on **2026-11-28**, compiler
[`73f6dd4`](https://github.com/EwertonDCSilv/clojure-compiler/commit/73f6dd4c485f204a7d9ad18324b5f07787e4d89a).
The official publication command was:

```bash
CARGO_NET_OFFLINE=true make benchmark-page-refresh
```

Ten complete rounds compare all 98 workloads: 30 belong to this suite.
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

- **30/30** workloads: OK, matching Native/JVM checksums in all ten rounds.
- Wall time totals: Native **23.41 s**, JVM **17.32 s**.
- CPU totals: Native **23.19 s**, JVM **32.64 s**.
- Median per-case RSS: Native **13.4 MiB**, JVM **271.4 MiB**.
- Native uses less wall time in **18** cases, less CPU in
  **24**, and less RSS in **30**.
- Median ratios JVM/Native: wall **1.186×**,
  CPU **2.406×**, RSS **26.168×**.
- Compilation totals: Native **45026 ms**, JVM AOT
  **15831 ms**.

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
| `01-foundations-and-divide-conquer/01-binary-exponentiation.clj` | 0.03 / 0.39 | -92.2% | 0.03 / 0.83 | -96.4% | 1.5 / 142.9 | -98.9% |
| `01-foundations-and-divide-conquer/02-horner-polynomial.clj` | 0.04 / 0.40 | -89.9% | 0.04 / 0.82 | -95.2% | 1.7 / 160.4 | -99.0% |
| `01-foundations-and-divide-conquer/03-prefix-range-sums.clj` | 0.04 / 0.43 | -90.8% | 0.04 / 0.89 | -95.5% | 11.8 / 233.3 | -94.9% |
| `01-foundations-and-divide-conquer/04-iterative-binary-search.clj` | 0.10 / 0.41 | -75.6% | 0.10 / 0.85 | -88.2% | 1.6 / 120.9 | -98.7% |
| `01-foundations-and-divide-conquer/05-maximum-subarray-divide.clj` | 0.90 / 0.49 | +83.7% | 0.89 / 0.97 | -8.7% | 5.3 / 197.3 | -97.3% |
| `02-sorting-and-order-statistics/01-insertion-sort.clj` | 0.45 / 0.54 | -15.9% | 0.44 / 1.00 | -56.2% | 18.4 / 366.0 | -95.0% |
| `02-sorting-and-order-statistics/02-selection-sort.clj` | 0.27 / 0.47 | -43.2% | 0.27 / 0.93 | -71.4% | 18.3 / 230.7 | -92.1% |
| `02-sorting-and-order-statistics/03-counting-sort.clj` | 0.15 / 0.53 | -70.8% | 0.14 / 0.98 | -85.2% | 14.6 / 362.8 | -96.0% |
| `02-sorting-and-order-statistics/04-merge-sort.clj` | 0.78 / 0.61 | +27.0% | 0.76 / 1.27 | -40.2% | 16.1 / 396.7 | -95.9% |
| `02-sorting-and-order-statistics/05-quickselect.clj` | 0.84 / 0.94 | -10.6% | 0.83 / 2.02 | -59.0% | 4.8 / 526.0 | -99.1% |
| `03-data-structures/01-build-max-heap.clj` | 0.21 / 0.46 | -52.7% | 0.21 / 0.95 | -77.9% | 18.4 / 233.1 | -92.1% |
| `03-data-structures/02-disjoint-set-union.clj` | 0.47 / 0.53 | -10.4% | 0.47 / 1.01 | -53.5% | 13.6 / 232.0 | -94.1% |
| `03-data-structures/03-chained-hash-table.clj` | 0.39 / 0.61 | -36.1% | 0.39 / 1.17 | -67.1% | 13.0 / 364.4 | -96.4% |
| `03-data-structures/04-circular-queue.clj` | 0.13 / 0.57 | -77.2% | 0.12 / 1.03 | -88.4% | 13.2 / 363.5 | -96.4% |
| `03-data-structures/05-binary-search-tree.clj` | 1.90 / 0.48 | +295.8% | 1.90 / 0.97 | +95.4% | 19.5 / 260.9 | -92.5% |
| `04-dynamic-programming-and-greedy/01-rod-cutting.clj` | 1.31 / 0.55 | +138.2% | 1.31 / 1.00 | +30.3% | 7.5 / 257.0 | -97.1% |
| `04-dynamic-programming-and-greedy/02-matrix-chain-order.clj` | 0.93 / 0.60 | +54.2% | 0.92 / 1.10 | -16.4% | 12.9 / 367.1 | -96.5% |
| `04-dynamic-programming-and-greedy/03-longest-common-subsequence.clj` | 2.62 / 0.82 | +218.2% | 2.62 / 1.39 | +88.5% | 15.0 / 472.4 | -96.8% |
| `04-dynamic-programming-and-greedy/04-zero-one-knapsack.clj` | 1.11 / 0.71 | +55.2% | 1.10 / 1.23 | -9.8% | 5.6 / 474.9 | -98.8% |
| `04-dynamic-programming-and-greedy/05-activity-selection.clj` | 0.04 / 0.36 | -88.9% | 0.03 / 0.77 | -96.1% | 1.8 / 114.4 | -98.5% |
| `05-graph-algorithms/01-breadth-first-search.clj` | 0.91 / 0.52 | +74.0% | 0.90 / 1.02 | -12.7% | 19.4 / 287.8 | -93.3% |
| `05-graph-algorithms/02-depth-first-search.clj` | 0.66 / 0.49 | +33.3% | 0.65 / 1.02 | -36.8% | 19.6 / 281.9 | -93.0% |
| `05-graph-algorithms/03-topological-sort.clj` | 1.42 / 0.58 | +142.7% | 1.40 / 1.10 | +26.7% | 18.9 / 367.4 | -94.9% |
| `05-graph-algorithms/04-bellman-ford.clj` | 0.34 / 0.45 | -25.6% | 0.33 / 0.92 | -64.5% | 14.9 / 171.8 | -91.3% |
| `05-graph-algorithms/05-floyd-warshall.clj` | 0.44 / 0.52 | -15.4% | 0.43 / 1.02 | -57.8% | 14.8 / 232.7 | -93.7% |
| `06-number-theory-and-string-matching/01-extended-euclid.clj` | 2.42 / 0.53 | +355.7% | 2.40 / 1.00 | +140.0% | 19.5 / 363.0 | -94.6% |
| `06-number-theory-and-string-matching/02-sieve-of-eratosthenes.clj` | 3.98 / 1.87 | +112.8% | 3.96 / 2.53 | +56.5% | 21.5 / 912.0 | -97.6% |
| `06-number-theory-and-string-matching/03-naive-string-matching.clj` | 0.27 / 0.41 | -34.1% | 0.27 / 0.84 | -68.0% | 1.6 / 117.4 | -98.6% |
| `06-number-theory-and-string-matching/04-rabin-karp.clj` | 0.16 / 0.63 | -74.6% | 0.16 / 1.14 | -86.0% | 1.5 / 366.8 | -99.6% |
| `06-number-theory-and-string-matching/05-knuth-morris-pratt.clj` | 0.10 / 0.41 | -75.6% | 0.10 / 0.84 | -88.1% | 11.9 / 146.9 | -91.9% |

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
