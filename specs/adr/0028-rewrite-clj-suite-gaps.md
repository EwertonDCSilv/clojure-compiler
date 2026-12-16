# ADR-0028 — Closing the rewrite-clj test-suite gaps

- Status: **Proposed** (2026-12-16). Merging the delivery PR accepts this document.
- Date: 2026-12-16
- Tracking: [#979](https://github.com/EwertonDCSilv/clojure-compiler/issues/979),
  a roll-up under epic [#9](https://github.com/EwertonDCSilv/clojure-compiler/issues/9).
  This document is delivered by
  [#980](https://github.com/EwertonDCSilv/clojure-compiler/issues/980). Each new gap
  has its own issue, #981 to #1005, listed in the [gap register](#gap-register).
- Related:
  - [ADR-0021](0021-native-host-class-registry.md) and #893: the host class
    registry and the emulated JDK class switch.
  - [ADR-0022](0022-native-regex-engine.md): regex literals and their per-site
    cache.
  - [ADR-0027](0027-numeric-tower.md): the numeric tower and its literals.
  - #529 (metadata), #530 (lazy sequences), #541–#544 (`clojure.test`), #968
    (build-time interpreter) and #924 (`[clojure.core :as c]`).

## Context and evidence

[rewrite-clj](https://github.com/clj-commons/rewrite-clj) is the reference library
that the compiler builds and tests end to end. Its test suite has 23 namespaces and
3379 assertions on Clojure 1.12.5, JDK 21, with `test.check` 1.1.3 on the classpath.

The measurement used `feature/15-bigdecimal-literals` at `658bc1be`. The native side
ran every namespace through a scratch `clojure.test` stand-in, because no native
`clojure.test` exists yet (#541–#544). That stand-in covers `is`, `are`, `testing`,
`deftest`, `use-fixtures` and `run-tests`.

| Group | Namespaces | JVM assertions | Native result |
|---|---|---|---|
| Equal to the JVM | 18 | 2132 | identical counters |
| `node.coercer`, `parser-test` | 2 | 1221 | do not build |
| `custom-zipper.core`, `node.integer`, `node.node-test` | 3 | 26 | do not build (`test.check`) |

The compiler stops at the first failing stage. A namespace that fails name
resolution never reports its analyzer errors, and a namespace that fails analysis
never reports its run-time divergences.

To see past each stage, each blocker was worked around in a scratch copy of the
failing namespace until it built and ran, and the JVM ran the same copies:
- `node.coercer` passes 433 of 436 assertions;
- `parser-test` passes 695 of 772;
- the `test.check` namespaces still stop at analysis, after ten macro-expansion
  workarounds.

Two static measurements complement the run:

- **Core coverage:** each of the 703 public vars and special forms of `clojure.core`
  1.12 was compiled in call and value position, and macros in five argument shapes.
  - The compiler resolves 358 (51%): 273 of 550 functions, 54 of 79 macros and 19 of
    24 special forms.
  - The build-time interpreter resolves 119 (17%).
- **Use in the failing code:** a JVM pass read the 15 failing files with `:clj`
  features and resolved each symbol in its namespace, honouring lexical bindings.
  - Of 2130 references to `clojure.core`, 27 (1.3%) name a var the compiler lacks.
  - 33 of 73 interop references (26 distinct members) are unsupported.
  - 9 of 36 macro-time references are missing from the interpreter.
  - 53 references name a sequence function that is not lazy natively.
  - The same pass over the 70 files that already build found no gap. Its one
    false positive was the top-level `set!` of `*warn-on-reflection*`, which the
    compiler accepts.

Most of the gap is therefore not vocabulary. It is interop, the build-time
interpreter, and run-time semantics. Four of the semantic gaps return wrong values
without a diagnostic:

```clojure
;; G1: regex literals inside a user-macro argument share one cache key
(defmacro wrap [& body] `(fn [] ~@body))
((wrap [#"AAA" #"BBB"]))        ; native [#"AAA" #"AAA"], JVM [#"AAA" #"BBB"]

;; G2: a program `list` lends its arity to clojure.core/list
(ns main (:refer-clojure :exclude [list]) (:require [a.r :as r]))
(defn list [g] [:gen g])
(r/sv clojure.core/list [1 2])  ; E0103, where a.r/sv calls (f) and (apply f xs)

;; G3: cond->, cond->>, some-> and some->> expand to an unqualified let
(ns q (:refer-clojure :exclude [let]))
(defn f [n] (cond-> n (zero? n) inc))  ; E0134: macro let used before definition
(defmacro let [b & body] `(clojure.core/let ~b ~@body))

;; G4: map and filter are eager and non-tail recursive
(first (map inc (range)))              ; never returns, then overflows the stack
(count (map inc (range 200000)))       ; overflows the stack (fine up to 100000)
```

G1 predates ADR-0022's quoted-regex work. `regex_dialect::literal_form` keys the
cache by `span.source:span.start`, and macro expansion gives every form of the
expansion the call-site span. G1 alone explains 21 of the 77 `parser-test`
divergences.

## Decision

1. **Correctness before coverage.** The gaps that return a wrong value or never
   terminate (G1–G6) come first, ahead of any compatibility gap. Each fix adds a regression test that
   compiles the minimal reproduction above.
2. **Literal identity survives macro expansion.** A per-site value, such as the
   regex cache, is keyed by an identity assigned when the literal is read. The
   post-expansion span is not an identity: expansion may move, duplicate or re-span
   forms. The same rule applies to any future per-site cache.
3. **Qualified core references are fixed.** `clojure.core/x` always denotes the core
   definition, whatever the program defines or excludes. A program definition with
   a core name is a distinct var. Its arity, signature and inlining never apply to
   the core var, and the reverse is also true. This covers G2 and the clash with a
   private core `defn-` seen earlier.
4. **Core macro expansions are hygienic.** A compiled core macro expands only into
   special forms (`let*`, `fn*`, `loop*`) or fully qualified `clojure.core/` symbols,
   never into a bare core name. A conformance case expands every core macro inside
   a namespace that excludes and redefines the names the macro uses.
5. **Sequence functions are lazy and iterative where the JVM is lazy.**
   - `map`, `filter`, `remove`, `keep`, `map-indexed`, `mapcat`, `take-nth`,
     `concat`, `interleave`, `interpose`, `partition`, `partition-by`, `distinct`,
     `flatten`, `drop-last` and `for` return unchunked lazy sequences built on
     `lazy-seq`.
   - Realizing one element costs bounded stack, so collection size never overflows
     the C stack.
   - Chunking is not required; observable differences from JVM chunking remain
     documented.
   - Each slice follows the performance rule: one correctness run plus the
     project's paired benchmark gate before merge.
6. **Metadata on every `IMeta` value of the JVM.** Symbols, lists, the empty list
   and `Cons` cells carry metadata. `with-meta`, `vary-meta` and `meta` work on
   them, and `=` and `hash` ignore it. A symbol or list read with `^…`, quoted or
   not, keeps its metadata. The build-time interpreter applies the same rule.
7. **One reader grammar.** Run-time `read-string` reads every form that the
   compile-time reader reads: symbols, lists, regex literals and the reader macros
   `'`, `@`, `~`, `~@` and `#'`, not only data literals. Each returns the same form
   as on the JVM.
8. **Host members by kind.**
   - Static members of `java.lang` classes are always registered, as
     `Double/parseDouble` is today: `Math`, `Long`, `Byte`, `Double`, `System` and
     `ProcessHandle` statics and the `Long` constructor.
   - JDK classes outside `java.lang` (`StringReader`, a one-argument
     `StringTokenizer`, `UUID(long, long)`) are emulated JDK classes behind
     `--emulated-jdk-classes`, on by default (#893).
9. **Interpreter parity follows the shared core.** The build-time interpreter gains
   the functions listed in G14 and G15, together with #968. Where a
   definition can be shared with the compiled core, it is shared rather than
   reimplemented.
10. **Program types behave as JVM classes.**
    - `(R. …)` and `(new R …)` construct records, and `(new T …)` deftypes.
    - `.-field` reads record fields.
    - A deftype prints as `#object[ns.T …]` and a record class value prints as
      `class ns.R`.
    - A deftype may implement `clojure.lang.Indexed`.
11. **Measurement stays reproducible.** Each slice that targets rewrite-clj
    reports the namespace table above before and after the change. The suite itself
    stays outside CI until a native `clojure.test` exists (#541–#544).

## Gap register

Priority: **P0**, wrong value or no termination; **P1**, blocks `node.coercer` or
`parser-test`; **P2**, blocks the `test.check` namespaces; **P3**, found during the
study but not on the critical path.

| Id | Gap | Evidence | Priority | Issue |
|---|---|---|---|---|
| G1 | Regex literals in a user-macro argument share one cache key | 21 `parser-test` failures | P0 | #981 |
| G2 | A program definition with a core name changes `clojure.core/x` | E0103 in `test.check` `generators` | P0 | #982 |
| G3 | `cond->`, `cond->>`, `some->`, `some->>` expand to a bare `let` | E0134 in `test.check` `generators` | P0 | #983 |
| G4 | `map`, `filter`, `remove`, `keep`, `map-indexed`, `mapcat`, `take-nth` not lazy; non-tail recursion | `parser-test` hangs in `fn-walk`; stack overflow at 100–200k items | P0 | #984 |
| G5 | `concat`, `interleave`, `interpose`, `partition`, `partition-by`, `distinct`, `flatten`, `drop-last` not lazy | hang or `{:kind :infinite-sequence}` on infinite input | P0 | #985 |
| G6 | `for` not lazy | `(take 2 (for [i (range)] i))` never returns | P0 | #986 |
| G7 | No metadata on symbols: `vary-meta` throws, and `with-meta` silently drops the map (`(meta (with-meta 'a {:m 1}))` is `nil`) | 44 errors and 1 failure in `parser-test` | P1 | #987 |
| G8 | Run-time `read-string` reads only data literals: symbols, lists, `a/b`, regex and the reader macros `'`, `@`, `~`, `~@`, `#'` throw `{:kind :invalid-input}` | 11 `parser-test` failures | P1 | #988 |
| G9 | `frequencies` missing | E0101 in `parser-test` | P1 | #989 |
| G10 | `*read-eval*` is not a run-time dynamic Var | E0100 in `parser-test` | P1 | #990 |
| G11 | `java.io.StringReader` not emulated | E0140 in `parser-test` | P1 | #991 |
| G12 | `Double/isNaN`, `Double/isInfinite`, `Double/MAX_VALUE`, `Double/MIN_VALUE` | E0141 in `parser-test`, `test.check` | P1 | #992 |
| G13 | `clojure.java.shell/sh`, `ProcessHandle/current`, and `System/getProperty` of `os.name` and `java.version` (`nil` natively) | namespace not found in `parser-test`; `test-helper/os` | P1 | #993 |
| — | `(R. …)`, `(new R …)` for records; `(new T …)` for deftypes | E0140 in `node.coercer` | P1 | #975 |
| — | `enumeration-seq`, `Enumeration` on `StringTokenizer`, one-argument `StringTokenizer` | E0101, E0141 in `node.coercer` | P1 | #976 |
| — | `LazySeq` not dispatched as `clojure.lang.ISeq` | 2 `node.coercer` failures | P1 | #977 |
| — | Metadata on lists and `Cons` | 1 `node.coercer` failure | P1 | #978 |
| G14 | Interpreter: `vary-meta`, `meta` after `with-meta`, `resolve`, `atom`/`swap!`/`reset!`, `binding`, `assert`, `*clojure-version*`, `System/getProperty` | E0130 in `test.check`, `parser-test` macro | P2 | #994 |
| G15 | Interpreter: `double`, `long`, `num`, bit operations, `Long/MIN_VALUE`/`MAX_VALUE`, big-number literals, `repeat`, `mapcat`, `butlast` | E0130 in `test.check` `random` | P2 | #995 |
| — | Interpreter: `seq?`, `partition`, `zipmap`, `nnext`, `nthnext` | E0130 in `test.check` `properties` | P2 | #968 |
| — | `(:require [clojure.core :as core])` | namespace not found in `test.check` | P2 | #924 |
| — | `bit-or`, `bit-xor`, shifts, `unsigned-bit-shift-right`, `bit-set` | E0101 in `test.check` | P2 | #890 |
| — | `apply` as a value | E0101 in `node/generators` | P2 | #956 |
| — | `System/currentTimeMillis`, `Long/MIN_VALUE`/`MAX_VALUE` | E0141 in `test.check` | P2 | #606 |
| G16 | `java.lang.Math` is absent: `PI`, `pow`, `abs`, `floor`, `ceil`, `round`, `sqrt`, `max`, `log`, `exp`, `random`, `scalb`, `getExponent` | E0141 in `test.check` `generators` | P2 | #996 |
| G17 | `Long/bitCount`, `numberOfLeadingZeros`, `reverse`, `(Long. x)`, `Byte/MIN_VALUE`/`MAX_VALUE` | E0141 in `test.check` | P2 | #997 |
| G18 | Core functions: `ffirst`, `find`, `distinct?`, `not-empty`, `cycle`, `reductions`, `keep-indexed`, `partition-all`, `nthrest`, `nthnext`, `split-at`, `tree-seq`, `dedupe`, `trampoline` | E0101 in `test.check` | P2 | #998 |
| G19 | Core macros: `as->`, `when-first`, `lazy-cat`, `time`, `memfn`, `with-redefs`, `locking`, `areduce`, `amap` | E0101 in `test.check` `random` | P2 | #999 |
| G20 | A deftype implementing `clojure.lang.Indexed` (`nth`) | E0100 in `test.check` `rose-tree` | P2 | #1000 |
| G21 | `set!` of `*unchecked-math*` (and `*warn-on-reflection*` outside top level) | E0101 in `test.check` `random` | P2 | #1001 |
| G22 | `java.lang.ThreadDeath`, `BigInteger.shiftLeft`, `UUID(long, long)`, `clojure.lang.MultiFn` and `get-method` | E0140, E0141 in `test.check` | P2 | #1002 |
| — | `defspec`: var `:test` metadata, `report`, `*testing-vars*`, `assert-expr` | needs native `clojure.test` | P2 | #541–#544 |
| G23 | A deftype instance prints as `#error {…}` with class `clojure.core.T` | `(deftype T [a]) (prn (T. 2))` | P3 | #1003 |
| G24 | A record class used as a value prints as a keyword | `(str R)` is `":R"`, JVM `"class user.R"` | P3 | #1004 |
| G25 | `.-field` on records; on deftypes only with a type hint | `(.-a (->R 3))` is E0141 | P3 | #1005 |
| — | `(into to xform from)` | E0103 | P3 | #882 |

## Delivery order

1. **P0 (G1–G6).**
   - G1–G3 are small analyzer or core fixes.
   - G4–G6 change sequence semantics. Each slice needs the conformance suite and
     the paired benchmark gate.
2. **P1.** #975–#978 and G7–G13 make `node.coercer` and `parser-test` equal to the
   JVM. This raises the suite from 63% to 99% of the JVM assertions.
3. **P2.** The interpreter (G14, G15, #968), the numeric interop (G16, G17, #890,
   #606) and G18–G22 unblock the `test.check` namespaces, together with the native
   `clojure.test` of #541–#544.
4. **P3.** G23–G25 and #882, as capacity allows.

## Consequences

- G4–G6 change observable behavior where the old eager result was relied on:
  - side effects inside `map` or `for` run when elements are realized, as on the
    JVM;
  - code that depended on eager evaluation changes, as it would on the JVM.
  The docstrings that state "not lazy or chunked" are updated in the same slices.
- G7 extends the symbol representation with an optional metadata slot. Symbol
  equality and hashing must keep ignoring it, and interned symbol constants stay
  metadata-free.
- G1 changes how regex literal sites are keyed. Programs keep one compiled pattern
  per literal; a literal that a macro duplicates still shares its pattern.
- The rewrite-clj table becomes a regression signal for this work, but it is not a
  CI gate.

## Alternatives considered

- **Fix only what the next blocker shows.** This was the previous practice, and it
  is what made the count of missing pieces keep growing (4, then 5, then more).
  Rejected in favour of a complete register measured past every stage.
- **Run rewrite-clj through `--jvm-interop`.** It hides the interop gaps but not the
  semantic ones (G1–G8), and it does not exercise the native path that the
  project ships.
- **Keep `map` and `filter` eager and raise the stack size.** A larger stack moves
  the overflow threshold but does not make infinite sources terminate. JVM
  programs rely on laziness for correctness, not only for speed.
- **Key the regex cache by the regex source text.** This would make two equal
  literals share a pattern, which is harmless, but it does not fix other per-site
  values. Decision 2 states the general rule instead.
