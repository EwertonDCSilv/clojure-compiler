# ADR-0020 — Execute selected Java code through an opt-in host bridge

- Status: **Proposed**; acceptance requires review and the spike below. No runtime,
  ABI, build or compatibility contract changes merely by publishing this document.
- Date: 2026-12-04
- Tracking: [#249](https://github.com/EwertonDCSilv/clojure-compiler/issues/249),
  child of epic [#206](https://github.com/EwertonDCSilv/clojure-compiler/issues/206).
- Related: [#248](https://github.com/EwertonDCSilv/clojure-compiler/issues/248)
  (basic JDK classes implemented natively),
  [ADR-0019](0019-upstream-pedestal-source-and-native-provider.md) (original
  Pedestal source over a native provider).

## Context and evidence

The compiler produces native executables with a precise, non-moving, single-threaded
collector and a shadow stack ([MEMORY_MODEL](../MEMORY_MODEL.md)). No JVM is linked,
loaded or required. A Java class reference in source is a build error today
(`função não resolvida: StringBuilder.`).

Clojure libraries use the host in two different ways, measured on the
[pinned Pedestal corpus](../../tests/upstream/pedestal/0.8.2-beta-10/README.md)
(44 sources, 58 imported Java types):

1. **Basic JDK classes** — `String`, `StringBuilder`, exceptions, number parsing,
   `System`, `java.io` streams, URL encoding. Their used surface is small (about 60
   distinct members) and their semantics are specified. Epic #248 implements them
   natively, without a JVM.
2. **Third-party Java libraries** — slf4j (`LoggerFactory/getLogger`, `MDC`),
   OpenTelemetry (`OpenTelemetry/noop`, span builders) and HTTP-Kit
   (`AsyncChannel`). Reimplementing them is not reasonable. Pedestal reaches most
   of them through protocols (`LoggerSource`, `LoggingMDC`, `TracingSource`,
   `MetricSource`) that native providers can implement (ADR-0019), but some call
   sites invoke the Java API directly, and other libraries offer no protocol
   boundary at all.

Epic #206 asks for a bounded way to execute such Java code **without rewriting it**,
and requires this ADR to state whether a JVM is required and what stays native.

## Options

| Option | Rewrites needed | JVM at runtime | Main costs |
| --- | --- | --- | --- |
| A. Native providers only (current direction) | Provider per protocol | No | Cannot run Java APIs without a protocol boundary |
| B. Embedded JVM through the JNI Invocation API | None | Yes (installed JRE or bundled runtime) | JVM startup and memory; two heaps; handle lifetime; thread attachment |
| C. JVM sidecar process with message passing | None for data APIs | Yes, in another process | No shared object identity; serialization of every call; process supervision |
| D. GraalVM Native Image shared library (`--shared`, C entry points) | Entry-point shims per used API | No (embedded isolate) | GraalVM toolchain at build time; closed-world reflection configuration; second GC heap; binary size; per-library build effort |
| E. In-house bytecode translation or interpreter | None in principle | No | Requires a JVM class library and runtime semantics; equivalent to building a JVM; out of proportion |

Criteria: preserve JVM-free default builds; execute unmodified Java with real
semantics; keep the native collector's invariants; keep builds offline and
reproducible; diagnose rather than silently degrade; bounded implementation effort.

## Proposed decision

1. **Default builds stay JVM-free.** A build without the bridge neither contains nor
   requires a JVM, and a Java class reference keeps failing at build time, unless
   #248 implements that class natively. Basic JDK classes are never routed through
   the bridge.
2. **The bridge is an explicit opt-in per build.** Enabling it is a visible build
   option (named in the first implementation slice) that records the Java
   dependencies used. Nothing enables it implicitly.
3. **Specify one backend-neutral bridge contract** before any backend:
   - **Java references** are a new opaque runtime value type holding a backend
     reference (for example a JNI global reference). Native code never reads Java
     memory directly.
   - **Conversions copy values** at the boundary: nil, booleans, 64-bit integers,
     doubles, strings (UTF-8 ⇄ UTF-16), byte arrays and keywords as strings.
     Persistent collections are copied into Java collections on demand, never
     shared. Java objects never hold pointers into the native heap, so the two
     heaps cannot form cross-heap cycles.
   - **Calls** cover constructors, static and instance methods and field reads by
     name. Overloads are resolved by arity and runtime argument types at the call;
     results are cached per call site. An ambiguous or missing member is a
     catchable error, never a guess.
   - **Exceptions** thrown by Java become catchable `ex-info` values with
     `{:kind :java-exception :class "..." :message "..."}` and the original
     reference available for rethrow. Native exceptions crossing into Java are out
     of scope for the first slice.
   - **Lifetime**: a Java reference is released explicitly (`with-open`-like
     `close`) or when the collector sweeps its native handle. The sweep-time release
     only reclaims backend references; correctness never depends on it. This is a
     bounded exception to the "no finalizers" rule and requires a matching
     [MEMORY_MODEL](../MEMORY_MODEL.md) update on acceptance.
   - **Threads**: the runtime is single-threaded; only the main thread is attached.
     Java callbacks into Clojure functions (listeners, handlers) and Java-created
     threads calling native code are out of scope until #49.
   - **Dependencies** come from a pinned lock (coordinates, versions, SHA-256), as in
     the Pedestal corpus manifest. Builds never resolve from the network; the
     classpath is recorded in the build output.
   - **Diagnostics** stay in Portuguese and name the class, member and arity.
4. **First backend: B (JNI Invocation API).** It executes unmodified Java with full
   JVM semantics (reflection, class loading, threads inside Java) and needs the
   least compiler work: calls lower to runtime functions that use JNI. Its cost — a
   JVM at runtime — is accepted only because the bridge is opt-in.
5. **Candidate second backend: D (GraalVM Native Image shared library)**, for
   deployments that need Java code without an installed JVM. It is evaluated only
   after B, by its own spike: closed-world configuration effort, build time, binary
   size and the second heap's memory behavior.
6. **Rejected:** E (a JVM-sized effort) and C as the primary design (no object
   identity; only suitable for coarse data APIs). C remains available as a future
   isolation mode if a use case needs fault isolation.

## Acceptance spike

Before this ADR is accepted, a time-boxed spike on a separate branch must show, for
backend B:

- calling `org.slf4j.LoggerFactory/getLogger` and logging through the pinned
  `org.slf4j:slf4j-simple` 2.0.17 from compiled Clojure, with the expected output;
- a static call, a constructor, an instance call with overloads, a field read and a
  Java exception caught as `ex-info`, each compared with Clojure/JVM 1.12.5;
- Java references surviving and being released under `CLJN_GC_STRESS=1`, with
  sanitizers clean on the native side;
- a default build of the same program without the bridge still failing with the
  current diagnostic, and the native benchmark artifacts unchanged;
- measured startup time, resident memory and binary size with and without the bridge.

## Consequences

- Libraries without a protocol boundary become usable without rewrites, at the cost
  of a JVM dependency for the programs that opt in.
- The runtime gains a new value type, a release hook in the collector's sweep and a
  backend ABI; each is a separate, gated slice of at most 8 story points under #206.
- Pedestal's target application stays on native providers (ADR-0019); the bridge is
  a fallback for code that cannot be served natively, not a replacement for #248.
- Performance-sensitive paths should avoid the bridge: every call crosses JNI and
  converts values by copy.

## References

- [MEMORY_MODEL](../MEMORY_MODEL.md): collector, roots and the finalization rule.
- [RUNTIME_SPEC](../RUNTIME_SPEC.md): runtime value types and ABI conventions.
- Java Native Interface Specification, "The Invocation API" (Oracle).
- GraalVM Native Image documentation, "Build a Native Shared Library".

No book section informed this decision; it is an integration and deployment trade-off
rather than a compiler algorithm.
