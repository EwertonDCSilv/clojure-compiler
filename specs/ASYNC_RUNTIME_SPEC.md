# Structured asynchronous tasks

Status: **Planned**. Tracking: [#58](https://github.com/EwertonDCSilv/clojure-compiler/issues/58).
[ADR-0033](adr/0033-native-task-reactor.md) proposes the runtime boundary.
The first delivery uses library functions and callbacks. The current
single-threaded `core.async` subset follows [ADR-0023](adr/0023-single-threaded-core-async-subset.md).

## Task lifecycle

A task starts ready. The scheduler runs one ready task at a time on the
runtime thread. A task can complete with a value, fail with an exception,
or suspend on an operation. The operation resumes the task with a value or
error. A deadline and an explicit cancellation request compete with I/O
completion for the same suspension. Exactly one outcome resumes it.

| State | Transition |
| --- | --- |
| Ready | Run when selected. If already cancelled, start cleanup instead. |
| Running | Yield into an operation, return a value or record an exception. |
| Suspended | Resume when I/O, the deadline or cancellation wins the wait. |
| Cleaning up | Run finalizers and join children. Record a terminal outcome after cleanup. |
| Terminal | The task's success, failure or cancellation is observable to its parent. |

Each task has an owning scope. Scope exit waits for its children. A failing
child requests cancellation of its siblings, then the scope waits for their
cleanup before propagating the failure. Cancellation is cooperative at
suspension and explicit checks. A cancellation request releases a pending
registration only if it wins before the operation commits. Cleanup runs once
regardless of which event wins. A deadline produces a timeout distinguishable
from explicit cancellation and from an I/O exception.

## Ownership and scheduling

The reactor owns Linux readiness registrations and monotonic timers. Each
registration identifies its owning task and connection generation. Removing
a registration invalidates stale events, including events for a file
descriptor reused by the OS. Closing a stream removes its registrations
before releasing its descriptor. Buffered data remains owned by the stream
until a completed operation transfers it.

The scheduler bounds its ready queue, pending registrations and per-stream
buffers. When a producer reaches a limit, it waits for capacity or receives
the documented rejection. An accept loop pauses while its scope is full.
A stalled peer cannot cause unbounded buffering. Queue limits and fairness
are exercised by [#63](https://github.com/EwertonDCSilv/clojure-compiler/issues/63)
and [#65](https://github.com/EwertonDCSilv/clojure-compiler/issues/65).

A task captures dynamic bindings when spawned. Before resuming it, the
scheduler installs its bindings and restores the previous frame on exit
or suspension. Suspended locals, captured bindings and queued values remain
reachable from explicit GC roots. The collector continues to run on the
runtime thread. An eventual CPU executor may receive plain copied data or
owned native buffers through a bounded queue. It cannot dereference native
Clojure values, enter the collector, or mutate task bindings.

## Acceptance gates

- Functional tests cover read and write readiness, timeout, cancellation
  before and after commit, closed streams and descriptor reuse.
- Structured concurrency tests cover sibling failure, scope exit, cleanup
  on cancellation and dynamic binding isolation.
- Stress and sanitizer tests cover GC roots during suspension, bounded
  buffers, fairness and descriptor leaks across repeated start and stop.
- Record p50 and p99 latency, throughput, peak RSS and allocation per request
  under fixed request sizes and concurrency levels. Compare the existing
  sequential HTTP path and the candidate runtime under the same workload.
  Keep limits and measured baselines with the delivery under
  [#65](https://github.com/EwertonDCSilv/clojure-compiler/issues/65).
- Existing functional cases remain green in `make compatibility`. The
  concurrent Pedestal provider adds cancellation, slow-client, timeout and
  shutdown cases under [#62](https://github.com/EwertonDCSilv/clojure-compiler/issues/62).
