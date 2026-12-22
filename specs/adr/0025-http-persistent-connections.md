# ADR-0025 — Persistent HTTP connections in the native provider

- Status: **Proposed** (2026-12-11). The maintainer requested keep-alive on top of
  the server performance work. Merging the delivery PR accepts this document.
- Date: 2026-12-11
- Tracking: [#485](https://github.com/EwertonDCSilv/clojure-compiler/issues/485);
  delivery slices [#678](https://github.com/EwertonDCSilv/clojure-compiler/issues/678)
  (provider) and [#679](https://github.com/EwertonDCSilv/clojure-compiler/issues/679)
  (benchmark), both children of epic
  [#203](https://github.com/EwertonDCSilv/clojure-compiler/issues/203).
- Amends [ADR-0013](0013-compiled-clojure-pedestal-native-connector.md) §3 (one
  active connection per handle) and §5 (`Connection: close` on every response).
- Related: [#59](https://github.com/EwertonDCSilv/clojure-compiler/issues/59)
  (general epoll reactor for async tasks) and
  [ADR-0023](0023-single-threaded-core-async-subset.md).

## Context and evidence

The provider in `runtime/160_server.c` accepts one connection, reads one request,
writes the response with `connection: close` and closes the socket. The Clojure
loop (`cljn.pedestal.service/serve-one!`) calls `http-server-accept` and
`http-server-respond` once per request.

Profiling of the Protobuf example server (`examples/protobuffer/server.clj`,
`--opt-level speed --ir-opt safe`) at 32 wrk connections showed:

- after #478 and #479, user space costs about 22,700 instructions per request,
  while the kernel takes about 70% of the server CPU, mostly in the connection
  cycle: handshake, `accept`, `close`, FIN/ACK and socket teardown;
- the JVM side of the same benchmark uses `com.sun.net.httpserver`, which keeps
  wrk's HTTP/1.1 connections open, so the native server alone pays the connection
  cycle per request.

Keeping a connection open with the current blocking design would let one idle
client hold the only serving slot: the server would wait in `recv` on that client
while every other client waits in the listen backlog. Persistent connections
therefore need multiplexing.

Issue #485 assumed that multiplexing requires the general reactor of #59. That
reactor serves async tasks, timers and cross-thread wakeups for a scheduler that
does not exist yet (13 story points, epic #50). The HTTP provider needs much less:
readiness of its own sockets, on one thread, inside a call that already blocks.

## Decision

### 1. A private epoll set inside the provider

Each open server handle owns one epoll descriptor that watches its listener, the
stop pipe and every open client connection. It uses level-triggered events on one
thread. No Clojure closure, task or thread is involved.

The Clojure-facing API does not change:

- `http-server-accept` blocks until one complete request is available on any
  connection, then returns its request map;
- `http-server-respond` writes the response to the connection that produced that
  request;
- `http-server-stop` and `http-server-close` keep their contracts.

`serve-one!`, `serve!` and user loops written against ADR-0013 keep working
unchanged. When #59 lands, the provider may move its descriptors to the general
reactor; that change stays internal to the provider.

### 2. Per-connection state

A connection owns its descriptor, a receive buffer, the number of requests served
and the time of its last activity. The buffer starts small and grows by
doubling up to `HTTP_MAX_REQUEST` (64 KiB); bytes received after a complete
request stay in the buffer and form the start of the next one. The table holds at
most `HTTP_MAX_CONNECTIONS` (1,024) connections. A connection accepted beyond that
limit is closed at once, without a response.

GC: the handle stays a leaf. The sweep and `http-server-close` close every
connection, the epoll descriptor and the listener, and free every buffer.

### 3. Persistence rules

After a request, the connection stays open when all of these hold:

- the request line is `HTTP/1.1`;
- the request has no `Connection` header whose value is `close`, compared without
  regard to case;
- the request parsed successfully, so the response is not a protocol rejection;
- the connection has served fewer than `HTTP_MAX_REQUESTS_PER_CONNECTION` (1,000)
  requests.

Otherwise the response carries `connection: close` and the provider closes the
connection after sending it. A response on a persistent connection carries no
`connection` header, since persistence is the HTTP/1.1 default.
`serialize-http-response` keeps its byte-exact output with `connection: close`.

HTTP/1.0 keep-alive (`Connection: keep-alive` on a 1.0 request) is out of scope;
such requests are answered and closed.

### 4. Fairness, idleness and pipelining

`http-server-accept` serves connections from a FIFO queue of connections that
hold a complete request, one request per connection per turn. A connection
re-enters the queue only after its response has been sent. A slow or idle client
therefore never delays a ready one.

A connection idle for `HTTP_KEEPALIVE_IDLE_MS` (30 seconds), or whose request
stays incomplete for that long, is closed without a response. This replaces the
`read-timeout` error that the blocking provider raised to the service loop: with
other clients ready, the server must not stall on one peer. A peer that closes
its side ends the connection silently, including mid-request, so `incomplete` is
no longer raised for closed sockets. The parser keeps raising `incomplete` for
incomplete text passed to `parse-http-request` directly.

The provider does not interleave pipelined requests. Requests already buffered on
one connection are served one at a time, in order, each after the previous
response has been written.

`http-server-accept` still raises `accept-timeout` (408) when no request arrives
on any connection for `HTTP_ACCEPT_TIMEOUT_MS`.

### 5. Accepting connections

The provider accepts one connection per readiness event of the listener and
receives from it at once, because a client usually sends its request right after
connecting. The listener is level-triggered, so further pending connections raise
the next event. A client joins the epoll set only when that first receive finds no
complete request. A client that connects, sends one request and asks to close
(`Connection: close`) therefore costs `epoll_wait`, `accept`, `recv`, `send` and
`close`, which is no more than the blocking provider spent. A client stays in the set
until it closes and is never rearmed, so each further request on a persistent
connection costs one `recv` and one `send`, plus a share of `epoll_wait` (#1053).

### 6. Writes

Client sockets stay blocking; every receive and send passes `MSG_DONTWAIT`, which
saves two `fcntl` calls per connection. A response is written in full before
`http-server-respond` returns. When the socket buffer is full, the provider waits
for writability on that socket for at most `HTTP_WRITE_TIMEOUT_MS` (10 seconds),
then closes the connection. A write error closes the connection.

### 7. Benchmark

The HTTP benchmark measures persistent connections on both runtimes by default and
keeps a `close` mode, in which wrk sends `Connection: close`, so the connection
cycle stays measurable and comparable with earlier rounds (#679).

## Delivery

| Slice | Issue | Estimate |
| --- | --- | --- |
| This ADR | #485 | 3 SP |
| Provider: epoll set, connection table, persistence, fairness, timeouts and leak tests | #678 | 5 SP |
| Benchmark: `CONNECTION_MODE` (`keep-alive`/`close`) recorded per round | #679 | 2 SP |

## Alternatives

- **Wait for the general reactor of #59.** This is the cleanest long-term
  ownership, but it blocks a measured server cost on a 13-point async design that
  the provider does not need. Rejected for now; the private set can migrate later.
- **Keep-alive without multiplexing.** One idle client would block every other
  client. Rejected.
- **A thread per connection.** This contradicts the single-threaded runtime and
  GC (ADR-0013 §3). Rejected.
- **`poll` over an array of descriptors.** This is simpler, but it scans every
  connection on each wake. epoll is already Linux-only like the rest of the
  provider, and it scales with ready descriptors. Rejected.

## Consequences

- The kernel connection cycle leaves the per-request cost for clients that reuse
  connections, which is how wrk, browsers and the JVM comparison behave.
- Tests and clients that read a response until EOF must send `Connection: close`
  or read `content-length` bytes.
- `read-timeout` and socket-level `incomplete` are no longer raised by
  `http-server-accept`. The service loop never relied on them beyond answering
  400 on a dead connection.
- Each open connection costs one descriptor and up to 64 KiB of buffer, bounded by
  `HTTP_MAX_CONNECTIONS`.
