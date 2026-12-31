# Numeric contract: Bootstrap × AOT × JVM

This contract states how numeric operations promote, overflow and compare in
the two engines of `clojure-native`. The two engines are compiled code (AOT)
and the build-time interpreter (Bootstrap: `clojure-native run` and macro
bodies). Clojure 1.12.5 on the JVM is the reference. The executable evidence
is the conformance cases listed in [Evidence](#evidence). A row marked
divergent names the issue that owns the difference.

The numeric tower of compiled code is specified by
[ADR-0026](adr/0026-boxed-64-bit-longs.md) (64-bit Longs) and
[ADR-0027](adr/0027-numeric-tower.md) (BigInt, Ratio and BigDecimal). The
interpreter's numbers are documented in
`src/compiler/clojure-interp/src/primitives/numbers.rs`.

## Numeric classes

| Class | JVM | AOT | Bootstrap |
| --- | --- | --- | --- |
| `java.lang.Long` | 64 bits | 64 bits (a fixnum or a boxed Long) | 64 bits |
| `java.lang.Double` | IEEE 754 binary64 | binary64 | binary64 |
| `clojure.lang.BigInt` | arbitrary precision | arbitrary precision | 128 bits; overflow past it is an error (#1253) |
| `clojure.lang.Ratio` | normalized fraction | normalized fraction | absent (#1253) |
| `java.math.BigDecimal` | unscaled value and scale | unscaled value and scale | absent (#1253) |
| `java.lang.Byte` | 8 bits | 8 bits (array elements and `byte`) | absent (#1254) |

## Result class of `+`, `-`, `*` and `/`

For two operands, the result class is the wider class of the pair, in this
order: Long < BigInt < Ratio < BigDecimal < Double. Exceptions to the order:

- A Double operand makes a Double result, whatever the other operand is.
- An exact Ratio result that is an integer is a BigInt: `(+ 1/2 1/2)` is
  `1N`, and `(* 4 1/2)` is `2N`.
- `/` of two integers is exact. It returns a Long or BigInt when the divisor
  divides the dividend, and a Ratio otherwise: `(/ 6 3)` is `2` and `(/ 6 4)`
  is `3/2`.
- A BigDecimal with a Ratio is a BigDecimal; a quotient without a finite
  decimal expansion throws `ArithmeticException`.

| Engine | Long, Double, BigInt | Ratio, BigDecimal |
| --- | --- | --- |
| AOT | as the JVM | as the JVM |
| Bootstrap | as the JVM | divergent (#1253) |

## Long overflow

| Operation at `Long/MAX_VALUE` or `Long/MIN_VALUE` | JVM | AOT | Bootstrap |
| --- | --- | --- | --- |
| `+`, `-`, `*`, `inc`, `dec`, unary `-` | `ArithmeticException` "long overflow" | as the JVM | error `overflow em <op>`, not catchable as `ArithmeticException` (#1252) |
| `+'`, `-'`, `*'`, `inc'`, `dec'` | promoted BigInt | as the JVM | as the JVM |
| `unchecked-add`, `unchecked-subtract`, `unchecked-multiply`, `unchecked-inc`, `unchecked-dec`, `unchecked-negate` | two's complement wrap | as the JVM | as the JVM |
| `unchecked-inc-int` at `Integer/MAX_VALUE` | wraps to `Integer/MIN_VALUE`; a long beyond the `int` range throws `ArithmeticException` "integer overflow" | as the JVM, the result a Long (#1251) | wraps; a long beyond the range is an error, not catchable (#1252) |
| A truthy top-level `*unchecked-math*` | `+`, `-`, `*`, `inc`, `dec` wrap | as the JVM (#1095) | divergent (#1252) |

The unchecked operators wrap only two Longs. With a BigInt or Double operand
they compute as the checked operator does. `unchecked-inc` is a primitive in
compiled code, with the fixnum fast path of `inc` (#1232). `unchecked-inc-int`,
the step of `areduce`, coerces its argument with `int` first (#1251).

## Integer division

| Operation | JVM | AOT | Bootstrap |
| --- | --- | --- | --- |
| `quot`, `rem`, `mod` of Longs and BigInts | `quot` truncates; `rem` has the sign of the dividend; `mod` has the sign of the divisor | as the JVM | as the JVM |
| `quot`, `rem`, `mod` of a Double | Double result | `ClassCastException` (#940) | error `operação requer inteiros` (#1254) |
| `quot`, `rem`, `mod` of a Ratio | BigInt or Ratio result | `ClassCastException` (#940) | absent (#1253) |
| `(/ 1 0)` | `ArithmeticException` "Divide by zero" | as the JVM | error, not catchable as `ArithmeticException` (#1252) |
| `(/ 1.0 0)`, `(/ (* x 1.0) 0)`: an operand statically a double | `##Inf`, `##-Inf` or `##NaN` (`divide(double, …)`, IEEE 754) | as the JVM (#1473); a `let` or `loop` local bound to a double is not static on the direct pipeline and throws as below (#1508) | `##Inf` (#1252) |
| `(/ x y)` of a double and a zero, both of unknown type (fn parameters, `apply`, `reduce`) | `ArithmeticException` "Divide by zero" (`divide(Object, Object)`); a NaN operand gives NaN first | as the JVM (#1473) | `##Inf` or `##NaN` (#1252) |
| `quot`, `rem`, `mod` by zero | `ArithmeticException` "Divide by zero" | fatal error (#939) | error `divisão por zero` (#1252) |
| `(quot Long/MIN_VALUE -1)` | `Long/MIN_VALUE` | as the JVM | as the JVM |

## Equality and comparison

| Pair | `=` | `==` | `compare` |
| --- | --- | --- | --- |
| `1` and `1.0` | false | true | 0 |
| `1` and `1N` | true | true | 0 |
| `1.0` and `1N` | false | true | 0 |
| `1/2` and `0.5` | false | true | 0 |
| `2.5M` and `2.50M` | true | true | 0 |

`=` is true only within a category: integers (Long and BigInt), Ratios,
Doubles or BigDecimals, the last compared by value whatever their scale.
`==` compares numeric value across categories. AOT follows the JVM in every row. Bootstrap
follows it in the rows without a Ratio or BigDecimal (#1253). Hashing of
mixed numbers is specified by #1201.

## Printing

| Value | JVM | AOT | Bootstrap |
| --- | --- | --- | --- |
| A Double with more than six significant digits | shortest round-trip digits, such as `0.30000000000000004` | as the JVM (#619) | as the JVM |
| A Double outside `[1e-3, 1e7)` | `d.dddE±n`, such as `1.0E7` and `1.0E-4` | as the JVM (#619) | as the JVM (#619) |
| `##Inf`, `##-Inf`, `##NaN` | `##Inf`, `##-Inf`, `##NaN`; `str` gives `Infinity`, `-Infinity`, `NaN` | as the JVM (#619) | as the JVM (#619) |

## Evidence

| Case | Rows |
| --- | --- |
| `b.arithmetic.numeric_promotion_matrix` | result classes over Long, Double and BigInt; promoting and unchecked operators; integer division of Longs and BigInts; equality |
| `b.arithmetic.numeric_overflow_exceptions` | checked overflow and division by zero |
| `b.arithmetic.numeric_tower_matrix` | result classes over Long, Double, Ratio, BigInt and BigDecimal |
| `b.arithmetic.overflow`, `b.arithmetic.long_64_bit_arithmetic` | 64-bit Long arithmetic (ADR-0026) |
| `b.special-forms.unchecked_math_namespace` | `*unchecked-math*` |
| `c.clojure_core.numeric_cast_errors` | a non-numeric operand |

`make parity-baseline` records each case's class per engine in
`tests/conformance/parity/baseline.tsv`. The rules of
`tests/conformance/parity/causes.tsv` under "numeric contract" attribute each
Bootstrap divergence to its issue.
