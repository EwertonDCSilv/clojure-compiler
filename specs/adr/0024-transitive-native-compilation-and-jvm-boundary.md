# ADR-0024 — Compile dependencies transitively; cross into the JVM only at Java code

- Status: **Proposed**. The maintainer adopted the strategy on 2026-12-07. Accepting
  this document is what fixes the contracts below. Until then, no build,
  runtime, ABI or compatibility contract changes because it was published.
- Date: 2026-12-07. Amended before acceptance on 2026-12-07: §4 now specifies
  generic member lowering, and the Consequences now limit registry growth.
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
- Keeps the [ADR-0021](0021-native-host-class-registry.md) contract unchanged.
  Registered basic JDK classes are always native and never cross into the JVM.
  New registrations are limited as the Consequences state.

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

#### Generic member lowering

Interop with a `jvm-interop` class needs no per-class code in the compiler. The
analyzer, codegen and runtime learn a fixed set of five bridge operations once.
Any class reachable from the recorded classpath then works through them. The
class and member names are string constants, and the arguments form a vector:

| Clojure form | Lowered form |
| --- | --- |
| `(Foo. a b)`, `(new Foo a b)` | `(__cljn-jvm-new "pkg.Foo" [a b])` |
| `(.m obj a)`, `(. obj m a)`, `(.. obj (m a))` | `(__cljn-jvm-call obj "m" [a])` |
| `(Foo/m a)` | `(__cljn-jvm-static "pkg.Foo" "m" [a])` |
| `Foo/FIELD` in value position | `(__cljn-jvm-field "pkg.Foo" "FIELD")` |
| `(instance? Foo x)`, `(catch Foo e ...)` | `(__cljn-jvm-instance? "pkg.Foo" x)` |

- **Instance calls.** The receiver's class is known only at run time. If the
  member name is registered by ADR-0021, its existing
  `__cljn-host-<member>-<n>` dispatcher keeps native receivers native and
  passes a Java handle to `__cljn-jvm-call`. If the name is not registered,
  the call lowers directly to `__cljn-jvm-call`.
- **Build-time class index.** The lock command, which may run a JVM (§2),
  also records a class index next to the lock, with its hash. For each public
  class on the recorded classpath and in the JDK, the index lists the
  constructor arities and the method and field names with their arities.
  The build reads the index offline.
  - A class found in neither the registry nor the index stays E0140.
  - A member absent at every arity stays E0141.
  - A member found at the right arity is resolved at run time.
- **Overload selection at run time.** The compiler ships a small Java class,
  `cljn.bridge.Invoke`, on the bridge classpath. It depends only on the JDK.
  It selects a member with the rules that `clojure.lang.Reflector` applies to
  reflective calls:
  - filter by arity;
  - match each parameter to the runtime class of its argument, widening and
    narrowing boxed numbers as Clojure does (for example, a `long` argument
    for an `int` parameter);
  - prefer the most specific candidate, found independently of the
    `getMethods()` order;
  - when none is the most specific, take the one exact for every argument (a
    `Long` for `long`), as `Compiler.getMatchingParams` prefers;
  - otherwise the call is ambiguous: the catchable
    `{:kind :jvm-ambiguous-member :class c :member m :candidates [...]}`, with the
    sorted signatures of the candidates no other subsumes, raised before any
    member runs (#598). Clojure's compiler rejects the same call with "More than
    one matching method found"; `Reflector` would pick by method order.

  Each lowered call site caches the selected JNI method ID, keyed by the
  receiver class and the argument classes.
- **Why not `clojure.lang.Reflector` itself.** `Reflector` reaches
  `clojure.lang.Compiler`, and through it the static initialization of
  `clojure.lang.RT`. Called from plain Java without Clojure loaded, it fails in
  that initializer. Loading Clojure first makes it work, but it boots the
  whole `clojure.core` inside the JVM: the second Clojure runtime that the
  Alternatives reject.

  Measured on 2026-12-07 with OpenJDK 21.0.9, Clojure 1.12.5, 3 runs. The
  workload creates a `SimpleDateFormat` and calls `format` once, in a fresh
  JVM.

  | Path | First call | Process wall time | Max RSS |
  | --- | --- | --- | --- |
  | `java.lang.reflect` | 30–32 ms | 0.06 s | 49 MB |
  | `Reflector` after loading Clojure | 317–380 ms | 0.36–0.42 s | 99 MB |

- **Runtime.** Every runtime keeps only the handle type and a small native
  entry point. That entry answers the handle tests used by `catch` and guarded
  calls without the JVM. One bridge fragment, `jvm_bridge.c`, implements the
  five operations, handles and conversions. Only builds with interop append it
  to the runtime translation unit (§5).
  - It loads `libjvm` with `dlopen` on the first operation.
  - A handle owns a JNI global reference, and the collector's sweep releases
    it (ADR-0020's bounded finalization).
  - Values cross as the table below shows (ADR-0020 §3, #596).
  - `str` of a handle calls `toString`. Printing follows the JVM
    `#object[...]` form.
  | Native → Java | Java → native |
  | --- | --- |
  | `nil` → `null`; booleans → `Boolean` | `null` → `nil`; `Boolean` → boolean |
  | fixnum → `Long`; byte → `Byte` | `Long`, `Integer`, `Short`, `Byte` in the fixnum range → fixnum |
  | double → `Double`; char in the BMP → `Character` | `Double`, `Float` → double; `Character` → char |
  | string → `String`; keyword → `String` of its text without the colon (`:a/b` → `"a/b"`) | `String` → string |
  | byte array → a new `byte[]` copy, whose writes are copied back after the call | `byte[]` → a new native byte array |
  | class name symbol → its `Class` (#604) | `Class` → its class name symbol (#604) |
  | handle → its object | anything else, including a `long` outside the fixnum range → handle |

  Any other native value, including a char outside the BMP, is
  `:jvm-unsupported-value` (#594). Decisions of #596:
  - **Byte array writes.** A copy alone would break APIs that fill their
    argument (`SecureRandom.nextBytes`, `InputStream.read(byte[])`). After each
    call, the bridge copies every byte array argument back, also when the call
    threw. Java code that keeps the array and writes to it later is not
    reflected.
  - **Wide longs.** Until #526/#528 give the runtime 64-bit integers, a `long`
    outside the fixnum range stays a `java.lang.Long` handle. It passes back to
    Java exactly, and `str` prints its digits, but `number?` is false and
    arithmetic on it throws `:jvm-unsupported-operation` (#602).
  - **Keyword text.** The namespace is kept, so distinct keywords stay distinct
    keys in a Java map.

  **Classes as values (#604).** An `:import`ed or package-qualified class name
  outside the registry evaluates to its class name symbol, as registered
  classes already do (`String` is `java.lang.String`). The bridge passes a
  symbol as the `Class` it names and returns a `Class` as its symbol, and
  `class` of a handle is that symbol. A class therefore has one native value:
  `(= (class h) ArrayList)`, `case` and `instance?` need no handle of
  `java.lang.Class`, and programs without interop are unchanged. A symbol that
  names no class is `:jvm-unsupported-value`. An unimported short name stays
  E0101, so a typo is not taken for a `java.lang` class.

  **Fields and beans (#603).** A member named `-f` is the public field `f`:
  `(.-f x)` and `(. x -f)` read it, and `(.f x)` falls back to it when `x` has
  no method `f`, as `Reflector` does. With `--jvm-interop`, `(set! place v)`
  on `(.-f x)`, `(. x -f)` or `Class/F` lowers to the one-argument call of
  `-f`, which stores `v`, coerced to a primitive field type, and returns it. A
  missing field throws "No matching field found"; a final field refuses the
  write. `bean` of a handle is an eager native map of the properties
  `java.beans.Introspector` finds; the JVM's bean is a lazy proxy.

  Java arrays other than `byte[]` stay handles (#597): the runtime has no typed
  arrays until #527. `alength`, `aget` and `aset` read and write them in place
  through `java.lang.reflect.Array`, so Java and native code see the same
  array, and the sequence functions read their items. `into-array`, `to-array`
  and `make-array` build them through the bridge, which also gives an explicit
  varargs argument, such as `(Paths/get "a" (into-array String ["b" "c"]))`.
  Without the bridge these three throw `:unsupported`.

- **Exceptions.** The spike throws a Java exception natively as a handle of
  the throwable itself, instead of the `ex-info` of §4. This keeps its class,
  identity and members (`.getMessage`).
  - `catch` of a `jvm-interop` class (for example
    `java.text.ParseException`) matches by hierarchy, through the bridge.
  - `catch` of a registered class (for example `Exception`) matches both
    native values and Java handles of that class.

  Acceptance decides between this and §4's `ex-info`. See the spike report.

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
- **A native emulation for each JDK class a dependency touches** (the #430
  draft for `java.util.Date` and `SimpleDateFormat`): JVM-free, but each class
  needs its own analyzer entries, runtime code and printing. Each emulation
  matches the JVM only for the patterns someone wrote. This is rejected for
  classes outside hot native paths.
- **Delegate overload selection to `clojure.lang.Reflector`**: exact JVM
  Clojure semantics, but it boots `clojure.core` inside the JVM. Generic member
  lowering records the measured cost.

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
- The ADR-0021 registry stops growing for convenience. A JDK class is
  registered natively only when one of these holds:
  - native code uses it on a hot path;
  - native values already represent it (strings, numbers, collections,
    native streams);
  - a measured native contract is preferred under §6.

  Any other JDK class is `jvm-interop` and uses generic member lowering.
  For example, #430 (`java.util.Date`, `SimpleDateFormat` for
  `ring.util.time`) was closed in favor of the bridge. A program that formats
  an HTTP date therefore starts the JVM on its first date call, and only then.

## Acceptance spike and slices

The ADR-0020 spike, extended as
[#437](https://github.com/EwertonDCSilv/clojure-compiler/issues/437), must show:

- transit-clj compiled natively writing and reading `:json` through
  transit-java;
- a callback through a reified `WriteHandler`;
- a native `OutputStream` adapter;
- a JDK class outside the registry (`SimpleDateFormat`) used through the five
  generic operations, with an overload, a field, `instance?`, a caught
  `ParseException` and a handle released by the collector;
- the JVM not started by a program that does not call the bridge;
- startup time, resident memory and binary size with and without interop.

### Spike report, part 1: generic member lowering (2026-12-07)

The spike branch `feature/437-jvm-generic-bridge-spike` implements the five
generic operations behind a build-time environment variable,
`CLJN_JVM_INTEROP`. It stands in for `--jvm-interop` and the class index. The
program `clojure-native-cli/tests/jvm_bridge_spike.rs` covers:

- `SimpleDateFormat`, `Date` and `TimeZone`;
- the field `Locale/US`;
- the overloaded `format`;
- `instance?`;
- a caught `ParseException` with `.getMessage`;
- 2000 short-lived handles.

Its output is byte-identical to Clojure 1.12.5 on the JVM:

- in a normal run and under `CLJN_GC_STRESS=1`;
- under UBSan with GC stress;
- under ASan with GC stress, run with `handle_segv=0` (the JVM owns SIGSEGV)
  and `detect_leaks=0` (the JVM is never destroyed).

Measured with OpenJDK 21.0.9 (wall time and max RSS: medians of 10 runs; size
of the binary):

| Program | Wall time | Max RSS | Binary |
| --- | --- | --- | --- |
| `hello`, default build | < 10 ms | 1.9 MB | 646,616 B |
| `hello`, bridge linked but never called | < 10 ms | 1.9 MB | 671,712 B (+3.9%) |
| date program, native with bridge | 85 ms | 65.1 MB | 684,848 B |
| date program, Clojure on the JVM | 490 ms | 103.5 MB | — |

`LD_DEBUG` shows that `libjvm` is loaded only by the program that reaches a
bridge operation.

A call loop measures the per-call cost. 200,000 `.getTime` calls cost about
2.5 µs each through the bridge, against about 1.2 µs for reflective Clojure
on the JVM. Both runs reach about 380 MB RSS, because the JVM's default heap
grows.

Findings and open questions:

1. The call-site cache is not implemented: the bridge selects the overload on
   every call. Caching the JNI method ID should remove most of the per-call
   cost.
2. Java exceptions are handles (see Exceptions above). `ex-message`,
   `ex-data`, `type` and `class` of a handle are not defined yet. Every Java
   result is a new handle, so `=`, `identical?`, hashing and `compare` ask the
   JVM (`equals`, `IsSameObject`, a consistent hash, `Comparable`) with
   Clojure's numeric categories (#601).
3. Collections are not converted. A native collection argument is the
   catchable error `:jvm-unsupported-value`. The bridge converts the receiver
   and every argument before it calls Java, so no Java code runs when one has
   no counterpart. The error names the first such operand: `:index` is its
   0-based argument position, or `:receiver`, and `:native-type` is a keyword
   such as `:vector`, `:map` or `:fn` (#594). In the other direction, a core
   operation that does not support a handle, such as `(+ big-decimal 1)`, throws
   the catchable `:jvm-unsupported-operation` with `:op` and the handle's
   `:class` (#602). `count`, `get`, `nth`, `contains?` and `empty?` read a
   handle through its `Collection`, `Map` or array interface, by the
   `clojure.lang.RT` rules (#600). `first` and `rest`, and so every sequence
   function, walk an `Iterable` or `Map` handle eagerly, a `Map` as `[k v]`
   vectors (#599).
4. The JVM runs with `-Xrs` and default heap options. Heap limits and
   build-time JVM options need a contract.
5. The bridge class is compiled with `javac` at build time and defined from
   embedded bytes. The binary therefore needs only `libjvm` at run time, but
   the build needs a JDK.

Still to demonstrate in #437: transit-clj with a reified `WriteHandler`
callback, a native `OutputStream` adapter, and slf4j.

*Implementation note (#459, 2026-12-08):* the maintainer promoted generic
member lowering to product ahead of the rest of this ADR.

- `build --jvm-interop` replaces the spike's environment variable.
- `--jvm-classpath` records the classpath, which `CLJN_JVM_CLASSPATH`
  overrides.
- Java exceptions arrive as handles, as the spike did.
- The open questions above (1, 3 and 4) and the build-time class index remain
  in #443/#444.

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
