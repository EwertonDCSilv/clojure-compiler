# ADR-0024 — Compile dependencies transitively; cross into the JVM only at Java code

- Status: **Proposed**. The maintainer adopted the strategy on 2026-12-07. Accepting
  this document is what fixes the contracts below. Until then, no build,
  runtime, ABI or compatibility contract changes because it was published.
- Date: 2026-12-07
- Tracking: [#439](https://github.com/EwertonDCSilv/clojure-compiler/issues/439),
  child of epic [#206](https://github.com/EwertonDCSilv/clojure-compiler/issues/206).
- Refines [ADR-0019](0019-upstream-pedestal-source-and-native-provider.md) item 6.
  For a Java-backed dependency, it adds JVM interop as a third option, beside a
  native contract and staying blocked.
- On acceptance, supersedes the parts of
  [ADR-0020](0020-java-code-execution-bridge.md) that it restates: the bridge
  granularity, JVM start, callbacks and diagnostics. ADR-0020's value
  conversions, exception mapping, reference lifetime and acceptance spike
  remain in force unless this document changes them.
- Keeps [ADR-0021](0021-native-host-class-registry.md) unchanged. Registered
  basic JDK classes are always native and never cross into the JVM.

## Context and evidence

The compiler builds a program from its entry file and the namespaces it finds
under `--source-path` directories. It compiles them natively, together with
the compiler-owned `clojure.*` namespaces. It has no dependency resolver.
Library sources reach the build only when someone copies them into a source
directory, as the pinned Pedestal corpus does for its audit.

The step-6 measurement (#428, #429) shows how dependencies divide:

| Dependency | Written in | What it needs from the host |
| --- | --- | --- |
| Pedestal, `ring-core`, `ring-codec`, `clj-commons/pretty` | Clojure | Basic JDK classes (ADR-0021) and compiler gaps (#430–#435) |
| `transit-clj` | Clojure | The Java library transit-java (with Jackson and msgpack) |
| `ring.middleware.multipart-params` | Clojure | The Java library commons-fileupload2 and commons-io |
| `io.pedestal.telemetry.*` | Clojure | The OpenTelemetry Java API |
| HTTP-Kit | Clojure and Java | The JVM reference server (ADR-0019 item 5) |

The Clojure layers of all of these can compile natively. Only the Java
libraries underneath cannot. Under ADR-0019 item 6 alone, each of those
libraries would need a native reimplementation, or its whole namespace
subgraph would stay blocked.

## Decision

### 1. Transitive compilation

The build compiles every namespace reachable from the entry points, through
`:require`, `:use` and the `ns` macros, as long as its source is in a supported
Clojure dialect (`.clj` or `.cljc` with `:clj` selected). Main code,
libraries and transitive dependencies are treated the same. Compiled
namespaces share the program's single native image, symbol table and
collector.

### 2. Dependency resolution

- Dependencies are declared in a **lock** that records coordinates, versions,
  archive and POM SHA-256 hashes, and the dependency edges. The lock schema
  generalizes the Pedestal corpus manifest.
- Producing the lock may use a JVM resolver; that is a separate, explicit
  command.
- A build reads only the lock and a local artifact cache. It never uses the
  network.
- The resolver maps each namespace to the archive entry that provides it, after
  verifying the archive hash. Source directories (`--source-path`) take
  precedence over archives. A namespace found in two archives is a build error
  that names both.
- The namespace graph records requires, aliases, `:refer` lists, imports and
  cross-namespace references.
- A worklist visits each namespace once, so the graph search terminates. A
  require cycle is an error, as on the JVM.

### 3. Boundary classification

Each namespace and each imported class receives exactly one class, with a
reason:

| Class | Meaning |
| --- | --- |
| `native` | Clojure source that compiles natively |
| `native-stdlib` | A compiler-owned namespace (`clojure.string`, `clojure.java.io`, ...) |
| `host-registry` | A JDK class implemented natively by ADR-0021 |
| `jvm-interop` | A Java class outside the registry (from a JAR or the JDK), or a JVM-only feature: `gen-class`, `proxy` of a class, runtime `eval` or `load`, Java class loading |
| `compiler-gap` | Clojure source that should be native but hits an unsupported construct |

The boundary is placed only at Java code or JVM-specific resources.

A `compiler-gap` is a defect to fix in the compiler. It never silently falls
back to the JVM. The build fails with the construct's diagnostic and the
dependency path to it.

A class registered in ADR-0021 is never routed through the JVM, even when its
JAR is on the classpath.

### 4. Java interop

- Clojure code stays native up to the Java member call. `(Foo. ...)`,
  `(.m obj ...)`, `(Foo/m ...)`, field reads, `instance?` and `catch` on
  `jvm-interop` classes lower to bridge runtime calls.
- Java objects are opaque native handles.
- Values are converted at the boundary as ADR-0020 §3 specifies:
  - scalars and strings are copied;
  - native persistent collections are copied into Java collections on demand;
  - Java objects never hold native heap pointers.
- Overloads are resolved by arity and runtime argument types, and cached per
  call site. A missing or ambiguous member is a catchable error that names the
  class and member.
- **Callbacks** are in scope. When native code passes a function, or a
  `reify`/protocol implementation of a Java interface (for example transit
  `WriteHandler`), the bridge creates a Java proxy whose methods call back into
  native code. Callbacks run only on the main native thread. A Java-created
  thread that calls native code gets a catchable error until #49 defines
  threads.
- **Streams**: a native stream passed where Java expects an `InputStream` or
  `OutputStream` becomes an adapter that reads or writes it through callbacks.
  A Java stream returned to native code is wrapped as a native stream view.
- Exceptions cross both ways. A Java exception becomes `ex-info` with
  `{:kind :java-exception :class ... :message ...}` (ADR-0020), and a native
  exception thrown inside a callback is rethrown in Java as a `RuntimeException`
  that carries it.

### 5. Hybrid execution and on-demand JVM start

- A program with no `jvm-interop` reference contains no bridge code and no JVM
  dependency. This is the default for every application that compiles
  entirely natively.
- A program with interop links a small bridge runtime that loads the JVM
  library (`libjvm`) dynamically on the **first bridge call**. The JVM is
  located through a configured path, else `JAVA_HOME`, and runs with the
  classpath recorded at build time from the lock.
- An execution that never reaches a bridge call never starts the JVM. For
  example, a Pedestal server that never receives a transit request never
  starts it.
- If the JVM cannot be found or started, the bridge call throws a catchable
  error, and the rest of the program keeps working.
- Interop is opt-in per build (`--jvm-interop`, named by the first slice). If a
  build needs interop without the flag, it fails and lists each `jvm-interop`
  class with the namespace and form that reaches it.

### 6. Optimization

- Native code paths keep their current code generation, rooting and
  performance. Interop adds no cost to code that does not cross it.
- Bridge calls use cached method and field identifiers.
- Prefer native contracts for small, hot APIs. An ADR-0021 class, or a
  compiler-owned namespace such as the native slf4j provider, stays preferred
  over interop when its contract is specified and measured.
- Benchmark artifacts of programs without interop must stay byte-identical.

### 7. Diagnostics

`build --dependency-report FILE` writes, for every namespace and imported
class:

- its class;
- its archive, or source directory;
- the first form or member that decided the class.

A summary line counts native, stdlib, registry, interop and gap entries.
Messages stay in Portuguese, and every interop decision names its reason.

### 8. Semantic compatibility

- Macros of every compiled dependency expand at build time in the namespace
  interpreters (ADR-0004, #212, #213).
- Protocols and multimethods may dispatch on `jvm-interop` handles through
  their Java class and its hierarchy, queried through the bridge.
- `extend-protocol` to a Java class is allowed when the class is `jvm-interop`.
- Exceptions, `with-open` on Java resources and `finally` keep their native
  rooting and unwinding contracts.
- Differences that remain are documented per slice: for example, identity is
  not preserved for collections copied across the boundary.

## Alternatives

- **Native contract for every Java library** (ADR-0019 item 6 alone): JVM-free,
  but it reimplements transit-java, commons-fileupload2 and OpenTelemetry. That
  is broad and duplicative work.
- **Whole namespaces executed in the JVM**: avoids per-member conversion, but
  it needs Clojure itself inside the JVM, splits one program into two Clojure
  runtimes, and contradicts the native-first goal.
- **Always start the JVM when interop is linked**: simpler, but every server
  pays JVM start and memory even when it never crosses the boundary.

## Consequences

- Plain-Clojure dependencies become native by default. Their compiler gaps
  become the work queue, as #428–#435 already show for Ring.
- Tasks #436–#438 were re-scoped on 2026-12-07. They no longer specify
  native reimplementations of transit and multipart:
  - transit-clj and the Ring multipart namespace compile natively;
  - transit-java, commons-fileupload2 and commons-io are `jvm-interop`
    unless a measured native contract is preferred.
- The runtime gains:
  - a handle value type;
  - a sweep-time release of handles, the bounded finalization exception of
    ADR-0020;
  - dynamic loading and the callback trampolines.

  Each is a separate gated slice of at most 8 points, with sanitizer and GC
  stress evidence.

## Acceptance spike and slices

The ADR-0020 spike, extended as
[#437](https://github.com/EwertonDCSilv/clojure-compiler/issues/437), must show:

- transit-clj compiled natively writing and reading `:json` through
  transit-java;
- a callback through a reified `WriteHandler`;
- a native `OutputStream` adapter;
- the JVM not started by a program that does not call the bridge;
- startup time, resident memory and binary size with and without interop.

**Planned** slices, registered under #206. Implementation starts after
acceptance.

1. Dependency lock and offline resolver
   ([#440](https://github.com/EwertonDCSilv/clojure-compiler/issues/440)).
2. Transitive build from the lock's archives
   ([#441](https://github.com/EwertonDCSilv/clojure-compiler/issues/441)).
3. Boundary classification and `--dependency-report`
   ([#442](https://github.com/EwertonDCSilv/clojure-compiler/issues/442)).
4. Java handles and on-demand JVM start
   ([#443](https://github.com/EwertonDCSilv/clojure-compiler/issues/443)).
5. Calls, conversions and exceptions
   ([#444](https://github.com/EwertonDCSilv/clojure-compiler/issues/444)).
6. Callbacks and stream adapters
   ([#445](https://github.com/EwertonDCSilv/clojure-compiler/issues/445)).
7. Protocol and multimethod dispatch on Java handles
   ([#446](https://github.com/EwertonDCSilv/clojure-compiler/issues/446)).

The step-6 tasks are re-scoped under this strategy:

- [#436](https://github.com/EwertonDCSilv/clojure-compiler/issues/436) pins
  transit-clj and compiles its Clojure layer natively.
- [#438](https://github.com/EwertonDCSilv/clojure-compiler/issues/438) does the
  same for the Ring multipart namespace, with a `jvm-interop` boundary.

## References

- Cooper and Torczon, *Engineering a Compiler*, second edition, §2.4.3: the
  finite monotone worklist, already applied by the ADR-0019 inventory.
- Java Native Interface Specification, "The Invocation API" (Oracle).
