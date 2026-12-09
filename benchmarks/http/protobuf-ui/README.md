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

## Run of 2026-12-09 (compiler 3f6cc34, PRs #486–#488 and #481)

The run includes the keyword-text release fix (#223) and the `SOMAXCONN` listen
backlog (#344) on both sides, and the native changes of #462 and #470–#474: inline
`max`/`min`, cached keyword and symbol literals, inline shadow-stack frames and
a collector that also runs after 4 MiB of allocation. On top of those, the
server work of #475–#477 and #481: block appends to the text buffer, responses
sent directly from one exact-size buffer, four system calls per request under
load, and character literals compiled as immediates.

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
| Throughput (req/s) | 41,243 [38,276–43,304] | 31,486 [28,416–32,907] |
| P50 / P90 latency (ms) | 0.60 / 1.16 | 0.75 / 1.37 |
| P99 latency (ms) | 2.83 [2.66–3.20] | 3.05 [2.60–3.47] |
| CPU per request (µs, cgroup `cpu.stat`) | 22.8 [22.3–24.4] | 53.7 [50.9–57.6] |
| Cores used | 0.96 | 1.68 |
| Peak anonymous memory (MiB, cgroup) | 4.9 | 184.8 |
| Peak cgroup memory (MiB) | 9.5 | 189.1 |
| Idle RSS (MiB) | 4.8 | 117.2 |
| Threads | 1 | 22 |
| Startup to `/health` / first Protobuf (ms) | 36 / 42 | 773 / 781 |

Paired per-round ratios (median [min–max], n=5):

- throughput: Native/JVM 1.35 [1.25–1.37];
- CPU per request: JVM/Native 2.36 [2.21–2.41];
- peak anonymous memory: JVM/Native 37.61 [36.75–38.43];
- P99: JVM/Native 1.08 [0.97–1.10], so the two P99 values are equal within the
  round-to-round spread.

### Concurrency sweep (1 round, 20 s)

| Connections | Native req/s | JVM req/s | Native P99 (ms) | JVM P99 (ms) | Native CPU µs/req | JVM CPU µs/req |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 14,340 | 12,424 | 1.75 | 1.22 | 34.6 | 71.5 |
| 8 | 40,110 | 22,214 | 2.17 | 1.55 | 23.6 | 57.4 |
| 32 | 41,243 | 31,486 | 2.83 | 3.05 | 22.8 | 53.7 |
| 128 | 43,031 | 35,271 | 5.44 | 7.08 | 22.5 | 50.2 |

The 32-connection row repeats the paired medians. Native memory stays at 4.9 MiB
peak anonymous at every concurrency.

## Reading

- **Efficiency:** the native server spends about 57% less CPU per request,
  uses about 37× less memory and answers its first request about 19× sooner.
- **Throughput:** the single-threaded native server leads at every measured
  concurrency, by 35% at 32 connections and 22% at 128, while the JVM uses
  1.7 cores.
- **Change since the 2026-12-08 run (compiler `e8f104c`):** native throughput at
  32 connections rose from 35,551 to 41,243 req/s (+16%) and CPU per request fell
  from 27.6 to 22.8 µs (−17%). The server changes are #475 (block appends to the
  text buffer), #476 (responses rendered into one exact-size buffer and sent
  directly), #477 (four system calls per request under load) and #481 (character
  literals as immediates). The JVM, which did not change, measured 31,486 req/s
  and 53.7 µs here against 34,461 req/s and 49.7 µs then; compare each run's
  ratios rather than JVM values across runs.
- **Latency tail:** at 32 connections the native P99 (2.83 ms) and the JVM's
  (3.05 ms) are equal within the round-to-round spread; at 128 connections the
  native P99 is lower. The 2026-12-05 tail of 5.14 ms came mostly from a ~4 ms
  collection pause about every 1,064 requests (#345), removed by the byte budget
  of #474. `wrk`'s latency correction still inflates closed-loop percentiles
  (#343).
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
