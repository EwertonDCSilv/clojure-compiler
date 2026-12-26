# rewrite-clj: Native × JVM × bb

- revisão: 0ee5f5e5
- rewrite-clj: d6346fb2f9731757128938a6f168b28c8b98cc9b
- limites: memória 4G, 300 s por processo; nativo em taskset -c 11
- JVM: openjdk version "21.0.9" 2025-10-21
- bb: babashka v1.13.231

- native: 24 de 24 iguais à referência; soma 21582 ms
- jvm: 24 de 24 iguais à referência; soma 42388 ms
- bb: 24 de 24 iguais à referência; soma 4537 ms
- Pior caso nativo: `extreme-wide-vector-100k`, 9623 ms

| Caso | Nativo | ms | Instr. (bi) | RSS (MiB) | JVM | ms | bb | ms | Nativo/JVM | Nativo/bb |
| --- | --- | ---: | ---: | ---: | --- | ---: | --- | ---: | ---: | ---: |
| `random-extreme-3` | igual | 34.5 | 0.43 | 11 | igual | 1551.2 | igual | 54.3 | 2.2% | 63.5% |
| `random-extreme-99` | igual | 34.6 | 0.42 | 12 | igual | 1706.3 | igual | 51.6 | 2.0% | 67.1% |
| `random-extreme-31337` | igual | 48.1 | 0.61 | 11 | igual | 1601.2 | igual | 58.2 | 3.0% | 82.6% |
| `extreme-deep-list-1000` | igual | 39.9 | 0.50 | 15 | igual | 1610.6 | igual | 47.2 | 2.5% | 84.5% |
| `extreme-deep-list-5000` | igual | 319.6 | 4.13 | 48 | igual | 1782.1 | igual | 177.5 | 17.9% | 180.1% |
| `extreme-deep-vector-10000` | igual | 838.6 | 11.29 | 91 | igual | 2099.9 | igual | 552.8 | 39.9% | 151.7% |
| `extreme-deep-mixed-2000` | igual | 81.5 | 1.15 | 20 | igual | 1654.5 | igual | 71.0 | 4.9% | 114.8% |
| `extreme-wide-vector-100k` | igual | 9623.4 | 85.18 | 272 | igual | 2343.7 | igual | 1134.2 | 410.6% | 848.5% |
| `extreme-huge-map-20k` | igual | 3215.8 | 31.91 | 186 | igual | 2160.5 | igual | 531.6 | 148.8% | 604.9% |
| `extreme-long-string-1m` | igual | 1200.3 | 23.14 | 81 | igual | 1864.1 | igual | 284.1 | 64.4% | 422.5% |
| `extreme-long-tokens` | igual | 377.1 | 6.87 | 16 | igual | 1684.0 | igual | 111.9 | 22.4% | 337.0% |
| `extreme-many-comments-10k` | igual | 425.9 | 6.52 | 19 | igual | 1700.1 | igual | 92.3 | 25.1% | 461.4% |
| `extreme-unicode` | igual | 4.6 | 0.01 | 6 | igual | 1543.0 | igual | 34.2 | 0.3% | 13.5% |
| `extreme-line-endings` | igual | 4.8 | 0.01 | 6 | igual | 1593.4 | igual | 30.2 | 0.3% | 15.9% |
| `extreme-numbers` | igual | 5.0 | 0.02 | 7 | igual | 1572.1 | igual | 29.8 | 0.3% | 16.8% |
| `extreme-chars-strings` | igual | 3.8 | 0.01 | 6 | igual | 1685.6 | igual | 29.3 | 0.2% | 13.0% |
| `extreme-reader-chains` | igual | 87.1 | 1.26 | 13 | igual | 1683.4 | igual | 68.2 | 5.2% | 127.7% |
| `extreme-macro-syntax` | igual | 7.1 | 0.04 | 8 | igual | 1672.5 | igual | 36.6 | 0.4% | 19.4% |
| `extreme-malformed` | igual | 4.3 | 0.01 | 7 | igual | 1574.2 | igual | 32.2 | 0.3% | 13.4% |
| `extreme-empty-inputs` | igual | 3.4 | 0.00 | 5 | igual | 1611.0 | igual | 36.3 | 0.2% | 9.4% |
| `extreme-long-line-positions` | igual | 2347.1 | 19.74 | 268 | igual | 2093.9 | igual | 464.4 | 112.1% | 505.4% |
| `extreme-many-edits` | igual | 335.2 | 4.27 | 33 | igual | 1743.4 | igual | 121.5 | 19.2% | 275.9% |
| `extreme-paredit-deep-300` | igual | 20.3 | 0.24 | 11 | igual | 1708.2 | igual | 36.5 | 1.2% | 55.6% |
| `extreme-big-walk-60k` | igual | 2520.5 | 21.25 | 224 | igual | 2149.3 | igual | 451.1 | 117.3% | 558.7% |
