# ADR-0023 — A single-threaded `core.async` subset for compiled programs

- Status: **Accepted** (2026-12-06, by the maintainer). Contracts change only as
  each delivery slice (#369) lands.
- Date: 2026-12-06; accepted 2026-12-06
- Tracking: [#368](https://github.com/EwertonDCSilv/clojure-compiler/issues/368);
  delivery slice [#369](https://github.com/EwertonDCSilv/clojure-compiler/issues/369).
- Scope: step 5 of [ROADMAP_PEDESTAL](../ROADMAP_PEDESTAL.md) (the interceptor
  chain). Step 8 (bounded concurrent HTTP, which includes threaded `core.async`)
  remains **Planned** and would extend or supersede this subset.
- Related: ADR-0019 (upstream Pedestal source), ADR-0021 (host-class registry).

## Context and evidence

Native programs have one thread and no `core.async`. The pinned native audit
(`tests/upstream/pedestal/0.8.2-beta-10`) stops `io.pedestal.interceptor`,
`io.pedestal.interceptor.impl` and `io.pedestal.interceptor.chain` at the
`clojure.core.async` requires, so step 5 cannot close without some answer.

The corpus needs very little of the library:

| Source | Use |
| --- | --- |
| `interceptor/impl.clj` | requires `clojure.core.async.impl.protocols` and `[clojure.core.async :refer [go <!]]`; imports `ReadPort`; `channel?` is `(instance? ReadPort c)`; `wrap-handler` returns `(go (assoc context :response (<! response)))` when a handler returns a channel |
| `interceptor/chain.clj` | `[clojure.core.async :as async]`; only `async/take!` in `go-async`, whose callback re-enters `execute-continue`; `go-async` returns nil and `execute` then returns nil |
| `interceptor.clj` | docstrings only |
| `http/http_kit.clj` | `chan` and `close!` (step 6, outside this ADR's gate) |

A chain whose interceptors return no channel never creates one: `channel?` is
false and every stage runs synchronously. Asynchrony appears only when user code
returns a channel.

Semantics checked against Clojure/JVM 1.12.5 with `org.clojure/core.async`
1.9.865 for this decision:

- `take!` on a channel that already holds a value runs its callback on the
  calling thread before returning (`on-caller?` defaults to true);
- `go` returns a channel that conveys the body's value once and then closes, so a
  second `<!!` is nil; a nil body closes it without a value;
- taking from a closed, drained channel gives nil; `put!` on a closed channel
  returns false; `put!` of nil throws IllegalArgumentException
  `Can't put nil on channel`;
- `<!` outside `go` throws AssertionError `Assert failed: <! used not in (go ...)
  block`;
- a buffered `(chan n)` accepts n puts immediately; a further `put!` with a
  callback is queued; more than 1024 pending puts on one channel throw
  AssertionError (`MAX-QUEUE-SIZE`);
- channels and `go` results satisfy `(instance? ReadPort c)`; a channel prints as
  `#object[clojure.core.async.impl.channels.ManyToManyChannel 0x… "…"]`, with an
  identity hash, so fixtures must not print channels.

## Decision

1. **Namespaces.** `clojure.core.async` and `clojure.core.async.impl.protocols`
   are compiler-owned namespaces under `src/stdlib/clojure/`, embedded like
   `clojure.edn` (`project.rs`), so the unchanged upstream `:require` and
   `:import` forms resolve. The upstream core.async jar is never compiled.

2. **Channels.** A channel is a `T_HOST` object of class
   `clojure.core.async.impl.channels.ManyToManyChannel` (ADR-0021) holding an
   optional fixed buffer, a queue of pending takes, a queue of pending puts and a
   closed flag, written in compiled Clojure over existing persistent structures
   and atoms. `clojure.core.async.impl.protocols.ReadPort` is registered as a
   marker class; `instance?` accepts it for channels. Supported API: `chan` (0
   and 1 arities, fixed buffer size only), `put!` (2 and 3 arities), `take!` (2
   arities), `close!`, `<!!`, `>!!`, and `go` with `<!` and `>!` inside it.
   Buffer transducers, `dropping-buffer`, `sliding-buffer` and `promise-chan` are
   outside the subset.

3. **Scheduler.** The runtime keeps one FIFO dispatch queue of thunks. A callback
   whose value is not available when it is registered, and every `go` body, is
   enqueued instead of running on another thread. Callbacks whose value is ready
   run on the caller, as on the JVM. The queue runs only at *yield points*:
   - `<!!` and `>!!` run queued thunks until their own operation completes;
   - normal program exit runs the queue until it is empty, so accepted work is not
     lost silently.
   When a yield point empties the queue and its operation still cannot complete,
   no thread can ever complete it: the call throws a catchable
   IllegalStateException with a Portuguese message naming the operation
   (deadlock), instead of hanging.

4. **`go` compilation.** `go` is a compiler macro (in the analyzer's expansion
   stage, like `with-bindings`) that rewrites its body into continuation-passing
   form: each `<!`/`>!` at a supported position splits the body, and the rest
   becomes the callback of `take!`/`put!`. Supported positions are the
   expression positions of `let`, `do`, `if`, `when`, `cond`, function-call
   arguments evaluated left to right, and `loop`/`recur` (the loop becomes a
   local function). A `<!`/`>!` inside a nested `fn*`, `try`, `binding` or other
   unsupported construct is a build-time diagnostic (E0100, Portuguese), because
   it would need the JVM's state machine. Outside `go`, `<!`/`>!` throw the JVM's
   AssertionError message. `go` returns a channel of size one that receives the
   body's value and then closes.
   Since #1247 the rewrite lives in `clojure-expand` (`go_blocks`), shared by
   the analyzer and the bootstrap interpreter, which applies it to a `go` call
   after macroexpanding it (ADR-0029), so `clojure-native run` and macro
   bodies run `go` blocks as the executable does.

5. **Dynamic bindings.** As on the JVM, `go` and callbacks capture the bindings
   of dynamic Vars in effect when they are created (bound-fn semantics) and
   restore them when they run from the queue. **Planned** in
   [#390](https://github.com/EwertonDCSilv/clojure-compiler/issues/390): #369
   does not capture them, because `binding` is set-and-restore with no frame
   stack to capture; a queued function sees the bindings in effect when it runs.

6. **Exceptions.** An exception escaping a queued callback or `go` body is
   printed to `*err*` with the same `Exception in thread …` prefix shape that the
   JVM's uncaught handler uses, and the scheduler continues; it never unwinds
   into the yield point that happened to run it.

7. **Limits.** No threads, `thread`, `thread-call`, `alts!`/`alts!!`, `timeout`,
   `pipe`, `mult`, `pub`, `mix`, `onto-chan` or `pipeline` in this subset; using
   them is a build-time unresolved-name error naming the function. At most 1024
   pending puts and 1024 pending takes per channel, with the JVM's
   AssertionError message carried by an ex-info `{:kind :assertion-error}`, as
   native `assert` does; the same holds for `<!`/`>!` outside `go`. Order among ready thunks is FIFO, which is one of the orders
   the JVM's thread pool can produce; programs that depend on a particular
   interleaving are not portable on either platform.

## Delivery after acceptance

#369 delivers items 1–7 with Red differential fixtures against Clojure/JVM
1.12.5 and core.async 1.9.865 (the oracle classpath adds the jar from `~/.m2`),
synchronized with `<!!` so JVM output is deterministic; a CLI test for the
deadlock error and for `<!` outside `go`; unit tests of the `go` rewrite; and a
fixture that runs the unchanged `io.pedestal.interceptor.impl/wrap-handler` and
an asynchronous `io.pedestal.interceptor.chain/execute` to completion. If #369
exceeds 8 story points, the `go` rewrite (item 4) is split into its own issue.

## Incremental compatibility gates

The [core.async roadmap issue](https://github.com/EwertonDCSilv/clojure-compiler/issues/64)
tracks the extension of this subset. The boundary is the ability to suspend
an expression and resume its continuation.

| API family | Implementation boundary | Status and gate |
| --- | --- | --- |
| `chan`, `close!`, `put!`, `take!`, `<!!`, `>!!` | Library operations over channel state and the dispatch queue | Active. Verify fixed buffers, unbuffered handoff, callbacks and close in `c.clojure_core_async.channels_and_go`. |
| `go`, `<!`, `>!` | Shared compiler/bootstrapping CPS rewrite at the positions above | Active. Verify nested suspension, left-to-right operand evaluation, loops and closing the result channel in the same case. |
| Additional buffer policies and blocking `alts!!` | **Planned** library operations. Selection requires a shared commit point across candidate ports. | Add differential cases for buffer overflow, default selection, a single winning port and cleanup of losing operations. |
| Parking `alts!` and unsupported `go` positions | **Planned** compiler support. The selected operation resumes the suspended expression. General positions require an expanded continuation transform or a state machine. | Add differential cases for suspension and resumption with live locals, exceptions and cleanup. |

A channel accepts non-nil values. A closed channel rejects new puts. Takes
can still drain buffered values and previously queued puts, then yield nil.
Nil is also how a closed result channel reports that a `go` body produced no
value. Carrying nil as channel data would make those cases indistinguishable.

**Planned** with the structured scheduler in
[#60](https://github.com/EwertonDCSilv/clojure-compiler/issues/60), cancellation
withdraws a task's pending registrations. An operation that has committed keeps
its result. An operation withdrawn first must neither transfer a value nor
resume the cancelled task. An `alts` selection must withdraw every losing
registration, even when its enclosing task is cancelled. Closing a shared
channel is an independent operation owned by its caller. A cancellation test
must cover both orders of cancellation and commit for pending puts and takes.

The [Pedestal interceptor chain fixture](../../tests/conformance/level-d-pure-libraries/pedestal/interceptor-chain/case.toml)
runs the pinned, unmodified external library and exercises `go-async`. Run
`make compatibility` to verify it alongside the channel fixture. The JVM
comparison uses the oracle dependencies recorded in the fixtures. Future
capabilities remain **Planned** until their differential cases are active.

## Alternatives

- **Native threads now.** Faithful, but every collection, atom and the GC would
  need thread safety first; that is the step-8 problem and far beyond step 5.
- **Compile the upstream core.async source.** Its `go` macro depends on
  `tools.analyzer.jvm`, and channels use `java.util.concurrent` locks and
  executors; neither is available natively.
- **Reject `go`; provide only `take!`, `put!`, `chan`.** Enough for `chain.clj`,
  but `impl.clj` uses `go` with `<!` in `wrap-handler`, so the unchanged
  namespace would still not compile.
- **Run `go` bodies eagerly at creation.** Simpler, but a `<!` on an empty channel
  would have to block or fail at once, and the order of effects would differ
  from the JVM, where `go` returns before its body runs.
- **Generators/stackful coroutines in the C runtime.** Would support `<!` in any
  position, but adds stack switching, which conflicts with the shadow-stack GC
  roots and the exception unwinding of the runtime.

## Consequences

- `io.pedestal.interceptor`, `.impl` and `.chain` can compile unchanged; the
  step-5 `core.async` blocker closes after #369.
- Asynchronous interceptor chains run deterministically and finish at the next
  yield point; servers (step 6) must call a yield point from their loop.
- Unsupported `<!` positions fail at build time rather than at run time.
- Programs that rely on real parallelism or timeouts still fail explicitly until
  step 8.
