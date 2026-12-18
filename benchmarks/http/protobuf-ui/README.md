# HTTP server — Protobuf server-driven UI, Native × JVM (partial results)

[Benchmarks](../../README.md) · [HTTP benchmark](../README.md) ·
[Example](../../../examples/protobuffer/README.md) · epic
[#333](https://github.com/EwertonDCSilv/clojure-compiler/issues/333)

The same [`server.clj`](../../../examples/protobuffer/server.clj) serves the
`native_ui.v2.UiScreen` Protocol Buffers screen (`GET /v2/screen`, 478 bytes)
over persistent HTTP/1.1 connections. It is compiled by `clojure-native` and also run unchanged on
Clojure/JVM through the example's `jvm/` stand-ins. Before any timing,
[`equivalence-gate.sh`](../../../examples/protobuffer/equivalence-gate.sh) proves
that both runtimes return the same status, compared headers and byte-identical
bodies on every route. Each round also checks the payload's SHA-256 before and
after the load.

> **Partial results.** This is one machine, loopback, closed-loop `wrk` load and a
> single workload. Open-loop load and the remaining report targets are still
> open (#335, #336, #343). Do not extrapolate the numbers to production
> cost or to other workloads.

## Run of 2026-12-11 (compiler 74b43d6, `pre-release`)

The compiler is `pre-release` at `74b43d6`, measured by `make pre-release-check`.
It contains the previous run's compiler (`f1f9100`) and the later `pre-release`
work up to #724: the Cranelift 0.138 update (#637–#640), `#inst` and tagged
literals (#722), handle equality, hashing and comparison (#721), `seq` over Java
iterables (#720), floating-point `format` (#709) and locale-independent doubles
(#706). As in the previous run, both runtimes keep HTTP/1.1 connections open
between requests (ADR-0025, #678).

- **Environment:** AMD Ryzen 5 8600G (6 cores/12 threads), `performance`
  governor, Linux 6.14.0-37, cgroup v2. The server is pinned to cores 2–3 and
  `wrk` 4.1.0 to cores 4, 5, 10 and 11.
- **Runtimes:**
  - native: `--opt-level speed --ir-opt safe`, one thread;
  - JVM: OpenJDK 21.0.9 with Clojure 1.12.8 through `clojure.main`,
    `-Xms128m -Xmx512m`.
- **Isolation:** each server runs in its own `systemd-run --user` scope with
  `MemoryMax=1G` and `MemorySwapMax=0`, and is restarted every round.
- **Protocol:** `CONNECTION_MODE=keep-alive` (the default). 10 s warm-up, then
  30 s measured at 32 connections. Five paired rounds alternate the order of the
  two servers. A concurrency sweep at 1, 8 and 128 connections uses one round of
  20 s each.
- **Validity:** every round is valid: `oom_kill = 0`, no swap, one server
  process, payload unchanged, no timeouts and no non-2xx responses.

### 32 connections, 5 paired rounds (median [min–max])

| Metric | Native | JVM (512 MiB heap) |
| --- | ---: | ---: |
| Throughput (req/s) | 136,445 [135,790–136,853] | 35,061 [33,952–36,496] |
| P50 / P90 latency (ms) | 0.22 / 0.25 | 0.57 / 1.23 |
| P99 latency (ms) | 0.51 [0.51–0.51] | 2.19 [2.06–2.37] |
| CPU per request (µs, cgroup `cpu.stat`) | 7.3 [7.3–7.4] | 40.8 [40.5–41.1] |
| Cores used | 1.00 | 1.43 |
| Peak anonymous memory (MiB, cgroup) | 4.3 | 164.3 |
| Peak cgroup memory (MiB) | 6.8 | 168.4 |
| Idle RSS (MiB) | 4.6 | 116.9 |
| Threads | 1 | 22 |
| Startup to `/health` / first Protobuf (ms) | 31 / 37 | 677 / 684 |

Paired per-round ratios (median [min–max], n=5):

- throughput: Native/JVM 3.90 [3.74–4.00];
- CPU per request: JVM/Native 5.58 [5.53–5.59];
- peak anonymous memory: JVM/Native 37.79 [37.32–42.64];
- P99: JVM/Native 4.32 [4.02–4.67], so the native P99 is lower in every round,
  by at least 75%.

### Concurrency sweep (1 round, 20 s)

| Connections | Native req/s | JVM req/s | Native P99 (ms) | JVM P99 (ms) | Native CPU µs/req | JVM CPU µs/req |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 54,739 | 14,081 | 0.17 | 0.25 | 10.6 | 58.4 |
| 8 | 135,396 | 24,925 | 0.28 | 0.84 | 7.4 | 44.8 |
| 32 | 136,445 | 35,061 | 0.51 | 2.19 | 7.3 | 40.8 |
| 128 | 134,444 | 39,053 | 1.24 | 6.75 | 7.4 | 40.5 |

The 32-connection row repeats the paired medians. Native memory stays at 4.2–4.7 MiB
peak anonymous at every concurrency.

## Reading

- **Efficiency:** the native server spends about 82% less CPU per request,
  uses about 38× less memory and answers its first request about 18× sooner.
- **Throughput:** the single-threaded native server leads at every measured
  concurrency, by 289% at 32 connections and 244% at 128, while the JVM uses
  1.4 cores. From 8 connections on it saturates its one core at about
  136,000 req/s.
- **Change since the earlier 2026-12-11 run (compiler `f1f9100`):** native
  throughput at 32 connections moved from 136,988 to 136,445 req/s (−0.4%), CPU
  per request from 7.29 to 7.32 µs and the P99 stayed at 0.51 ms. The JVM moved
  from 34,303 to 35,061 req/s (+2.2%), so the paired throughput ratio fell from
  3.99 to 3.90. Both shifts are small next to the JVM's round-to-round spread
  (33,952–36,496 req/s), and `make pre-release-check` found no HTTP regression.
  The JVM's median peak anonymous memory fell from 180.8 to 164.3 MiB, but its
  rounds still span 162.4–185.4 MiB, so the memory ratio moves with that spread.
- **Latency tail:** at 32 connections the native P99 (0.51 ms) is below the JVM's
  (2.19 ms) in every paired round. In the one-round sweep it is also lower at 1,
  8 and 128 connections. The 2026-12-05 tail of 5.14 ms came mostly from a ~4 ms collection
  pause about every 1,064 requests (#345), removed by the byte budget of #474.
  `wrk`'s latency correction still inflates closed-loop percentiles (#343).
- **History:** before #344, the 16-connection listen backlog dropped handshakes.
  The native server then collapsed at 128 connections (12,062 req/s, P99 523 ms)
  and had a P99 of 80 ms at 32 connections (#341). Both are gone in this run.
  Persistent connections (ADR-0025, #678), first measured in the `f1f9100` run,
  raised native throughput at 32 connections from 54,357 to about 137,000 req/s.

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
