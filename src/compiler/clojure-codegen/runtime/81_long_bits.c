/*
 * 64-bit Long bit operations and integer coercions (ADR-0026, #890).
 *
 * `cljn_bits` implements bit-and, bit-or, bit-xor, bit-and-not, bit-not, the
 * three shifts and bit-test/set/clear/flip on the 64-bit two's complement of
 * fixnums, boxed Longs and Bytes, as clojure.lang.Numbers does, and the
 * `Long/bitCount`, `numberOfLeadingZeros`, `numberOfTrailingZeros` and
 * `reverse` statics (#997). The bits are
 * computed in uint64_t, so no operation overflows a signed integer or shifts
 * by 64 or more (no C undefined behavior). A shift distance or bit index
 * keeps only its low six bits, as Java's long shifts do, so a shift by 64 is a
 * shift by 0.
 *
 * `cljn_long`, `cljn_int`, `cljn_unchecked_long` and `cljn_unchecked_int`
 * implement the coercions of clojure.lang.RT. The checked casts throw the
 * JVM's exceptions: IllegalArgumentException "Value out of range for long"
 * outside the Long range, and ArithmeticException "integer overflow" outside
 * the int range. The unchecked casts keep the low bits of an integer and
 * saturate a double, as Java's narrowing conversions do, with NaN giving 0.
 *
 * GC: a result allocates only a Long box outside the fixnum range
 * (num_long), an intermediate BigInt of a Ratio or BigDecimal, or a thrown
 * exception. The caller roots heap operands; an intermediate is read before
 * the next allocation.
 * ABI: counterparts `bits`, `bit_and`, `long_of`, `int_of`, `unchecked_long`
 * and `unchecked_int` in clojure-codegen/src/runtime_abi.rs.
 */

/* The operation codes of `__cljn-bits`, matching the compiled core. */
enum {
    BITS_AND = 0,
    BITS_OR = 1,
    BITS_XOR = 2,
    BITS_AND_NOT = 3,
    BITS_NOT = 4,
    BITS_SHIFT_LEFT = 5,
    BITS_SHIFT_RIGHT = 6,
    BITS_UNSIGNED_SHIFT_RIGHT = 7,
    BITS_TEST = 8,
    BITS_SET = 9,
    BITS_CLEAR = 10,
    BITS_FLIP = 11,
    BITS_BIT_COUNT = 12,
    BITS_LEADING_ZEROS = 13,
    BITS_TRAILING_ZEROS = 14,
    BITS_REVERSE = 15,
    /* Two's-complement arithmetic modulo 2^64, the `unchecked-*` family (#1076). */
    BITS_WRAPPING_ADD = 16,
    BITS_WRAPPING_SUBTRACT = 17,
    BITS_WRAPPING_MULTIPLY = 18
};
/* The width of a Java long, the count of `Long/numberOfLeadingZeros` of 0. */
#define BITS_LONG_WIDTH 64u
/* Java keeps the low six bits of a long shift distance. */
#define BITS_SHIFT_MASK 63u
/* The JVM message of `int` on a Long outside the int range (Math.toIntExact). */
#define INT_OVERFLOW_MESSAGE "integer overflow"
/* 2^63 and 2^31 as doubles: the first values past the Long and int ranges. */
#define LONG_LIMIT_DOUBLE 9223372036854775808.0
#define INT_LIMIT_DOUBLE 2147483648.0

/* The int64_t whose two's complement is `bits`, without relying on the
 * implementation-defined conversion of an out-of-range unsigned value. Pure. */
static int64_t bits_signed(uint64_t bits) {
    int64_t n;
    memcpy(&n, &bits, sizeof n);
    return n;
}
/* The int value of the low 32 bits of `bits`, as Java's (int) of a long.
 * Pure. */
static int64_t bits_low_int(uint64_t bits) {
    uint32_t low = (uint32_t)bits;
    return low > (uint32_t)INT32_MAX ? (int64_t)low - (int64_t)UINT32_MAX - 1 : (int64_t)low;
}
/* `x >> n` as Java's arithmetic long shift for `n` in 0..63: the vacated high
 * bits copy the sign bit. Pure; avoids the implementation-defined shift of a
 * negative signed value. */
static uint64_t bits_shift_right(uint64_t x, unsigned n) {
    uint64_t shifted = x >> n;
    if (x >> 63 == 0) {
        return shifted;
    }
    return shifted | ~(UINT64_MAX >> n);
}
/* `Long.bitCount`: the number of one bits of `x`. Pure; O(number of ones). */
static uint64_t bits_count(uint64_t x) {
    uint64_t count = 0;
    for (; x != 0; x &= x - 1) {
        count++;
    }
    return count;
}
/* `Long.numberOfLeadingZeros`: the zero bits above the highest one bit of
 * `x`, 64 for 0. Pure; O(64). */
static uint64_t bits_leading_zeros(uint64_t x) {
    uint64_t count = 0;
    for (uint64_t mask = UINT64_C(1) << 63; mask != 0 && (x & mask) == 0; mask >>= 1) {
        count++;
    }
    return count;
}
/* `Long.numberOfTrailingZeros`: the zero bits below the lowest one bit of
 * `x`, 64 for 0. Pure; O(64). */
static uint64_t bits_trailing_zeros(uint64_t x) {
    if (x == 0) {
        return BITS_LONG_WIDTH;
    }
    return BITS_LONG_WIDTH - 1 - bits_leading_zeros(x & (~x + 1));
}
/* `Long.reverse`: the 64 bits of `x` in the opposite order. Pure; O(64). */
static uint64_t bits_reverse(uint64_t x) {
    uint64_t reversed = 0;
    for (unsigned i = 0; i < BITS_LONG_WIDTH; i++) {
        reversed = (reversed << 1) | ((x >> i) & 1u);
    }
    return reversed;
}
/* Whether `__cljn-bits` operation `op` reads only its first operand. Pure. */
static int bits_unary(int64_t op) {
    return op == BITS_NOT || (op >= BITS_BIT_COUNT && op <= BITS_REVERSE);
}
/* The result bits of `__cljn-bits` operation `op` on `x` and `y`, where `y`
 * is the second operand, the shift distance or the bit index; bit-test gives
 * 1 or 0. Fatal for an unknown code, which the compiled core never passes.
 * Pure. */
static uint64_t bits_compute(int64_t op, uint64_t x, uint64_t y) {
    unsigned n = (unsigned)(y & BITS_SHIFT_MASK);
    switch (op) {
    case BITS_AND: return x & y;
    case BITS_OR: return x | y;
    case BITS_XOR: return x ^ y;
    case BITS_AND_NOT: return x & ~y;
    case BITS_NOT: return ~x;
    case BITS_SHIFT_LEFT: return x << n;
    case BITS_SHIFT_RIGHT: return bits_shift_right(x, n);
    case BITS_UNSIGNED_SHIFT_RIGHT: return x >> n;
    case BITS_TEST: return (x >> n) & 1u;
    case BITS_SET: return x | (UINT64_C(1) << n);
    case BITS_CLEAR: return x & ~(UINT64_C(1) << n);
    case BITS_FLIP: return x ^ (UINT64_C(1) << n);
    case BITS_BIT_COUNT: return bits_count(x);
    case BITS_LEADING_ZEROS: return bits_leading_zeros(x);
    case BITS_TRAILING_ZEROS: return bits_trailing_zeros(x);
    case BITS_REVERSE: return bits_reverse(x);
    case BITS_WRAPPING_ADD: return x + y;
    case BITS_WRAPPING_SUBTRACT: return x - y;
    case BITS_WRAPPING_MULTIPLY: return x * y;
    default: break;
    }
    die("operação de bits desconhecida");
    return 0;
}
/* The two's-complement bits of bit operand `v`, a fixnum, boxed Long or
 * Byte. Fatal for another Value, which the compiled core rejects first with
 * the JVM's IllegalArgumentException. Pure. */
static uint64_t bits_operand(Value v) {
    v = num_unbyte(v);
    if (!num_is_int64(v)) {
        die("argumento não-inteiro em operação de bits");
    }
    return (uint64_t)num_int64(v);
}
/*
 * `(__cljn-bits op x y)`: bit operation `op` (BITS_*) on Longs or Bytes `x`
 * and `y`; `y` is ignored by bit-not and the four `Long` statics. Returns a Long, a fixnum or a box
 * (ADR-0026), or a Boolean for bit-test. GC: allocates only a box outside the
 * fixnum range. Fatal for a non-fixnum `op` or a non-integer operand.
 * ABI: counterpart `bits` in clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_bits(Value op, Value x, Value y) {
    if (!IS_FIX(op)) {
        die("operação de bits inválida");
    }
    int64_t code = FIX(op);
    uint64_t a = bits_operand(x);
    uint64_t b = bits_unary(code) ? 0 : bits_operand(y);
    uint64_t r = bits_compute(code, a, b);
    if (code == BITS_TEST) {
        return b2v(r != 0);
    }
    return num_long(bits_signed(r));
}
/*
 * `(__cljn-bit-and x y)`: the two's-complement AND of Longs or Bytes `x` and
 * `y` (#859), as `cljn_bits` with BITS_AND. GC: allocates only a box outside
 * the fixnum range. ABI: counterpart `bit_and` in
 * clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_bit_and(Value a, Value b) {
    return cljn_bits(MK_FIX(BITS_AND), a, b);
}

/*
 * `(unchecked-inc x)` past the fixnum fast path (#1232): a Long or Byte `x`
 * plus one in two's complement, so Long/MAX_VALUE wraps to Long/MIN_VALUE;
 * any other number as `cljn_inc`. GC: allocates only the result (a box
 * outside the fixnum range, or the `inc` result); `x` need not be rooted by
 * the caller beyond the call. Throws as `cljn_inc` for a non-number.
 * ABI: counterpart `unchecked_inc` in clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_unchecked_inc(Value x) {
    Value n = num_unbyte(x);
    if (!num_is_int64(n)) {
        return cljn_inc(n);
    }
    return num_long(bits_signed(bits_compute(BITS_WRAPPING_ADD, (uint64_t)num_int64(n), 1)));
}

/* -- Coercions ------------------------------------------------------------ */

/* Java's (long) narrowing of double `d`: NaN is 0 and a value past the Long
 * range saturates. Pure; no out-of-range conversion. */
static int64_t java_double_to_long(double d) {
    if (d != d) {
        return 0;
    }
    if (d >= LONG_LIMIT_DOUBLE) {
        return INT64_MAX;
    }
    if (d <= -LONG_LIMIT_DOUBLE) {
        return INT64_MIN;
    }
    return (int64_t)d;
}
/* Java's (int) narrowing of double `d`: NaN is 0 and a value past the int
 * range saturates. Pure. */
static int64_t java_double_to_int(double d) {
    if (d != d) {
        return 0;
    }
    if (d >= INT_LIMIT_DOUBLE) {
        return INT32_MAX;
    }
    if (d <= -INT_LIMIT_DOUBLE) {
        return INT32_MIN;
    }
    return (int64_t)d;
}
/* The low 64 bits of the two's complement of integer `v`, a fixnum, boxed
 * Long or BigInt, as BigInteger.longValue. Pure; reads `v` through a view. */
static uint64_t int_low_bits(Value v) {
    BigView w;
    big_view(v, &w);
    uint64_t mag = (uint64_t)big_limb_at(&w, 0) | (uint64_t)big_limb_at(&w, 1) << 32;
    return w.sign < 0 ? 0 - mag : mag;
}
/* The integer part of Ratio `r` truncated toward zero, as
 * Ratio.bigIntegerValue. GC: may allocate a BigInt; the caller roots `r`. */
static Value ratio_truncate(Value r) {
    const Ratio *q = (const Ratio *)r;
    return int_quot(q->num, q->den);
}
/* Throw IllegalArgumentException "Value out of range for long: <d>", with
 * `d` spelled as Double.toString does. GC: allocates only to throw. Does not
 * return. */
static void long_double_range_exception(double d) {
    char text[DEC_DOUBLE_TEXT];
    if (d - d != 0) {
        snprintf(text, sizeof text, "%s", d < 0 ? "-Infinity" : "Infinity");
    } else {
        dec_double_text(d, text);
    }
    char message[sizeof LONG_RANGE_PREFIX + DEC_DOUBLE_TEXT];
    snprintf(message, sizeof message, "%s%s", LONG_RANGE_PREFIX, text);
    host_exception("java.lang.IllegalArgumentException", message);
}
/* RT.longCast of double `d`: truncated toward zero, NaN giving 0. Throws
 * IllegalArgumentException past 2^63 in magnitude, where 2^63 itself
 * saturates, as the JVM compares with Long.MAX_VALUE widened to a double. */
static int64_t long_of_double(double d) {
    if (d < -LONG_LIMIT_DOUBLE || d > LONG_LIMIT_DOUBLE) {
        long_double_range_exception(d);
    }
    return java_double_to_long(d);
}
/*
 * `(long x)`, as clojure.lang.RT/longCast: a Character's code point, a Long
 * unchanged, a BigInt inside the Long range, a Ratio truncated toward zero,
 * and a double or BigDecimal truncated through its double value. Throws
 * IllegalArgumentException "Value out of range for long: ..." outside the
 * range; NaN gives 0. GC: may allocate a box, a Ratio's BigInt quotient or
 * the exception; the caller roots `x`. Fatal "argumento não-numérico" for a
 * non-number.
 * ABI: counterpart `long_of` in clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_long(Value x) {
    x = num_unbyte(x);
    if (IS_CHAR(x)) {
        return MK_FIX((intptr_t)CHAR_CP(x));
    }
    if (num_is_integer(x)) {
        return int_to_long(x);
    }
    if (obj_type(x) == T_RATIO) {
        return int_to_long(ratio_truncate(x));
    }
    return num_long(long_of_double(num_to_double(x, "long")));
}
/*
 * `(int x)`, as clojure.lang.RT/intCast: a Character's code point, otherwise
 * the `long` of `x` when it fits in 32 bits. Throws ArithmeticException
 * "integer overflow" for a Long outside the int range, and `long`'s
 * exceptions first. The result is always a fixnum, so it never allocates on
 * success. Unlike the JVM, a double literal outside the int range throws
 * ArithmeticException instead of IllegalArgumentException, because native
 * code has no compile-time double overload.
 * ABI: counterpart `int_of` in clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_int(Value x) {
    x = num_unbyte(x);
    if (IS_CHAR(x)) {
        return MK_FIX((intptr_t)CHAR_CP(x));
    }
    int64_t n = num_int64(cljn_long(x));
    if (n < INT32_MIN || n > INT32_MAX) {
        host_exception("java.lang.ArithmeticException", INT_OVERFLOW_MESSAGE);
    }
    return MK_FIX((intptr_t)n);
}
/* The low 64 bits of number `x`, as Number.longValue: an integer's two's
 * complement, a Ratio's or BigDecimal's truncated integer part, or the
 * saturating narrowing of a double. GC: may allocate an intermediate BigInt;
 * the caller roots `x`. Fatal "argumento não-numérico" for a non-number. */
static uint64_t number_low_bits(Value x, const char *op) {
    if (num_is_integer(x)) {
        return int_low_bits(x);
    }
    if (obj_type(x) == T_RATIO) {
        return int_low_bits(ratio_truncate(x));
    }
    if (num_is_bigdec(x)) {
        return int_low_bits(cljn_bigdec_integer(x));
    }
    return (uint64_t)java_double_to_long(num_to_double(x, op));
}
/*
 * `(unchecked-long x)`, as Number.longValue: the low 64 bits of an integer or
 * of a Ratio's or BigDecimal's integer part, and a double narrowed with
 * saturation (NaN is 0). Never throws for a number. GC: may allocate a box or
 * an intermediate BigInt; the caller roots `x`. Fatal "argumento
 * não-numérico" for a non-number, including a Character (a ClassCastException
 * on the JVM).
 * ABI: counterpart `unchecked_long` in clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_unchecked_long(Value x) {
    x = num_unbyte(x);
    return num_long(bits_signed(number_low_bits(x, "unchecked-long")));
}
/*
 * `(unchecked-int x)`, as RT/uncheckedIntCast: a Character's code point, the
 * low 32 bits of an integer or of a BigDecimal's integer part, and a double or
 * Ratio narrowed with saturation through its double value (NaN is 0). Never
 * throws for a number; the result is always a fixnum. GC: may allocate an
 * intermediate BigInt; the caller roots `x`. Fatal "argumento não-numérico"
 * for another Value.
 * ABI: counterpart `unchecked_int` in clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_unchecked_int(Value x) {
    x = num_unbyte(x);
    if (IS_CHAR(x)) {
        return MK_FIX((intptr_t)CHAR_CP(x));
    }
    if (obj_type(x) == T_RATIO || obj_type(x) == T_FLOAT) {
        return MK_FIX((intptr_t)java_double_to_int(num_to_double(x, "unchecked-int")));
    }
    return MK_FIX((intptr_t)bits_low_int(number_low_bits(x, "unchecked-int")));
}
