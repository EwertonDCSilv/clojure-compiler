# ADR-0021 — Native host classes through a closed, compiler-owned registry

- Status: **Accepted** (2026-12-05, by the maintainer, with the string-unit
  reconciliation of §5). Contracts change only as each delivery slice lands.
- Date: 2026-12-04; accepted 2026-12-05
- Tracking: [#259](https://github.com/EwertonDCSilv/clojure-compiler/issues/259),
  first slice of epic [#248](https://github.com/EwertonDCSilv/clojure-compiler/issues/248).
- On acceptance, supersedes for the registered classes only: the Java interop rows
  of [COMPATIBILITY_SPEC](../COMPATIBILITY_SPEC.md) (classes, interop forms, Java
  exceptions in `catch`), the `new`/`.`/`..` row of
  [LANGUAGE_SCOPE](../LANGUAGE_SCOPE.md), and the "Sem interop Java" principle of
  [NATIVE_INTEROP](../NATIVE_INTEROP.md). Every other Java class keeps the current
  compile-error policy.
- Related: ADR-0020 (opt-in bridge for third-party Java code, proposed in #249),
  which this ADR never routes to.

## Context and evidence

The specifications exclude Java interop: `new`, `.`, `..`, `Class/member` and Java
classes are compile errors with a suggestion of a native API. In practice the
compiler does not yet reach that diagnostic; a constructor call reports
`função não resolvida: StringBuilder.` (E0101), and the analyzer has no interop
forms at all. `catch` accepts one clause and ignores its class.

Unchanged Clojure library source nevertheless calls a few basic JDK classes
directly. In the pinned Pedestal corpus, `(StringBuilder.)` is the first build gap of
19 of the 40 failing sources, and about 60 distinct members follow (`.length`×9,
`.append`×8, `.toString`×4, `.charAt`×3, `.substring`, `.indexOf`, `.getMessage`,
`.getCause`, `.getStackTrace`, `Math/floorDiv`, `Long/parseLong`, `System/getenv`,
`AtomicLong`, `java.io` streams, `URLEncoder`; inventory in #248). The pinned
sources cannot be edited, and these classes have specified, self-contained
semantics that do not need a JVM.

Runtime facts that constrain the design: strings are immutable UTF-8 byte arrays
(`T_STR`); characters are immediates holding a code point (a 32-bit payload, so a
surrogate code point is representable even though valid UTF-8 cannot encode it);
the collector is precise, non-moving and single-threaded and
avoids finalizers ([MEMORY_MODEL](../MEMORY_MODEL.md)); `extend-type` maps a few
type names to dispatch codes (`key_for` in `clojure-analyzer/src/top_level.rs`).

## Proposed decision

1. **A closed registry.** A compiler-owned table lists each supported host class
   by fully qualified name (`java.lang.StringBuilder`), its short names
   (`java.lang.*` is implicitly imported; others need `:import`), its constructors
   and static members by name and arity, its instance methods by name and arity,
   its supertypes, and the runtime type it maps to. The registry is data in one
   analyzer module; it grows only through issues of epic #248, each with
   differential tests. There is no reflection and no class loading.
2. **Recognized forms.** The analyzer lowers `(Class. args)`, `(new Class args)`,
   `(Class/method args)`, `Class/FIELD`, `(.method target args)`,
   `(. target method args)` and `(.. target steps)` to calls of internal host
   functions (`__cljn-host-*` runtime primitives or compiled stdlib functions).
   Type hints (`^String`, `^long`) stay optional and never change results.
3. **Build-time checks.** A class or static member outside the registry, or an
   instance method name that no registered class defines with that arity, is a
   build error with span, in Portuguese, under new codes (E0140 unsupported host
   class, E0141 unsupported host member). A class only named in `:import` is not an
   error until used.
4. **Runtime dispatch for untyped receivers.** Upstream code rarely hints its
   receivers, so `(.length x)` lowers to one generic host function per
   `(method, arity)`, which dispatches on the receiver's runtime type among the
   registered classes that define it. An unsupported receiver throws a catchable
   `ex-info` `{:kind :unsupported-host-call :member "length" :type "<runtime type>"}`
   where the JVM would throw `IllegalArgumentException`; the message names both.
   A later slice may select the implementation statically when a hint or the IR
   proves the type; results must not differ.
5. **Representations.**
   - `String` is the existing string type, and **one index unit holds everywhere:
     the UTF-16 code unit**, as on the JVM. `String` members (`length`, `charAt`,
     `substring`, `indexOf`, ...) and the Clojure-level operations (`count`, `nth`,
     `get`, `subs`, `clojure.string/index-of`, string seqs) agree, so
     `(subs s 0 (.length s))` and `(count s)` behave as on the JVM for every text.
     This reconciles #216, delivered with scalar-value indices, through #322.
   - `String.trim()` removes edge units through U+0020 and reuses an unchanged
     receiver (#844).
   - Strings are stored as generalized UTF-8 (WTF-8): valid UTF-8, plus the 3-byte
     encoding of an unpaired surrogate. A character outside the BMP is one 4-byte
     sequence counting two units; indexing either unit yields the corresponding
     surrogate Char, its seq yields both halves, and `subs`/`substring` may split
     the pair. String building (`str`, concatenation, `StringBuilder.append`) joins
     an adjacent high/low surrogate pair into the 4-byte sequence, so
     `(apply str (seq s))` round-trips and equality and hashing see one
     representation (the WTF-8 concatenation rule). Writing an unpaired surrogate
     to a UTF-8 stream emits `?`, as the JVM's encoder does. Positions convert in
     O(n) with an ASCII fast path.
   - `StringBuilder` is a new mutable runtime type whose contents live in a
     GC-managed byte array that is replaced when it grows (rooted across the
     allocation), so no finalizer or malloc ownership is needed. `toString` copies.
     *Implementation note (#324):* the builder (`T_SBUILDER`,
     `runtime/97_string_builder.c`) instead owns a malloc'd buffer that the sweep
     frees, as strings, byte arrays and writers already do since #223. `append`
     then allocates no GC object, so it needs no rooting and is not a safepoint;
     only the constructor and `toString` allocate.
   - The `Throwable` hierarchy (`Throwable` → `Exception` → `RuntimeException` →
     `IllegalArgumentException`/`IllegalStateException`, plus `ExceptionInfo`) is a
     registry hierarchy over the runtime's exception values, with class name,
     message, cause and data. `getStackTrace` returns an empty Object[] (#1292);
     `StackTraceElement` values can be constructed and read but native frames are
     not reported. `catch` clauses match by this hierarchy, which closes the
     single-catch-all limit.
     *Implementation note (#325):* throwables and `StackTraceElement` are `T_HOST`
     objects (`runtime/98_host_objects.c`): a class name symbol plus four slots
     that the compiled core assigns per class, so `ex-info` now returns a real
     `clojure.lang.ExceptionInfo` instead of a tagged map. The Throwable classes
     share one constructor family (`__cljn-host-new-throwable-<n>` receives the
     class symbol). `catch` of `Throwable` catches every value; values thrown
     directly have no class and are also selected by `Exception`.
     *Implementation note (#357):* a `catch` name outside the registry is E0140
     at the class symbol. `cljn.io/IOException` is an explicit mapping, not a
     class: it selects exactly the values thrown directly, which are the native
     I/O error maps of IO_SPEC. The former `E`/`T` placeholders became
     `Throwable`.
   - `Integer`/`Long`/`Boolean`/`Math`/`System` statics map to runtime functions
     over 64-bit fixnums and doubles; `int` and `long` are the same native integer.
   - `AtomicLong` is a mutable box with the single-threaded runtime's semantics.
     *Implementation note (#326):* it is a `T_HOST` object whose single slot is
     written by `__cljn-host-object-set!`. Static members lower to
     `__cljn-host-<Class>-<member>-<n>`; `Long/parseLong` accepts the 63-bit
     fixnum range, narrower than the JVM's long. Short names outside `java.lang`
     resolve through the namespace's `:import`, which also applies to `catch`.
   - `java.io`/`java.nio` streams are views over existing `cljn.io` handles
     (`T_WRITER`, `T_READER`, byte buffers); they add no new file ownership rules.
     *Implementation note (#327):* `URLEncoder/encode` and `URLDecoder/decode`
     are compiled-core statics over UTF-16 units, UTF-8 only, with the JDK's
     escape errors and malformed-input replacement. The stream views moved to
     #413, with the Ring body of roadmap step 6.
6. **Type names.** `instance?`, `extend-type`, `extend-protocol` and `catch` resolve
   registered class names and the `clojure.lang.*` names in the inventory
   (`Keyword`, `Symbol`, `IPersistentMap`, `ExceptionInfo`, `PersistentQueue`, ...)
   to runtime types through the same registry, replacing the ad hoc table in
   `key_for`.
7. **What stays out.** Third-party Java classes (slf4j, OpenTelemetry, HTTP-Kit)
   never enter the registry; they are served by native providers behind Pedestal
   protocols (ADR-0019) or by the opt-in bridge of ADR-0020. `proxy`, `gen-class`,
   `reify` of Java interfaces, reflection, arrays of arbitrary types and threads
   remain outside this ADR.

   *Proposed amendment (#367), pending maintainer acceptance:* the unchanged
   `io.pedestal.log` source imports `org.slf4j.Logger`, `LoggerFactory`, `MDC` and
   `org.slf4j.spi.MDCAdapter`, extends its protocols to `Logger` and
   `MDCAdapter`, and calls `LoggerFactory/getLogger` and `MDC/getMDCAdapter`, so
   those names must resolve for the namespace to compile. Branch
   `feature/367-slf4j-provider` resolves them through registry entries whose
   members are the ADR-0019 native provider, written in the compiled core: it
   reproduces the pinned reference provider slf4j-simple 2.0.17 (the
   `[main] LEVEL name - message` stderr format, default level info, the no-op
   MDC adapter) rather than any slf4j code, with the threshold read from the
   `CLJN_LOG_LEVEL` environment variable. Only these four slf4j names are
   registered; other third-party classes remain outside the registry.

   *Proposed amendment (#1299), pending maintainer acceptance:* specter 1.1.4
   ships one Java class in its own sources, `com.rpl.specter.MutableCell`
   (a one-argument constructor, `get` and a void `set`), which its `:clj`
   branch imports for the macro `path` and its navigators. The compiler
   compiles no Java source, so the class is a registry entry whose members the
   compiled core implements as the `AtomicReference` box, in both engines.
   Third-party classes from other jars remain outside the registry.

## Delivery after acceptance

Each slice is an issue of at most 8 story points under #248, with Red differential
fixtures against Clojure/JVM 1.12.5, GC-stress runs and sanitizers for new runtime
types:

0. One UTF-16 index unit with WTF-8 strings (#322), before the `String` members.
1. Registry, interop-form lowering, E0140/E0141 and the generic dispatch skeleton,
   with `String` `length`/`charAt`/`substring`/`indexOf` as the first members (#323).
   *Implementation note (#419):* `startsWith` (with and without offset) and
   `endsWith` compare UTF-16 units like `regionMatches`; a non-string argument or
   a non-integer offset throws `:unsupported-host-call` instead of
   NullPointerException or ClassCastException.
   *Implementation note (#434):* `replace` takes two chars or two strings (a mix
   throws `:unsupported-host-call`), `replaceAll` uses the native regex engine
   with `$n` replacements, and `toLowerCase`/`toUpperCase`/`equalsIgnoreCase`
   map ASCII letters only. `Long/valueOf` parses like `Long/parseLong`.
2. Mutable `StringBuilder` (`append`, `length`, `toString`, `capacity`) (#324).
   `deleteCharAt` and `setLength` edit the buffer in UTF-16 units (#838).
   Native `java.util.LinkedList` supports the zero-argument constructor,
   `addAll(int, Collection)` on native vectors, seqs, sets or LinkedLists,
   `remove(int)`, and a snapshot sequence view (#840).
3. `Throwable` hierarchy, class-based `catch`, `getMessage`/`getCause`/
   `getStackTrace`/`StackTraceElement` (#325).
4. Number and `System` statics; `AtomicLong` (#326).
5. Registry-driven `instance?`/`extend-type` names, including `clojure.lang.*` and
   imported record names (#321).
   *Implementation note (#358):* class values are fully qualified class name
   symbols, as `type` returns them; they support class-name equality and display,
   but do not have JVM Class identity or reflection. Records keep their name
   keyword, maps/sequences/functions keep the native interface names reported by
   `type`, and `.getClass` on nil returns nil. `java.lang.Class` members read the
   name and the single `java.lang.Thread` is a `T_HOST` object. Its display text
   is fixed and its stack trace is empty.
   *Implementation note (#321):* `clojure.lang` interfaces are not registry
   entries; `clojure-analyzer/src/type_names.rs` maps each one onto the native
   predicate or dispatch key of the values implementing it, and only the
   Throwable family and other registered classes go through the registry.
   *Implementation note (#417):* `type` names the concrete map and set classes
   (`PersistentArrayMap`, `PersistentHashMap`, `PersistentTreeMap`,
   `PersistentHashSet`, `PersistentTreeSet`). The superclasses and interfaces of
   the classes `type` reports are class values, from a parent table generated
   from Clojure 1.12.5 on JDK 21 (`runtime/105_class_hierarchy.c`); multimethods
   and a run-time `instance?` compare class names through it, as `isa?` does.
   *Implementation note (#810):* `(Object.)` and `(new java.lang.Object)` construct
   fresh native objects that compare by identity. Their text uses the class name
   and omits the JVM identity hash suffix.
6. `java.io`/`java.nio` stream views over `cljn.io`; then URL encoding and, after
   a native regex engine, `Pattern` (#327).
   *Implementation note (#413):* the `java.io` byte-stream views are registered in
   `clojure-analyzer/src/host_classes/java_io.rs` and specified in IO_SPEC. They
   are the native handles themselves, apart from the PushbackInputStream host
   object. `InputStreamReader` decodes eagerly, and only UTF-8 is supported.
   *Implementation note (#422):* `java.nio.ByteBuffer` and `Channels` over those
   streams are registered in `host_classes/java_nio.rs`. Buffers are heap-only
   host objects, without byte order or marks.
   *Implementation note (#432):* `PipedInputStream`/`PipedOutputStream` are a
   single-threaded pipe (IO_SPEC), `String.getBytes` returns UTF-8 bytes and
   accepts only a UTF-8 charset name, and `java.util.concurrent.ExecutionException`
   is the Throwable that `deref` of a failed `future` throws.
   *Implementation note (#431):* `java.io.File` is a host object over a native
   path with the members Ring uses (IO_SPEC). `java.io.Closeable` is not a
   registry entry: `instance?` maps it to a predicate over the closeable native
   values in `type_names.rs`.
   *Implementation note (#452):* a JVM `byte[]` is the native bytes value:
   `byte-array`, `aget`, `aset` and `alength` are compiled-core functions,
   `aset` mutates in place through `cljn_bset`, and `aget`/`seq` read signed
   `java.lang.Byte` items. `Charset/forName` supports only UTF-8 (a shared
   `sun.nio.cs.UTF_8` host object; other names throw
   `UnsupportedCharsetException`), `(String. bytes charset)` decodes UTF-8 with
   replacement, `Integer/valueOf` takes a radix and `.byteValue` truncates. The
   `java.util.Base64` basic encoder and decoder follow the JDK's padding rules and
   messages (`host_classes/java_util.rs`).
   *Implementation note (#453):* `StringTokenizer` is a host object over a
   string, a delimiter set and a position; `(MapEntry. k v)` is the native
   `[k v]` entry vector, so `map-entry?` is not provided; `String.contains`
   takes a string and `String.indexOf` also takes an integer code point.
   *Implementation note (#747):* `java.util.UUID` registers the static
   `randomUUID`, for `ring.middleware.session.memory`. It returns the `#uuid`
   host object (#91) of a version-4, IETF-variant UUID whose random bits come
   from `getentropy(3)`; the process terminates if the system supplies none.
   Since #896, `java.util.UUID` is an emulated JDK class that also registers
   `fromString`, which parses in the runtime (`98_host_objects.c`) with the
   reader's JDK 21 `#uuid` grammar.
   *Implementation note (#970):* `File/createTempFile` and `.toPath` extend
   `java.io.File`; the emulated `java.io.StringWriter` is the native string
   writer (class code 1025 in `105_class_hierarchy.c`), and the emulated
   `java.nio.file.Path` is a `sun.nio.fs.UnixPath` host object over a path
   with `java.nio.file.Files/delete` (IO_SPEC).
   *Implementation note (#1080):* `java.io.Writer` registers `.append` of a
   character or CharSequence (nil appends `"null"`) and of a CharSequence
   range `(.append w csq start end)`, which returns the writer for chaining and
   throws StringIndexOutOfBoundsException for bounds outside the text, as
   `String.subSequence` does.
   *Implementation note (#897):* the emulated `GregorianCalendar` is a host
   object over its field vector, its `TimeZone` and the cached instant; the
   compiled core computes instants with the hybrid Julian/Gregorian calendar of
   `#inst`. A computed instant survives `.setTimeZone`, and `.set` reads the
   stored fields in the current zone, as on the JVM. `TimeZone` holds an id and
   a fixed offset only, so region ids are rejected.

*Implementation note (#803):* `Character/digit`, `isDigit`, and
`isWhitespace` accept chars or signed 32-bit code point arguments. The
decimal digit blocks and Java whitespace characters were verified against
JDK 21.0.9. `digit` also accepts ASCII and fullwidth Latin letters and returns
`-1` for an invalid radix or digit. `Character/valueOf` returns a Native char
from a UTF-16-sized char input. Invalid argument types use
`:unsupported-host-call`.

On acceptance, slice 1 also rewrites the superseded specification rows.

The native reference classes support nominal tests and protocol dispatch for
`clojure.lang.IReference`, `IRef`, `IDeref`, `IBlockingDeref`, and `IPending`
(#1326). Atoms and Vars implement `IRef` and `IReference`. Namespaces implement
`IReference`. Volatiles implement `IDeref`, while delays implement `IDeref` and
`IPending`. Futures implement `IDeref`, `IBlockingDeref`, and `IPending`.

ArrayList supports the no-argument, nonnegative capacity and collection
constructors. Its transient vector grows on demand. `.size`, `.isEmpty`
and `.clear` take constant time. `.toArray` copies into an Object array
and indexed `.add` or `.remove` copies elements. Indexed `.get` and
`.set` access the transient directly. ArrayList instances implement List,
Collection, RandomAccess and Iterable. These operations cover the medley
transducer buffers (#1327).

Persistent collections, ArrayList snapshots and eductions expose read-only
Iterator objects (#1330). Exhausted `.next` throws NoSuchElementException.
`.remove` throws UnsupportedOperationException. `iterator-seq` memoizes
items lazily. String has no `.iterator` method on the JVM and raises
IllegalArgumentException in native code as well.

## Alternatives

- **Keep interop out and patch sources:** invalid evidence for the pinned corpus
  (ADR-0019 requires byte-exact sources); rejected.
- **Runtime-only dispatch without a build-time registry check:** unsupported calls
  would surface only when executed; rejected for robustness.
- **Require type hints:** upstream sources lack them; rejected.
- **Route basic classes through the ADR-0020 bridge:** would require a JVM for
  `StringBuilder`; rejected.
- **Code-point instead of UTF-16 indices:** simpler natively, but `.length` and
  `.substring` positions would silently disagree with the JVM on non-BMP text;
  rejected. **Two units** (UTF-16 for `String` members, scalar values for `count`
  and `subs`, as #216 first delivered): mixing them in one expression is wrong for
  astral text; rejected in favor of one unit. **Lone surrogates as errors** instead
  of WTF-8: `(seq "😀")` and `(subs s 0 1)` would throw where the JVM succeeds;
  rejected.

For reader numeric diagnostics (#816), `Integer/toString` formats a native
integer in Java's signed 32-bit range. Radices 2 through 36 use lowercase
digits, and other Java int radices use decimal. `Double/POSITIVE_INFINITY`,
`Double/NEGATIVE_INFINITY`, and `Double/NaN` are native double constants.
`Integer/toHexString`, `toBinaryString` and `toOctalString` format the unsigned
32-bit value of an int (#1078). `System/identityHashCode` is 0 for nil and an
object's address otherwise, stable because the native GC does not move objects.
`System/arraycopy` copies between native arrays of one type through a temporary
copy, so overlapping ranges work, and throws HotSpot's ArrayStoreException and
ArrayIndexOutOfBoundsException messages; a Java array handle is unsupported.

`AtomicReference` (#1079) is a host object like `AtomicLong` with `get`, `set`,
`getAndSet` and a `compareAndSet` that compares by identity. A
`clojure.lang.SeqIterator` holds the seq of its remaining items; `next` at the
end throws `NoSuchElementException`. A `java.util.ArrayList` (#1345) is a
native array whose slot holds a transient vector, like the Object arrays, so
`count`, `seq` and `nth` read it and `.add` appends. Since #1116 a native map entry is a marked
two-item vector with its own type key, so `(instance? java.util.Map$Entry x)` is
true only for the entries maps produce and for `(MapEntry. k v)`, not for a
literal vector, and `extend` of `AMapEntry` or `MapEntry` dispatches those
entries before the vector implementation, and of `java.util.Map$Entry` or
`IMapEntry` after it, as the JVM tries superclasses before interfaces (#1356).

The registered Throwable classes are dispatch keys and run-time classes
(#1131): `extend-protocol`, `extend-type` and `instance?` accept them, and the
runtime class table `class_parents` lists their superclass chains, so a
protocol extended to `Exception` dispatches an `ExceptionInfo`. `.comparator`
of a sorted collection (#1132) returns its comparator function, or `compare`
for natural order; `.compare` calls a comparator and `.entryKey` of a sorted
map gives an entry's key. `clojure.lang.Sorted` is tested at run time, and
`java.util.Comparator` is `fn?`, since native comparators are functions.

`Float/parseFloat` (#1130) reads the double `Double/parseDouble` reads, since
native floats are doubles. `Integer/parseInt` and `Long/parseLong` take a radix
from 2 to 36, with the JDK's NumberFormatException messages.
`java.util.Arrays/copyOf` copies a native long, byte or Object array into a
fresh array of the same type, truncated or padded with 0 or nil, and throws
NegativeArraySizeException for a negative length. `Class.isArray` is true for a
class whose binary name starts with `[`; the class of a native byte array is
`java.lang.Object`, so it answers false there. `(instance? clojure.lang.IType
x)` tests `x` against the program's deftype classes, so records and other
values fail it.

The reader factories in #822 use native collections. `PersistentList/create`
preserves input order, `PersistentHashSet/createWithCheck` rejects duplicate
elements, and `RT/map` consumes alternating keys and values in a native
Object[]. A duplicate key or missing value is rejected during construction.
`RT/nextID` and `gensym` share a runtime counter.

`Class/forName` (#907) resolves only the build's classes. The analyzer appends a
synthesized `name -> class value` table, holding the registered classes that the
build's JDK emulation admits, the value-hierarchy classes, deftypes and records,
and the primitive and Object array classes by binary name (`[J`, #1355), and
passes it to the compiled-core function as an extra argument. An unknown
name throws `ClassNotFoundException`. The bootstrap interpreter finds the same
array classes and otherwise the class `resolve` finds for the name. `RT/baseLoader` returns one opaque
`clojure.lang.DynamicClassLoader` object, because native programs load no
classes.

Constructor reflection (#933) covers program records and deftypes only. A second
synthesized table maps each class value to its JVM name, its arity and its
positional factory. `.getConstructors` lists only the positional constructor;
the record extension constructors are not listed. `.getParameterTypes` holds one
`java.lang.Object` per field. `Reflector/invokeConstructor` calls the factory.
`Reflector/invokeStaticMethod` supports only a record's `create` with one map.
Other classes and members throw `IllegalArgumentException` with the JVM message.

## Consequences

- Pinned sources that use only registered members compile unchanged; anything else
  still fails at build time with a precise diagnostic.
- The analyzer gains an interop lowering step and the runtime gains a mutable
  string-builder type and host dispatch functions; generic dispatch adds a type
  switch per untyped call, which a later typed slice can remove.
- The documentation contract changes from "no Java interop" to "a closed, listed
  subset of basic JDK classes", which compatibility tables must enumerate.
- Emulated JDK classes (#893): classes that mimic the JDK for libraries rather
  than for the compiled core, such as the date and time classes tools.reader
  uses, register in a separate group (`host_classes/emulated_jdk.rs`). `build
  --emulated-jdk-classes`, the default, resolves them; `--no-emulated-jdk-classes`
  leaves their names and members unresolved, so their use is E0140/E0141 or,
  under `--jvm-interop`, a bridge call (ADR-0024). `--jvm-interop` disables the
  group unless `--emulated-jdk-classes` is given, so bridged programs keep the
  JVM's classes instead of a partial emulation. The classes the compiled core
  relies on (`String`, `StringBuilder`, exceptions, I/O) stay outside the group.

No book section was consulted for this decision; the registry is a compile-time
name table, and dispatch on runtime type follows the existing protocol mechanism.
