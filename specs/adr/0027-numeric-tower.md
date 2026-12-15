# ADR-0027 — Numeric tower: BigInt, BigInteger, Ratio and BigDecimal

- Status: **Proposed** (2026-12-15). On 2026-12-14 the maintainer chose the full
  numeric tower over a minimal `BigInteger` in
  [#528](https://github.com/EwertonDCSilv/clojure-compiler/issues/528). On the same
  day the maintainer also required a switch for every emulated Java class, on by
  default. Merging the delivery PR accepts this document.
- Date: 2026-12-15
- Tracking: [#528](https://github.com/EwertonDCSilv/clojure-compiler/issues/528).
  Delivery slices:
  [#908](https://github.com/EwertonDCSilv/clojure-compiler/issues/908) (this ADR) and
  [#909](https://github.com/EwertonDCSilv/clojure-compiler/issues/909) to
  [#917](https://github.com/EwertonDCSilv/clojure-compiler/issues/917), listed
  under [Delivery slices](#delivery-slices).
- Related:
  - [ADR-0026](0026-boxed-64-bit-longs.md): 64-bit Longs, which this tower extends.
  - [#14](https://github.com/EwertonDCSilv/clojure-compiler/issues/14),
    [#15](https://github.com/EwertonDCSilv/clojure-compiler/issues/15) and
    [#16](https://github.com/EwertonDCSilv/clojure-compiler/issues/16): `N`, `M` and
    ratio literals.
  - [#941](https://github.com/EwertonDCSilv/clojure-compiler/issues/941):
    `(/ Long/MIN_VALUE -1)`.
  - [ADR-0021](0021-native-host-class-registry.md) and #893: the host class
    registry and the emulated JDK class switch.

## Context and evidence

The native value model has fixnums and boxed 64-bit Longs (ADR-0026), boxed doubles
and Bytes. Nothing represents an integer beyond 64 bits, an exact fraction or a
decimal with a scale. As measured on the compiled path:

- the analyzer rejects ratio literals with E0020 and `N`/`M` literals with E0021
  (since #14, `N` literals and integers beyond `i64` read as BigInts, since
  #16 ratio literals read as Ratios, and since #15 `M` literals read as
  BigDecimals; E0021 is no longer emitted);
- an integer token beyond the 64-bit range reads as a double;
- `read-string` of `7N` throws `{:kind :invalid-input}`;
- `/` between integers returns a double when the division is not exact
  (`(/ 1 2)` is `0.5`), where the JVM returns a `Ratio`;
- `bigint`, `biginteger`, `bigdec`, `rationalize`, `numerator`, `denominator` and
  the promoting operators `+'`, `-'`, `*'`, `inc'` and `dec'` do not exist.

`clojure.tools.reader.impl.commons`, which `rewrite-clj` loads, parses every
integer with `java.math.BigInteger`, builds ratios through `clojure.lang.BigInt`
and `clojure.lang.Numbers/reduceBigInt`, and builds `M` literals with
`java.math.BigDecimal`. `rewrite-clj.interop/int->str` formats integers with
`(.toString (biginteger n) base)`. These are four of the remaining compilation
errors of `rewrite-clj`.

The following Clojure 1.12.5 behavior on OpenJDK 21 is the reference that this
ADR fixes. It was observed with the pinned oracle:

| Form | Result | Class |
|---|---|---|
| `(+ 1N 1)`, `(inc 1N)` | `2N` | `clojure.lang.BigInt` |
| `(+ 1/2 1/2)` | `1N` | `clojure.lang.BigInt` |
| `(/ 4 2)`, `(/ 6 4)`, `(/ 1N 3)` | `2`, `3/2`, `1/3` | `Long`, `Ratio`, `Ratio` |
| `(biginteger 5)`, `(+ (biginteger 5) 1)` | `5`, `6N` | `java.math.BigInteger`, `clojure.lang.BigInt` |
| `(+ 1.5M 1)`, `(+ 1/2 0.5M)`, `(+ 1.5M 1.0)` | `2.5M`, `1.0M`, `2.5` | `BigDecimal`, `BigDecimal`, `Double` |
| `(= 2N 2)`, `(= (biginteger 5) 5N)` | `true` | |
| `(= 1M 1)`, `(= 1/2 0.5)` | `false` | |
| `(== 1M 1)`, `(== 1/2 0.5)`, `(= 1.0M 1.00M)` | `true` | |
| `(Numbers/reduceBigInt 5N)` | `5` | `Long` |
| `(/ 1M 3)` | throws `ArithmeticException` "Non-terminating decimal expansion; no exact representable decimal result." | |

A `BigInt` therefore keeps its class even when its value fits a Long. Only
`/` between Longs, `Numbers/reduceBigInt` and the coercions return a Long.

## Decision

### 1. Representation

Three heap types follow `T_LONG`. They are reserved here and added by the slice
that introduces each one:

```c
/* T_BIGINT: an arbitrary-precision integer. */
typedef struct {
    Obj h;
    int8_t sign;      /* -1, 0 or 1 */
    uint8_t flavor;   /* BIG_CLOJURE (clojure.lang.BigInt) or BIG_JAVA (java.math.BigInteger) */
    uint32_t len;     /* number of limbs */
    uint32_t limbs[]; /* magnitude, little-endian base 2^32 */
} BigInt;
/* T_RATIO: both fields are BIG_JAVA T_BIGINT values. */
typedef struct { Obj h; Value num; Value den; } Ratio;
/* T_BIGDEC: value = unscaled * 10^-scale; `unscaled` is a BIG_JAVA T_BIGINT. */
typedef struct { Obj h; Value unscaled; int32_t scale; } BigDec;
```

- **`T_BIGINT`** stores its limbs inline, in the same allocation as the header. It
  is a GC leaf with no finalizer, like `T_LONG`. Limbs are 32-bit, so a C11
  `uint64_t` holds every limb product and carry without compiler extensions.
- **`T_RATIO`** and **`T_BIGDEC`** have `Value` edges, which `gc_mark` traces.
- All three are immutable after construction.
- The Rust backend tests none of these tags inline, so
  `clojure-codegen/src/constants.rs` needs no mirror.

INVARIANT for every `T_BIGINT`:

- the magnitude has no leading zero limb;
- zero has `len == 0` and `sign == 0`;
- `sign` is never 0 for a non-zero value.

INVARIANT for every `T_RATIO`:

- `gcd(num, den) == 1`;
- `den > 1`;
- the sign is carried by `num`.

A quotient whose denominator reduces to 1 is not a ratio: it is a `BIG_CLOJURE`
BigInt, as `(+ 1/2 1/2)` is `1N` on the JVM.

### 2. Two integer classes, one representation

`clojure.lang.BigInt` and `java.math.BigInteger` share `T_BIGINT` and differ only
by `flavor`:

| | `BIG_CLOJURE` | `BIG_JAVA` |
|---|---|---|
| `class` | `clojure.lang.BigInt` | `java.math.BigInteger` |
| `pr` | `7N` | `7` |
| `str` | `7` | `7` |
| Produced by | `N` literals, `bigint`, promoting operators, results of any integer operation with a big operand | `biginteger`, `numerator`, `denominator`, the `BigInteger` constructor and methods |

- Arithmetic accepts both flavors and returns `BIG_CLOJURE`, as `Numbers` converts
  a `BigInteger` operand to `BigInt`.
- `=`, `==`, `hash` and `compare` ignore the flavor.
- **No normalization to Long:** unlike the `T_LONG` box of ADR-0026, a `T_BIGINT`
  may hold a value in the fixnum range, because `2N` and `2` print differently and
  belong to different classes.

  The **reducing paths** return the smallest integer representation of a
  `T_BIGINT` result, through `num_long` when the value fits 64 bits:
  - `/` between Longs;
  - `Numbers/reduceBigInt`;
  - `long` and the other coercions.

  `Numbers/reduceBigInt` returns a `BIG_JAVA` value when the result does not fit.

### 3. Contagion

A binary operation takes the higher category of its operands, following
`clojure.lang.Numbers.ops`. The categories, from lowest to highest:

1. Long: fixnum, `T_LONG` and Byte;
2. BigInt: both flavors;
3. Ratio;
4. BigDecimal;
5. Double: absorbs every other category.

- **Long op Long** keeps ADR-0026: it throws "long overflow" past 2^63. The
  promoting operators `+'`, `-'`, `*'`, `inc'` and `dec'` return a `BIG_CLOJURE`
  BigInt instead.
- **`/` between Longs or BigInts** returns:
  - the integer quotient when the division is exact. It is a Long for two Long
    operands, as `LongOps.divide` returns, and a `BIG_CLOJURE` BigInt otherwise;
  - a reduced `T_RATIO` when the division is not exact.
- **Ratio and BigInt results** whose denominator reduces to 1 become `BIG_CLOJURE`
  BigInts.
- **A Ratio converted to BigDecimal** uses the exact decimal expansion. When the
  expansion does not terminate, the conversion throws `ArithmeticException` with
  the JVM message, unless `with-precision` binds a rounding context.
- Integer division by zero throws `ArithmeticException` "Divide by zero" in every
  category except Double (#939).
- **Implemented (#911):**
  - the promoting operators;
  - the Double contagion of `+ - *`, comparisons and `==`, where a BigInt
    rounds to the nearest double, ties to even;
  - the exact BigInt quotient of `/`.

  Since #912, an inexact `/` returns a reduced `T_RATIO`. Since #914,
  BigDecimal contagion, the exact Ratio expansion and the exact BigDecimal `/`
  are implemented; `with-precision` remains #915. `bigint`
  and `biginteger` read a double from its shortest decimal digits, as
  `BigDecimal/valueOf` does, so `(bigint 1e300)` is exactly 10^300.

### 4. Equality, hashing and ordering

- **`=` (`equiv`)** is true only within one category:
  - the integer category compares values whatever the representation (fixnum,
    `T_LONG`, either BigInt flavor);
  - a Ratio compares `num` and `den`;
  - a BigDecimal compares by value, ignoring the scale (`(= 1.0M 1.00M)`);
  - a Double compares with `==`;
  - across categories `=` is false: `(= 1M 1)` and `(= 1/2 0.5)`.
- **`==`** compares the numeric value across all categories.
- **`hash`** is consistent with `=`:
  - an integer that fits 64 bits hashes exactly as the fixnum or `T_LONG` of the
    same value (ADR-0026 §3), so `(= (hash 2N) (hash 2))`;
  - a larger integer mixes its sign and limbs;
  - a Ratio combines the hashes of `num` and `den`;
  - a BigDecimal hashes its value with trailing zeros stripped, so `1.0M` and
    `1.00M` hash alike.

  `hash` values are not required to equal the JVM's: the native core does not
  expose JVM hash codes.
- **`compare`** orders every pair of numbers by value; `(compare 1/2 0.4)` is 1.
- `class`/`type` return the class symbols of §2, `clojure.lang.Ratio` and
  `java.math.BigDecimal`.
- `cljn_type_key` gives each class its own key under `Number`, so protocol and
  multimethod dispatch distinguish them.

### 5. Printing

- A `BIG_CLOJURE` BigInt prints as decimal digits with `N` under `pr`.
- A Ratio prints as `num/den`.
- A BigDecimal prints with the text of `BigDecimal.toString`, with `M` appended
  under `pr`. `BigDecimal.toString` switches to `E` notation when the scale is
  negative or the adjusted exponent is below -6.
- `str` never appends `N` or `M`.
- `format` `%d`, `%x`, `%X` and `%o` accept integers of any size.

### 6. Runtime contract and GC

- Constructors and operations are runtime C functions that take and return
  `Value`.
- An operation computes the result magnitude in a scratch buffer that it owns and
  frees before returning or throwing. It then allocates the result object once, at
  its final length.
- GC: `obj_alloc` is a safepoint. The collector does not move objects, so an
  operand's limbs stay valid while the caller keeps the operand rooted, as for
  every runtime argument.
- `T_RATIO` and `T_BIGDEC` constructors root their `T_BIGINT` parts across the
  allocation of the outer object.
- A size limit guards allocation: a magnitude whose limb count overflows `uint32_t`
  throws `ArithmeticException` "BigInteger would overflow supported range", the
  JVM message. Size arithmetic is checked before `obj_alloc`.
- Algorithms and complexity, for operands of n and m limbs:
  - schoolbook addition and subtraction, O(n + m);
  - schoolbook multiplication, O(n·m);
  - Knuth algorithm D for division, O(n·m);
  - binary GCD;
  - radix conversion by repeated division by the largest power of the radix that
    fits a limb, O(n²).

  Faster algorithms (Karatsuba, divide-and-conquer conversion) need a measured
  benchmark before adoption.
- Pure algorithms over limb arrays are `static` and do not allocate. The C unit
  harness tests them without widening the ABI.

### 7. Generated code

- The fixnum fast paths of generated code are unchanged. A big operand fails the
  fixnum tag test and reaches the runtime slow path, as a `T_LONG` box does today.
- `=` with a fixnum literal (#652) still decides immediates inline. A heap
  operand, which may be a BigInt of the same value, calls `cljn_eq` behind a
  heap-pointer test (#909). Before, every heap operand was unequal inline.
- The slow paths dispatch on the categories of §3.
- The `--ir-opt safe` representation facts of ADR-0026 §6 already treat arithmetic
  results as unknown. `mod` is the exception: a BigInt dividend gives a BigInt
  even for a fixnum divisor. Since #910, `mod` stays a proven fixnum only when
  both operands are proven fixnums, and the codegen roots any other `mod`
  result. The facts do not tell a boxed Long from a BigInt, so
  `(mod (+ i 1) n)` loses its specialization. **Not yet measured:** the Cormen
  A/B of this change (#944).
- A literal `N`, `M` or ratio compiles to a call of an internal runtime constructor
  with the literal's canonical text as a string constant.
- The literal slices decide whether such constants are cached.

### 8. Host interop and the emulated class switch

The `java.math.BigInteger`, `java.math.BigDecimal`, `clojure.lang.BigInt` and
`clojure.lang.Numbers` members are **emulated classes** of the host class registry.
They cover the members used by `tools.reader` and `rewrite-clj` (#917):

- `BigInteger` constructors from a string, with and without radix;
- `.negate`, `.bitLength`, `.longValue` and `.toString` with and without radix;
- `BigInt/fromBigInteger`;
- `Numbers/reduceBigInt`;
- the `BigDecimal` constructor from a string.

These members resolve only under `build --emulated-jdk-classes`, the default except
under `--jvm-interop` (#893). `--no-emulated-jdk-classes` treats them as
unregistered, like every other emulated JDK class.

The switch covers host interop only. Literals, the core functions (`bigint`,
`biginteger`, `bigdec`, `numerator`, `denominator`, `rationalize` and the
predicates) and arithmetic are Clojure semantics and do not depend on the switch.

The JVM bridge passes these values as Java handles until the bridge conversion of
#942 includes them.

*Implementation note (#917):* the members above are the core functions
`__cljn-host-new-BigInteger-1/2`, `__cljn-host-negate-0`,
`__cljn-host-bitLength-0`, `__cljn-host-longValue-0`,
`__cljn-host-toString-1`, `__cljn-host-BigInt-fromBigInteger-1`,
`__cljn-host-Numbers-reduceBigInt-1` and `__cljn-host-new-BigDecimal-1`, over
the native tower values. `BigInteger` and `BigDecimal` resolve by their short
names, as `clojure.lang.RT/DEFAULT_IMPORTS` imports them. `Double/parseDouble`,
which `tools.reader`'s number reader also calls, is a member of the always
registered `java.lang.Double` and reads its text through `bigdec`.

## Delivery slices

| Slice | Issue | Scope |
|---|---|---|
| 1 | #908 | This ADR. |
| 2 | #909 | `T_BIGINT` core in C: `+ - *`, negation, comparison, `=`, `hash`, parse in radix 2 to 36, base-10 text, printing and `class`. |
| 3 | #910 | `quot`, `rem` and `mod` with algorithm D, `gcd`, `toString` in any radix 2 to 36, and divide by zero. |
| 4 | #911 | `bigint` and `biginteger`, the promoting operators, and contagion with Long and Double. |
| 5 | #912 | `T_RATIO`, exact `/`, `numerator` and `denominator`. |
| 6 | #913 | Coercions and predicates over the tower. |
| 7 | #914 | `T_BIGDEC`, `bigdec` and arithmetic with a scale. |
| 8 | #915 | BigDecimal division and `with-precision`. |
| 9 | #916 | Reading `N`, `M`, ratios and large integers at run time. |
| 10 | #917 | The emulated members of §8 used by `tools.reader`. |

Compile-time literals remain tracked by #14 (`N`), #15 (`M`) and #16 (ratio). Each
literal can be delivered once its type exists.

## Consequences

- Every runtime function that switches on numeric representations needs a case
  per new type. A missing case reaches the existing "argumento não-numérico" fatal
  path, not a wrong value.
- Programs that use only fixnums or Longs keep their generated code and runtime
  paths.
- **Changed behavior, delivered by slice 5:** `/` between integers stops returning
  a double for an inexact division and returns a Ratio, as on the JVM. Code that
  relied on the double result changes, as it would on the JVM.
- Arbitrary-precision values allocate; their arithmetic costs O(n·m) per
  multiplication or division.

## Alternatives considered

- **Link a bignum library (GMP, libtommath).** Rejected by the dependency policy and
  the maintainer decision: it adds a native dependency and a licence to every
  compiled program.
- **Only a minimal `BigInteger` for `tools.reader`.** Rejected by the maintainer in
  #528: `N` and `M` literals, ratios and promoting arithmetic would remain outside
  the language.
- **Separate tags for BigInt and BigInteger.** Doubles every type switch for one
  bit of class identity; the `flavor` byte keeps one arithmetic path.
- **Limbs in a separate `T_BYTES` buffer.** Two objects and a finalizer per
  integer; the inline flexible array is one allocation and a leaf.
- **Normalize small BigInts to Long, as `T_LONG` does.** Contradicts the JVM:
  `(+ 1N 1)` is `2N`, prints with `N` and has class `clojure.lang.BigInt`.
