# rewrite-clj A/B: **Aceito**

- controle: target/release/clojure-native
- candidato: target/release/clojure-native
- revisão: 0ee5f5e5
- CPU: taskset -c 11; pares=7; limites=memória 4G, 300 s

Razão candidato/controle por pares alternados: mediana e [mínimo, máximo]. Uma
regressão em instruções bloqueia; o tempo só informa (D15).

| Programa | Instruções | Intervalo | Tempo | Intervalo | Veredito |
| --- | ---: | --- | ---: | --- | --- |
| `random-extreme-3` | 1.000× | [1.000, 1.000] | 0.994× | [0.946, 1.020] | ok |
| `random-extreme-99` | 1.000× | [1.000, 1.000] | 0.997× | [0.989, 1.010] | ok |
| `random-extreme-31337` | 1.000× | [1.000, 1.000] | 1.000× | [0.948, 1.013] | ok |
| `extreme-deep-list-1000` | 1.000× | [1.000, 1.000] | 0.999× | [0.989, 1.078] | ok |
| `extreme-deep-list-5000` | 1.000× | [1.000, 1.000] | 1.003× | [0.970, 1.038] | ok |
| `extreme-deep-vector-10000` | 1.000× | [1.000, 1.000] | 0.999× | [0.925, 1.091] | ok |
| `extreme-deep-mixed-2000` | 1.000× | [1.000, 1.000] | 1.000× | [0.976, 1.037] | ok |
| `extreme-wide-vector-100k` | 1.000× | [1.000, 1.000] | 1.006× | [0.986, 1.015] | ok |
| `extreme-huge-map-20k` | 1.000× | [1.000, 1.000] | 0.984× | [0.976, 1.009] | ok |
| `extreme-long-string-1m` | 1.000× | [1.000, 1.000] | 0.967× | [0.941, 1.042] | ok |
| `extreme-long-tokens` | 1.000× | [1.000, 1.000] | 0.988× | [0.966, 0.999] | ok |
| `extreme-many-comments-10k` | 1.000× | [1.000, 1.000] | 0.972× | [0.896, 1.003] | ok |
| `extreme-unicode` | 1.000× | [1.000, 1.000] | 1.003× | [0.957, 1.036] | ok |
| `extreme-line-endings` | 1.000× | [1.000, 1.000] | 1.056× | [0.954, 1.203] | ok |
| `extreme-numbers` | 1.000× | [1.000, 1.000] | 1.037× | [0.918, 1.091] | ok |
| `extreme-chars-strings` | 1.000× | [1.000, 1.000] | 1.003× | [0.927, 1.052] | ok |
| `extreme-reader-chains` | 1.000× | [1.000, 1.000] | 1.003× | [0.975, 1.028] | ok |
| `extreme-macro-syntax` | 1.000× | [1.000, 1.001] | 0.991× | [0.921, 1.036] | ok |
| `extreme-malformed` | 1.000× | [1.000, 1.000] | 1.009× | [0.912, 1.112] | ok |
| `extreme-empty-inputs` | 1.000× | [1.000, 1.000] | 1.036× | [0.888, 1.102] | ok |
| `extreme-long-line-positions` | 1.000× | [1.000, 1.000] | 1.002× | [0.938, 1.020] | ok |
| `extreme-many-edits` | 1.000× | [1.000, 1.000] | 0.998× | [0.838, 1.077] | ok |
| `extreme-paredit-deep-300` | 1.000× | [1.000, 1.000] | 1.004× | [0.996, 1.009] | ok |
| `extreme-big-walk-60k` | 1.000× | [1.000, 1.000] | 0.990× | [0.985, 1.020] | ok |
