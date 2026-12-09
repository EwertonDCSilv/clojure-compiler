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

## Run of 2026-12-09 (compiler 96e3845, PRs #580, #582 and #480)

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
| Throughput (req/s) | 47,105 [46,750–47,420] | 34,090 [32,151–34,244] |
| P50 / P90 latency (ms) | 0.56 / 0.76 | 0.68 / 1.12 |
| P99 latency (ms) | 2.05 [1.89–2.13] | 2.49 [2.15–2.56] |
| CPU per request (µs, cgroup `cpu.stat`) | 20.7 [20.6–20.8] | 48.7 [48.1–49.2] |
| Cores used | 0.98 | 1.64 |
| Peak anonymous memory (MiB, cgroup) | 4.4 | 166.4 |
| Peak cgroup memory (MiB) | 7.6 | 171.0 |
| Idle RSS (MiB) | 4.6 | 117.3 |
| Threads | 1 | 22 |
| Startup to `/health` / first Protobuf (ms) | 32 / 38 | 715 / 722 |

Paired per-round ratios (median [min–max], n=5):

- throughput: Native/JVM 1.38 [1.37–1.47];
- CPU per request: JVM/Native 2.34 [2.32–2.38];
- peak anonymous memory: JVM/Native 37.73 [37.00–46.80];
- P99: JVM/Native 1.23 [1.01–1.35], so the native P99 is lower in every round,
  by a margin as small as 1% in one of them.

### Concurrency sweep (1 round, 20 s)

| Connections | Native req/s | JVM req/s | Native P99 (ms) | JVM P99 (ms) | Native CPU µs/req | JVM CPU µs/req |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 14,912 | 13,203 | 0.90 | 0.82 | 30.8 | 66.1 |
| 8 | 46,839 | 22,608 | 1.09 | 1.16 | 20.7 | 54.0 |
| 32 | 47,105 | 34,090 | 2.05 | 2.49 | 20.7 | 48.7 |
| 128 | 47,006 | 34,777 | 4.60 | 7.16 | 20.9 | 49.2 |

The 32-connection row repeats the paired medians. Native memory stays at 4.4 MiB
peak anonymous at every concurrency.

## Reading

- **Efficiency:** the native server spends about 57% less CPU per request,
  uses about 38× less memory and answers its first request about 19× sooner.
- **Throughput:** the single-threaded native server leads at every measured
  concurrency, by 38% at 32 connections and 35% at 128, while the JVM uses
  1.6 cores.
- **Change since the earlier 2026-12-09 run (compiler `3f6cc34`):** native
  throughput at 32 connections rose from 41,243 to 47,105 req/s (+14%), CPU per
  request fell from 22.8 to 20.7 µs (−9%) and peak anonymous memory fell from
  4.9 to 4.4 MiB (−10%). The JVM, which did not change, also measured faster here
  (34,090 req/s and 48.7 µs against 31,486 req/s and 53.7 µs), so most of the
  native timing gain is the quieter machine: the paired throughput ratio rose
  from 1.35 to 1.38 and the CPU-per-request ratio stayed level (2.36 to 2.34).
  The memory drop comes from #577. The work per request fell by 2.6% in
  instruction counts, which do not depend on machine load (callgrind, 32,352 to
  31,498 instructions per request against master).
- **Latency tail:** at 32 connections the native P99 (2.05 ms) is below the JVM's
  (2.49 ms) in every paired round. In the one-round sweep it is also lower at 8
  and 128 connections, and higher at 1 connection (0.90 against 0.82 ms).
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
