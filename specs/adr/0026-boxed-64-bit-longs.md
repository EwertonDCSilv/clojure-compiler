# ADR-0026 — Boxed 64-bit Longs beyond the fixnum range

- Status: **Proposed** (2026-12-15). The maintainer decided on 2026-12-14, in
  [#526](https://github.com/EwertonDCSilv/clojure-compiler/issues/526), that integers
  outside the fixnum range become boxed 64-bit Longs rather than a documented
  difference from the JVM. Merging the delivery PR accepts this document.
- Date: 2026-12-15
- Tracking: [#526](https://github.com/EwertonDCSilv/clojure-compiler/issues/526);
  delivery slices [#886](https://github.com/EwertonDCSilv/clojure-compiler/issues/886)
  (this ADR), [#887](https://github.com/EwertonDCSilv/clojure-compiler/issues/887)
  (runtime value), [#888](https://github.com/EwertonDCSilv/clojure-compiler/issues/888)
  (literals and `Long` members), [#889](https://github.com/EwertonDCSilv/clojure-compiler/issues/889)
  (arithmetic) and slice 5 (remaining numeric primitives).
- Related: [#733](https://github.com/EwertonDCSilv/clojure-compiler/issues/733)
  (E0114 for out-of-range literals), [#606](https://github.com/EwertonDCSilv/clojure-compiler/issues/606)
  (`Long/MIN_VALUE`, `Long/MAX_VALUE`) and
  [ADR-0015](0015-internal-value-root-and-abi-specialization.md) (fixnum
  representation facts in the optional IR profile).

## Context and evidence

`Value` is a tagged machine word (`runtime/00_types.c`). A fixnum keeps its integer
in the upper 63 bits with tag bit 1, so its range is `[-2^62, 2^62 - 1]`
(`FIXNUM_MIN`/`FIXNUM_MAX`). The JVM `long` covers `[-2^63, 2^63 - 1]`.

Current behavior at the gap between the two ranges:

- the analyzer rejects an integer literal outside the fixnum range with E0114
  (`clojure-analyzer/src/int_literal.rs`, #733), quoted or not;
- `+`, `-`, `*`, `inc`, `dec` and `quot` terminate with `erro: overflow em <op>`
  in `runtime/80_core_operations.c` when a result leaves the fixnum range, where
  the JVM still returns a `long` and only throws `ArithmeticException` at 2^63;
- `Long/MIN_VALUE` and `Long/MAX_VALUE` cannot be represented at all.

This blocks `clojure.tools.reader.impl.commons`, which `rewrite-clj` loads: it
compares parsed numbers with `Long/MIN_VALUE` and `Long/MAX_VALUE`.

Generated code tests only the fixnum tag bit on its fast paths. Every other value,
including a Byte or a boxed double, already reaches the runtime slow path, which
handles each representation. Out-of-range results of the generated fast paths also
reach that slow path (`cljn_add` and its siblings).

## Decision

### 1. Representation

A new heap object type `T_LONG` holds one signed 64-bit integer:

```c
typedef struct { Obj h; int64_t v; } Long; /* T_LONG */
```

It is a GC leaf: it has no `Value` edges and the sweep frees no owned buffer, like
`T_FLOAT`. Its tag is appended after `T_JAVA`, before `T_TYPE_END`; tables sized by
`T_TYPE_END` grow by one entry. The Rust backend does not test the tag inline, so
`clojure-codegen/src/constants.rs` needs no mirror.

### 2. Normalization invariant

INVARIANT: an integer in `[-2^62, 2^62 - 1]` is always a fixnum, and a `T_LONG`
box always holds a value outside that range.

One constructor, `num_long(int64_t)`, returns the fixnum when the value fits and
allocates a box otherwise. Every runtime path that produces an integer uses it, so
the two representations never overlap. Consequences:

- a fixnum never equals a box, so the existing `a == b` and fixnum-literal `=`
  lowering stay correct;
- generated fast paths and the fixnum fast paths in the runtime stay unchanged;
- a box reaches only runtime slow paths, which unbox it to `int64_t`.

The JVM does not cache `Long` objects outside `[-128, 127]`, so `identical?` on two
equal boxes being false matches JVM behavior for values of that size.

### 3. Runtime contract

Runtime slow paths treat a box as the JVM `long` of the same value:

- `=`, `==`, `hash` and `compare` compare and hash the 64-bit value. The hash mixes
  the 64-bit value exactly as `cljn_hash` mixes a fixnum's integer, so hashing stays
  consistent with `equiv` across both representations;
- `pr`, `str` and `format` `%d`/`%x`/`%X`/`%o` render the 64-bit value; `%x` of a
  negative box renders its 64-bit two's complement, like a negative fixnum;
- `class`/`type` is `java.lang.Long`, and the dispatch key of `cljn_type_key` is the
  fixnum key 1000, so protocol and multimethod dispatch on `Long` or `Number` see
  one class;
- `number?`, `integer?` and `int?` are true; `float?` is false.

### 4. Arithmetic

Slow-path arithmetic computes on `int64_t` with the compiler overflow builtins:

- a result in the 64-bit range is normalized through `num_long`;
- a result outside it throws the catchable `java.lang.ArithmeticException`
  `"long overflow"`, as `Numbers.add` and its siblings do on the JVM;
- `+'`, `*'` and other auto-promoting operations remain out of scope until a
  `BigInt` exists; no path truncates bits silently.

### 5. Literals and reading

The analyzer accepts integer literals in `[-2^63, 2^63 - 1]`, quoted or not. A token
beyond that range keeps its current reading as a double, where the JVM reads a
`BigInt`; that difference belongs to the numeric tower. A literal inside the fixnum range
stays `Ast::Int`. A literal outside it lowers to a call of an internal runtime
constructor with the literal's two 32-bit halves as fixnum arguments.

INVARIANT: `Ast::Int` holds only fixnum-range values. Codegen sites that emit an
`Ast::Int` as an immediate (constant collections, raw fixnum operands, the
fixnum-literal `=` lowering) therefore stay correct without a new AST variant. `Long/MIN_VALUE`, `Long/MAX_VALUE`, `Long/parseLong`, `parse-long` and the
runtime reader accept the 64-bit range.

### 6. Optional IR profile (`--ir-opt safe`)

The default profile does not run the representation inference. Under `--ir-opt
safe`, `infer_representation` currently treats the result of `+ - * quot mod inc
dec` over fixnums as `FixnumTagged`, because overflow used to terminate the program.
With boxed Longs that fact no longer holds: an overflow returns a box.

Decision, implemented in #889:

- `infer_representation` keeps `FixnumTagged` only for `mod` by a fixnum, whose
  result is smaller than its divisor; `+ - * inc dec quot` results are unknown.
  `Ast::Int` stays `FixnumTagged` by the invariant of §5.
- Codegen value classification (`VKind`) treats the results of `quot`, of `mod` by
  a non-literal divisor and of proven `+ - * inc dec quot` as heap-capable, so they
  are rooted like any value that may be a box. This also applies to the default
  profile.
- The ADR-0015 raw lowering keeps only `mod` and the comparisons untagged; the other
  proven arithmetic uses the tagged lowering, whose slow path may return a box.

The fixnum fast paths keep their instruction sequences. **Not yet measured:** the
Cormen A/B effect of the extra roots in the default profile and of the fewer
specializations under `--ir-opt safe`; it is required before either profile is
promoted.

Scalar constant folding produces a constant only when the folded value lies in the
fixnum range; any other result is left to the runtime.

## Delivery slices

1. This ADR (#886): representation, invariants and slice plan.
2. Runtime value (#887): `T_LONG`, `num_long`, printing, `=`/`==`/`hash`/`compare`,
   collection keys, `class`/`type` and numeric predicates, with C unit tests.
3. Literals and members (#888): 64-bit literals, `Long/MIN_VALUE`,
   `Long/MAX_VALUE`, `Long/parseLong`, `parse-long` and runtime reading.
4. Arithmetic (#889): `+ - * inc dec`, unary `-`, `quot rem mod abs max min`,
   comparisons and `zero? pos? neg? even? odd?` on boxes; overflow at 2^63; the IR
   representation change of §6.
5. Remaining numeric primitives (#890): bit operations, `unchecked-long`,
   `unchecked-int` and the `long`/`int` coercions.

## Consequences

- E0114 can no longer fire: the reader produces integer literals only within the
  64-bit range. Slice 3 retires the diagnostic and its fixture expectations.
- Programs that used to terminate at 2^62 now continue to 2^63, as on the JVM.
- A value beyond the fixnum range allocates: boxed arithmetic is slower than
  fixnum arithmetic, but only for values that previously terminated the program.
- The fixnum fast path keeps its instruction sequence in generated code.
- Every runtime function that switches on numeric representations needs a `T_LONG`
  case; a missing case reaches the existing "argumento não-numérico" fatal path,
  not a wrong value.

## Alternatives considered

- **Document the 63-bit range as a difference.** Rejected by the maintainer in #526:
  it keeps `Long/MIN_VALUE`, `Long/MAX_VALUE` and code that depends on them out of
  reach.
- **Untagged 64-bit integers with a separate tag word.** Doubles the `Value` width
  and changes every ABI signature and root slot.
- **A box for every integer.** Allocates on every arithmetic result and discards
  the fixnum fast path.
