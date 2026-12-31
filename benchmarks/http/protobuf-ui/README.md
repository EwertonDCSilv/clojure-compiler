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

## Run of 2026-12-30 (compiler 68ba56e, `pre-release`)

Compiler `68ba56e` was measured by `make pre-release-check` after the IR
quality and performance plan A–D (#1157). Both runtimes used persistent
HTTP/1.1 connections (ADR-0025, #678). The JVM rounds are reused from the
production reference (`12dc182`, the same rows since `1200b86`); only the
native server was remeasured.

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
| Throughput (req/s) | 157,660 [154,235–158,555] | 35,061 [33,952–36,496] |
| P50 / P90 latency (ms) | 0.19 / 0.22 | 0.57 / 1.23 |
| P99 latency (ms) | 0.39 [0.39–0.40] | 2.19 [2.06–2.37] |
| CPU per request (µs, cgroup `cpu.stat`) | 6.3 [6.3–6.5] | 40.8 [40.5–41.1] |
| Cores used | 1.00 | 1.43 |
| Peak anonymous memory (MiB, cgroup) | 3.6 | 164.3 |
| Peak cgroup memory (MiB) | 5.9 | 168.4 |
| Idle RSS (MiB) | 4.7 | 116.9 |
| Threads | 1 | 22 |
| Startup to `/health` / first Protobuf (ms) | 34 / 39 | 677 / 684 |

Paired per-round ratios (median [min–max], n=5):

- throughput: Native/JVM 4.50 [4.34–4.57];
- CPU per request: JVM/Native 6.43 [6.35–6.45];
- peak anonymous memory: JVM/Native 45.28 [44.76–51.09];
- P99: JVM/Native 5.59 [5.31–6.08].

### Concurrency sweep (1 round, 20 s)

| Connections | Native req/s | JVM req/s | Native P99 (ms) | JVM P99 (ms) | Native CPU µs/req | JVM CPU µs/req |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 56,210 | 14,081 | 0.02 | 0.25 | 9.8 | 58.4 |
| 8 | 155,608 | 24,925 | 0.09 | 0.84 | 6.4 | 44.8 |
| 32 | 157,660 | 35,061 | 0.39 | 2.19 | 6.3 | 40.8 |
| 128 | 156,650 | 39,053 | 0.96 | 6.75 | 6.4 | 40.5 |

The 32-connection row repeats the paired medians.

## Reading

- At 32 connections, Native serves 157,660 requests/s versus 35,061 on
  JVM, with P99 0.39 ms versus 2.19 ms.
- Native uses 6.3 µs CPU per request versus 40.8 µs on JVM.
  Peak anonymous memory is 3.6 MiB versus 164.3 MiB.
- Compared with the previous production measurement (`12dc182`), native
  throughput at 32 connections rises from 150,581 to 157,660 requests/s
  (+4.7%), CPU per request falls from 6.6 to 6.3 µs, P99 falls from 0.41 to
  0.39 ms, and peak anonymous memory stays at 3.6 MiB. The pre-release check
  approved the measurements.
- The concurrency sweep uses one round per setting. The results describe the
  measured closed-loop workload and its hardware environment.
- Earlier latency tails came from GC pauses (#345), improved by the byte budget
  of #474. `wrk` latency correction still inflates closed-loop percentiles (#343).
- Before #344, a 16-connection listen backlog dropped handshakes. Persistent
  connections (ADR-0025, #678), first measured in the `f1f9100` run, increased
  throughput at 32 connections from 54,357 to about 137,000 req/s.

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
