# lisp-bench A/B: **Aceito**

- controle: target/release/clojure-native
- candidato: target/release/clojure-native
- revisão: e884a18f
- CPU: taskset -c 11; pares=7

Razão candidato/controle por pares alternados: mediana e [mínimo, máximo]. Uma
regressão em instruções bloqueia; o tempo só informa (D15).

| Programa | Instruções | Intervalo | Tempo | Intervalo | Veredito |
| --- | ---: | --- | ---: | --- | --- |
| `fib` | 1.000× | [1.000, 1.000] | 1.000× | [0.996, 1.004] | ok |
| `tak` | 1.000× | [1.000, 1.000] | 0.999× | [0.993, 1.005] | ok |
| `loop` | 1.000× | [1.000, 1.000] | 0.999× | [0.996, 1.007] | ok |
| `float` | 1.000× | [1.000, 1.000] | 0.999× | [0.960, 1.019] | ok |
| `cons` | 1.000× | [1.000, 1.000] | 1.003× | [0.988, 1.015] | ok |
| `vec` | 1.000× | [1.000, 1.000] | 1.006× | [0.990, 1.012] | ok |
| `hof` | 1.000× | [1.000, 1.000] | 0.999× | [0.932, 1.014] | ok |
| `hmap` | 1.000× | [1.000, 1.000] | 0.997× | [0.964, 1.029] | ok |
| `record` | 1.000× | [1.000, 1.000] | 0.998× | [0.983, 1.011] | ok |
| `takl` | 1.000× | [1.000, 1.000] | 1.003× | [0.990, 1.082] | ok |
| `ctak` | 1.000× | [1.000, 1.000] | 0.997× | [0.986, 1.017] | ok |
| `deriv` | 1.000× | [1.000, 1.000] | 0.988× | [0.949, 1.008] | ok |
| `destructive` | 1.000× | [1.000, 1.000] | 0.999× | [0.983, 1.008] | ok |
| `browse` | 1.000× | [1.000, 1.000] | 0.995× | [0.974, 1.012] | ok |
| `fibfp` | 1.000× | [1.000, 1.000] | 0.999× | [0.984, 1.014] | ok |
| `nbody` | 1.000× | [1.000, 1.000] | 1.012× | [0.989, 1.027] | ok |
| `spectral-norm` | 1.000× | [1.000, 1.000] | 1.012× | [0.994, 1.030] | ok |
| `binary-trees` | 1.000× | [1.000, 1.000] | 0.987× | [0.976, 1.039] | ok |
| `fannkuch` | 1.000× | [1.000, 1.000] | 0.991× | [0.985, 1.016] | ok |
| `string-build` | 1.000× | [1.000, 1.000] | 0.991× | [0.916, 1.079] | ok |

- Candidato/SBCL genérico (instruções, linha de base): média geométrica 5.38×, pior caso 20.92×.
- Candidato/controle (instruções, linha de base): 1.000×.
- Marco ML0 (não piora): **atingido**.
