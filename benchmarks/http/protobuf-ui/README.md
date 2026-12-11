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

## Run of 2026-12-10 (compiler 39c981e, `pre-release`)

The compiler is `pre-release` at `39c981e`, measured by `make pre-release-check`.
It contains the previous run's compiler (`96e3845`, whose stacked pull requests have
since merged) and the later `pre-release` work up to #629. The run includes the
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
| Throughput (req/s) | 54,357 [54,071–54,566] | 34,302 [33,418–35,754] |
| P50 / P90 latency (ms) | 0.49 / 0.69 | 0.61 / 1.24 |
| P99 latency (ms) | 1.84 [1.79–1.90] | 2.40 [2.34–2.83] |
| CPU per request (µs, cgroup `cpu.stat`) | 17.9 [17.9–18.0] | 43.6 [43.4–44.0] |
| Cores used | 0.97 | 1.49 |
| Peak anonymous memory (MiB, cgroup) | 4.4 | 163.3 |
| Peak cgroup memory (MiB) | 8.4 | 169.1 |
| Idle RSS (MiB) | 4.6 | 114.6 |
| Threads | 1 | 22 |
| Startup to `/health` / first Protobuf (ms) | 36 / 42 | 706 / 714 |

Paired per-round ratios (median [min–max], n=5):

- throughput: Native/JVM 1.59 [1.51–1.63];
- CPU per request: JVM/Native 2.44 [2.41–2.46];
- peak anonymous memory: JVM/Native 37.00 [36.80–42.27];
- P99: JVM/Native 1.31 [1.30–1.55], so the native P99 is lower in every round,
  by at least 30%.

### Concurrency sweep (1 round, 20 s)

| Connections | Native req/s | JVM req/s | Native P99 (ms) | JVM P99 (ms) | Native CPU µs/req | JVM CPU µs/req |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 18,411 | 13,769 | 0.57 | 0.46 | 28.2 | 60.7 |
| 8 | 54,062 | 22,799 | 0.98 | 1.11 | 18.0 | 48.4 |
| 32 | 54,357 | 34,302 | 1.84 | 2.40 | 17.9 | 43.6 |
| 128 | 54,049 | 39,294 | 4.11 | 6.81 | 18.1 | 43.5 |

The 32-connection row repeats the paired medians. Native memory stays at 4.4–4.5 MiB
peak anonymous at every concurrency.

## Reading

- **Efficiency:** the native server spends about 59% less CPU per request,
  uses about 37× less memory and answers its first request about 17× sooner.
- **Throughput:** the single-threaded native server leads at every measured
  concurrency, by 58% at 32 connections and 38% at 128, while the JVM uses
  1.5 cores.
- **Change since the 2026-12-09 run (compiler `96e3845`):** native throughput at
  32 connections rose from 47,105 to 54,357 req/s (+15%) and CPU per request fell
  from 20.7 to 17.9 µs (−14%); peak anonymous memory stayed at 4.4 MiB. The JVM
  throughput held steady (34,090 to 34,302 req/s, +0.6%), so the throughput gain is
  not a quieter machine: the paired throughput ratio rose from 1.38 to 1.59. The
  JVM's CPU per request also fell (48.7 to 43.6 µs), so part of the native CPU drop
  may be environmental; the paired CPU-per-request ratio rose from 2.34 to 2.44.
- **Latency tail:** at 32 connections the native P99 (1.84 ms) is below the JVM's
  (2.40 ms) in every paired round. In the one-round sweep it is also lower at 8
  and 128 connections, and higher at 1 connection (0.57 against 0.46 ms).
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
`HTTP_BENCH_SWEEP_SECONDS` change the protocol.

`CONNECTION_MODE` selects how wrk connects (#679). With the default `keep-alive`,
wrk reuses its connections; the JVM server always kept them open, and the native
server does since ADR-0025 (#678). With `close`, every request carries
`Connection: close`, so both servers pay a TCP connection per request, as the
native server did in every run published before ADR-0025. Each round records its
mode in `round.json`, and `collect-rounds.py` writes it to the `connection_mode`
column; rounds recorded before the field are `keep-alive`, the wrk default. The refresh needs systemd user
scopes (cgroup v2), `taskset`, `wrk`, `nstat`, `curl`, Java, the Clojure CLI and
`protoc`. It runs on demand, not in CI. The chart renderer is
[`benchmarks/render-http-charts.rs`](../../render-http-charts.rs); its tests run
in `make test`.
