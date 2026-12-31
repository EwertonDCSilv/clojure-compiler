# lisp-bench: Native × SBCL

- revisão: 9d2701f5
- SBCL: 2.2.9 (imagem cljn-lisp-bench-sbcl:2.2.9)
- C: cc (Ubuntu 14.2.0-19ubuntu2) 14.2.0
- CPU: AMD Ryzen 5 8600G w/ Radeon 760M Graphics (taskset -c 11)
- repetições: 5

Razão Native/SBCL: acima de 1 o nativo é mais lento. Instruções em espaço de
usuário (`instructions:u`) e tempo de CPU (`task-clock`), média de `perf stat -r`.

| Programa | Instr./SBCL gen. | Instr./SBCL tip. | Tempo/SBCL gen. | Tempo/SBCL tip. | RSS nativo (MiB) |
| --- | ---: | ---: | ---: | ---: | ---: |
| `fib` | 2.65× | 5.65× | 1.22× | 2.53× | 2.0 |
| `tak` | 3.02× | 6.08× | 1.76× | 2.90× | 2.0 |
| `loop` | 20.92× | 55.72× | 16.17× | 62.93× | 2.0 |
| `float` | 3.21× | 96.57× | 2.01× | 36.71× | 5.1 |
| `cons` | 9.11× | 17.66× | 3.52× | 3.82× | 8.1 |
| `vec` | 2.19× | 2.19× | 1.35× | 1.33× | 5.9 |
| `hof` | 12.19× | 12.62× | 7.37× | 7.47× | 15.7 |
| `hmap` | 5.15× | 5.20× | 4.40× | 4.66× | 9.6 |
| `record` | 5.65× | 8.26× | 2.77× | 3.48× | 5.1 |
| `takl` | 19.28× | 27.22× | 15.94× | 15.80× | 2.0 |
| `ctak` | 37.39× | 47.30× | 20.41× | 21.22× | 5.0 |
| `deriv` | 12.68× | 51.33× | 12.02× | 32.07× | 5.2 |
| `destructive` | 9.63× | 39.55× | 6.67× | 21.94× | 5.1 |
| `browse` | 51.84× | 157.36× | 35.33× | 73.75× | 6.1 |
| `fibfp` | 3.36× | 17.86× | 1.78× | 4.17× | 5.1 |
| `nbody` | 5.35× | 146.14× | 3.27× | 72.63× | 5.7 |
| `spectral-norm` | 6.40× | 28.28× | 3.52× | 24.68× | 5.8 |
| `binary-trees` | 15.23× | 23.79× | 13.96× | 17.73× | 165.5 |
| `fannkuch` | 26.53× | 242.76× | 16.62× | 50.64× | 5.2 |
| `string-build` | 3.44× | 3.96× | 2.69× | 2.93× | 17.2 |
| **9 da linha de base** | 5.38× | 11.62× | 3.14× | 6.02× | |
| **todos os 20** | 8.36× | 23.52× | 5.34× | 11.96× | |
