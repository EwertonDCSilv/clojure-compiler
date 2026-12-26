# ADR-0033 — Linux reactor and structured task scopes

- Status: **Proposed**
- Date: 2026-12-26
- Tracking: [#58](https://github.com/EwertonDCSilv/clojure-compiler/issues/58)
  under [#50](https://github.com/EwertonDCSilv/clojure-compiler/issues/50).
- Contract: [Structured asynchronous tasks](../ASYNC_RUNTIME_SPEC.md).

## Context

The [single-threaded channel subset](0023-single-threaded-core-async-subset.md)
uses a dispatch queue and has no reactor. Waiting concurrently for sockets
and timeouts requires cancellable registrations and bounded buffering while
keeping the native memory model and current language compatible.

## Proposed decision

Use a Linux `epoll` reactor for readiness, `eventfd` for wakeups and
monotonic deadlines for timers. Put task ownership, scheduling, cancellation
and stream buffering above the reactor. Keep the scheduler on the native
runtime thread, which owns Clojure values, GC roots and dynamic binding
frames. Expose the first slice through library operations. Preserve an
internal readiness interface so later platform providers can reuse the
same task and stream contracts.

## Alternatives

| Option | Implications |
| --- | --- |
| Native `epoll` | Reuses the current C runtime and Linux deployment target. The project owns descriptor lifecycle and later platform-specific providers. |
| libuv | Supplies portable polling, timers and wakeups. It extends the native dependency and handle lifecycle. Task scopes and Clojure value rooting still belong to this runtime. |
| Embedded Rust async runtime | Supplies mature readiness and executors. Integrating it requires a Rust/C lifecycle boundary and explicit ownership of every value passed across the boundary. The C collector cannot trace Rust futures automatically. |

## Consequences

The first reactor is Linux-specific. Task ownership and cancellation remain
above its descriptor API. The CPU executor can be introduced independently
once its queue and data ownership contract are executable. The proposed
design advances when it passes the functional, lifecycle and performance
gates in the [task specification](../ASYNC_RUNTIME_SPEC.md).
