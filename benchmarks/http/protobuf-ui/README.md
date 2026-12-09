# HTTP server — Protobuf server-driven UI, Native × JVM (partial results)

[Benchmarks](../../README.md) · [HTTP benchmark](../README.md) ·
[Example](../../../examples/protobuffer/README.md) · epic
[#333](https://github.com/EwertonDCSilv/clojure-compiler/issues/333)

The same [`server.clj`](../../../examples/protobuffer/server.clj) serves the
`native_ui.v2.UiScreen` Protocol Buffers screen (`GET /v2/screen`, 478 bytes,
`Connection: close`). It is compiled by `clojure-native` and also run unchanged on
Clojure/JVM through the example's `jvm/` stand-ins. Before any timing,
[`equivalence-gate.sh`](../../../examples/protobuffer/equivalence-gate.sh) proves
that both runtimes return the same status, compared headers and byte-identical
bodies on every route. Each round also checks the payload's SHA-256 before and
after the load.

> **Partial results.** This is one machine, loopback, closed-loop `wrk` load and a
> single workload. Open-loop load and the remaining report targets are still
> open (#335, #336, #343). Do not extrapolate the numbers to production
> cost or to other workloads.

## Run of 2026-12-09 (compiler f578481, PRs #580, #582 and #480)

The compiler is the `feature/480-cache-capture-free-functions` branch, stacked on
#484 and #577, whose pull requests are still open. The run includes the
keyword-text release fix (#223) and the `SOMAXCONN` listen backlog (#344) on both
sides, and the native changes of #462 and #470–#474: inline `max`/`min`, cached
keyword and symbol literals, inline shadow-stack frames and a collector that also
runs after 4 MiB of allocation. On top of those come the server work of
#475–#477 and #481 (block appends to the text buffer, responses sent directly from
one exact-size buffer, four system calls per request under load, and character
literals compiled as immediates) and three newer changes: `reduce` folds vectors
by index (#484), the server collects startup garbage when it opens (#577), and
capture-free function values are cached as constants (#480).

- **Environment:** AMD Ryzen 5 8600G (6 cores/12 threads), `performance`
  governor, Linux 6.14.0-37, cgroup v2. The server is pinned to cores 2–3 and
  `wrk` 4.1.0 to cores 4, 5, 10 and 11.
- **Runtimes:**
  - native: `--opt-level speed --ir-opt safe`, one thread;
  - JVM: OpenJDK 21.0.9 with Clojure 1.12.8 through `clojure.main`,
    `-Xms128m -Xmx512m`.
- **Isolation:** each server runs in its own `systemd-run --user` scope with
  `MemoryMax=1G` and `MemorySwapMax=0`, and is restarted every round.
- **Protocol:** 10 s warm-up, then 30 s measured at 32 connections. Five paired
  rounds alternate the order of the two servers. A concurrency sweep at 1, 8 and
  128 connections uses one round of 20 s each.
- **Validity:** every round is valid: `oom_kill = 0`, no swap, one server
  process, payload unchanged, no timeouts and no non-2xx responses.

### 32 connections, 5 paired rounds (median [min–max])

| Metric | Native | JVM (512 MiB heap) |
| --- | ---: | ---: |
| Throughput (req/s) | 47,667 [47,349–47,756] | 33,532 [33,124–34,645] |
| P50 / P90 latency (ms) | 0.56 / 0.75 | 0.69 / 1.10 |
| P99 latency (ms) | 1.87 [1.85–2.11] | 2.47 [2.36–2.71] |
| CPU per request (µs, cgroup `cpu.stat`) | 20.5 [20.4–20.6] | 48.9 [48.5–48.9] |
| Cores used | 0.98 | 1.63 |
| Peak anonymous memory (MiB, cgroup) | 4.4 | 164.2 |
| Peak cgroup memory (MiB) | 7.5 | 168.6 |
| Idle RSS (MiB) | 4.6 | 117.4 |
| Threads | 1 | 22 |
| Startup to `/health` / first Protobuf (ms) | 32 / 37 | 748 / 755 |

Paired per-round ratios (median [min–max], n=5):

- throughput: Native/JVM 1.42 [1.37–1.43];
- CPU per request: JVM/Native 2.38 [2.36–2.39];
- peak anonymous memory: JVM/Native 37.16 [36.81–41.51];
- P99: JVM/Native 1.29 [1.17–1.46], so the native P99 is lower in every round.

### Concurrency sweep (1 round, 20 s)

| Connections | Native req/s | JVM req/s | Native P99 (ms) | JVM P99 (ms) | Native CPU µs/req | JVM CPU µs/req |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 15,153 | 13,203 | 0.86 | 0.99 | 30.4 | 66.3 |
| 8 | 47,198 | 22,092 | 1.15 | 1.19 | 20.5 | 53.9 |
| 32 | 47,667 | 33,532 | 1.87 | 2.47 | 20.5 | 48.9 |
| 128 | 46,856 | 35,300 | 4.58 | 7.03 | 20.9 | 49.2 |

The 32-connection row repeats the paired medians. Native memory stays at 4.4 MiB
peak anonymous at every concurrency.

## Reading

- **Efficiency:** the native server spends about 58% less CPU per request,
  uses about 37× less memory and answers its first request about 20× sooner.
- **Throughput:** the single-threaded native server leads at every measured
  concurrency, by 42% at 32 connections and 33% at 128, while the JVM uses
  1.6 cores.
- **Change since the earlier 2026-12-09 run (compiler `3f6cc34`):** native
  throughput at 32 connections rose from 41,243 to 47,667 req/s (+16%), CPU per
  request fell from 22.8 to 20.5 µs (−10%) and peak anonymous memory fell from
  4.9 to 4.4 MiB (−10%). The JVM, which did not change, also measured faster here
  (33,532 req/s and 48.9 µs against 31,486 req/s and 53.7 µs), so part of the
  native gain is the quieter machine: the paired throughput ratio rose from 1.35
  to 1.42, while the CPU-per-request ratio barely moved (2.36 to 2.38). The
  memory drop comes from #577; the per-request work fell by 2.6% in instruction
  counts (callgrind, 32,352 to 31,500 instructions per request against master).
- **Latency tail:** at 32 connections the native P99 (1.87 ms) is below the JVM's
  (2.47 ms) in every paired round, and it is lower at every swept concurrency.
  The 2026-12-05 tail of 5.14 ms came mostly from a ~4 ms collection pause about
  every 1,064 requests (#345), removed by the byte budget of #474. `wrk`'s
  latency correction still inflates closed-loop percentiles (#343).
- **History:** before #344, the 16-connection listen backlog dropped handshakes.
  The native server then collapsed at 128 connections (12,062 req/s, P99 523 ms)
  and had a P99 of 80 ms at 32 connections (#341). Both are gone in this run.

## Data and charts

- [`results/rounds.csv`](results/rounds.csv) holds every measured round:
  throughput, latency percentiles, CPU, memory, startup, payload checks and
  validity.
- [`results/environment.txt`](results/environment.txt) records the machine,
  compiler commit, tool versions and protocol of the published run.
- [`results/charts/`](results/charts/) holds the SVG charts generated from the
  CSV: `efficiency.svg` (32 connections, one scale per metric),
  `throughput.svg` and `latency-p99.svg` (by concurrency). The project page
  shows the same charts from `docs/assets/benchmarks/http/`, with its summary
  numbers in `data.js`.

## Refreshing the results

```sh
make http-benchmark-page-refresh   # measure, collect, publish CSV and charts
make benchmarks-http-charts        # regenerate the charts from rounds.csv only
```

[`scripts/refresh-http-benchmark-page.sh`](../../../scripts/refresh-http-benchmark-page.sh)
tests the chart renderer, builds the compiler and the native server, runs the
equivalence gate, then runs the paired rounds and the sweep with
[`round.sh`](round.sh). [`collect-rounds.py`](collect-rounds.py) turns the round
directories into `rounds.csv` and fails on any invalid round, in which case
nothing is published. The raw rounds stay under `target/http-benchmark-page.*`.
`HTTP_BENCH_ROUNDS`, `HTTP_BENCH_SECONDS`, `HTTP_BENCH_SWEEP` and
`HTTP_BENCH_SWEEP_SECONDS` change the protocol. The refresh needs systemd user
scopes (cgroup v2), `taskset`, `wrk`, `nstat`, `curl`, Java, the Clojure CLI and
`protoc`. It runs on demand, not in CI. The chart renderer is
[`benchmarks/render-http-charts.rs`](../../render-http-charts.rs); its tests run
in `make test`.
