/*
 * Integer tower conversions and promoting arithmetic (ADR-0027, #911).
 *
 * int_to_double rounds any integer to the nearest double, ties to even, as
 * java.math.BigInteger.doubleValue does, and int_to_long checks the Long range
 * of `long`. int_div_exact gives the exact integer quotient of `/`, and
 * cljn_promoting_arith implements `+' -' *'`, which return a BigInt where a
 * Long operation would overflow. Pure helpers read operands through BigViews;
 * only results and thrown exceptions allocate.
 * GC: operands stay rooted by the caller across the single allocation of a
 * result, and the collector does not move objects.
 */

Value cljn_add(Value a, Value b); /* fwd (80_core_operations.c) */
Value cljn_sub(Value a, Value b); /* fwd */
Value cljn_mul(Value a, Value b); /* fwd */

/* The JVM message prefix of `long` on an integer outside the Long range. */
#define LONG_RANGE_PREFIX "Value out of range for long: "

/* The operation codes of `__cljn-promoting-arith`, matching the compiled core. */
enum { PROMOTE_ADD = 0, PROMOTE_SUB = 1, PROMOTE_MUL = 2 };

/* 2^e as a double, for 0 <= e <= 1023, built from its IEEE-754 bits. Pure. */
static double big_pow2(unsigned e) {
    uint64_t bits = (uint64_t)(e + 1023) << 52;
    double d;
    memcpy(&d, &bits, sizeof d);
    return d;
}
/* Limb `i` of view `w`, or 0 above its length. Pure. */
static uint32_t big_limb_at(const BigView *w, size_t i) {
    return i < w->len ? w->limbs[i] : 0;
}
/* The number of significant bits of the non-zero trimmed magnitude of `w`. */
static size_t big_bit_length(const BigView *w) {
    return 32 * (w->len - 1) + (32 - (size_t)__builtin_clz(w->limbs[w->len - 1]));
}
/*
 * The 64 magnitude bits of `w` from bit `shift` upward, where `shift` is the
 * bit length minus 64, with bit 0 also set when any bit below `shift` is (a
 * sticky bit). Converting the window to double then rounds exactly as the
 * whole magnitude would: the sticky bit lies below the rounding position. Pure.
 */
static uint64_t big_window64(const BigView *w, size_t shift) {
    size_t limb = shift / 32;
    unsigned off = (unsigned)(shift % 32);
    uint64_t low = big_limb_at(w, limb);
    uint64_t mid = big_limb_at(w, limb + 1);
    uint64_t high = big_limb_at(w, limb + 2);
    uint64_t window = low | mid << 32;
    int sticky = 0;
    if (off) {
        window = low >> off | mid << (32 - off) | high << (64 - off);
        sticky = (low & ((1u << off) - 1)) != 0;
    }
    for (size_t i = 0; i < limb && !sticky; i++) {
        sticky = w->limbs[i] != 0;
    }
    return window | (uint64_t)sticky;
}
/* The double nearest integer `v` (fixnum, boxed Long or BigInt), ties to even;
 * an infinity of its sign past the double range. Pure. */
static double int_to_double(Value v) {
    if (num_is_int64(v)) {
        return (double)num_int64(v);
    }
    BigView w;
    big_view(v, &w);
    if (w.len == 0) {
        return 0.0;
    }
    size_t bits = big_bit_length(&w);
    double mag;
    if (bits <= 64) {
        mag = (double)((uint64_t)big_limb_at(&w, 0) | (uint64_t)big_limb_at(&w, 1) << 32);
    } else if (bits > 1024) {
        mag = big_pow2(1023) * 2.0; /* overflows to +infinity */
    } else {
        mag = (double)big_window64(&w, bits - 64) * big_pow2((unsigned)(bits - 64));
    }
    return w.sign < 0 ? -mag : mag;
}
/* Throw the JVM's IllegalArgumentException "Value out of range for long: <v>"
 * for BigInt `v`. The message is built in the runtime-owned int_text_buf and
 * copied by host_exception. GC: allocates only to throw. Does not return. */
static void long_range_exception(Value v) {
    BigView w;
    big_view(v, &w);
    size_t n;
    char *digits = big_view_text(&w, 10, &n);
    size_t prefix = strlen(LONG_RANGE_PREFIX);
    int_text_reserve(prefix + n + 1);
    memcpy(int_text_buf, LONG_RANGE_PREFIX, prefix);
    memcpy(int_text_buf + prefix, digits, n);
    int_text_buf[prefix + n] = '\0';
    free(digits);
    host_exception("java.lang.IllegalArgumentException", int_text_buf);
}
/* `(long v)` of integer `v`: a Long unchanged, or the Long of a BigInt inside
 * the 64-bit range. Throws IllegalArgumentException outside it, as
 * clojure.lang.RT/longCast does. GC: may allocate a box. */
static Value int_to_long(Value v) {
    int64_t n;
    if (num_is_int64(v)) {
        return v;
    }
    if (!int_as_int64(v, &n)) {
        long_range_exception(v);
    }
    return num_long(n);
}
/* The quotient of Longs `x / y` when exact, otherwise NIL. A zero divisor keeps
 * the fatal "divisão por zero" (#939), and MIN/-1 is not exact (#941). Pure. */
static Value long_div_exact(int64_t x, int64_t y) {
    if (y == 0) {
        die("divisão por zero");
    }
    if ((x == INT64_MIN && y == -1) || x % y != 0) {
        return NIL;
    }
    return num_long(x / y);
}
/*
 * The exact quotient of `/` for integers `a` and `b`, or NIL when either is not
 * an integer or `b` does not divide `a`; the caller then divides as doubles
 * until Ratio exists (#912). A BigInt operand gives a clojure.lang.BigInt and
 * throws "Divide by zero" for a zero divisor, as the JVM does.
 * GC: may allocate the quotient; the caller roots `a` and `b`.
 */
static Value int_div_exact(Value a, Value b) {
    if (!num_is_integer(a) || !num_is_integer(b)) {
        return NIL;
    }
    if (num_is_int64(a) && num_is_int64(b)) {
        return long_div_exact(num_int64(a), num_int64(b));
    }
    BigView x;
    BigView y;
    big_division_views(a, b, "/", &x, &y);
    BigDivision d;
    big_divide(&x, &y, &d);
    if (big_trim(d.r, d.rlen) != 0) {
        free(d.q);
        free(d.r);
        return NIL;
    }
    free(d.r);
    return big_from_scratch(x.sign * y.sign, d.q, d.qlen, BIG_CLOJURE);
}
/* The width of the "%.*e" text of a double: sign, 17 digits, point, exponent. */
#define DOUBLE_E_TEXT 40

/*
 * Write to `text` the "%.*e" form of finite `d` with the fewest significant
 * digits, at least two, that read back as `d`: correctly rounded, so it is the
 * closest such decimal, which is how JDK 19+ Double.toString selects its
 * digits. Returns the number of significant digits. Pure; O(17) formatting.
 */
static int double_shortest_e(double d, char text[DOUBLE_E_TEXT]) {
    int precision = 1;
    for (; precision < 16; precision++) {
        snprintf(text, DOUBLE_E_TEXT, "%.*e", precision, d);
        if (strtod(text, NULL) == d) {
            break;
        }
    }
    snprintf(text, DOUBLE_E_TEXT, "%.*e", precision, d);
    return precision + 1;
}
/*
 * Write to `out` the decimal digits of the integer part of finite `|d|` as its
 * shortest digits (double_shortest_e) spell it, padded with zeros past them,
 * and return their count, 0 when `|d| < 1`; `d` is not a zero. `out` holds at
 * least 330 bytes, enough for 309 integer digits. Pure.
 */
static size_t double_integer_digits(double d, char *out) {
    char text[DOUBLE_E_TEXT];
    int count = double_shortest_e(d < 0 ? -d : d, text);
    char *exponent = strchr(text, 'e');
    long width = strtol(exponent + 1, NULL, 10) + 1;
    if (width <= 0) {
        return 0;
    }
    char digits[DOUBLE_E_TEXT];
    digits[0] = text[0];
    memcpy(digits + 1, text + 2, (size_t)count - 1); /* skip the point */
    for (long i = 0; i < width; i++) {
        out[i] = i < count ? digits[i] : '0';
    }
    return (size_t)width;
}
/*
 * `(__cljn-double-to-integer d java?)`: the integer part of double `d` as a
 * clojure.lang.BigInt, or a java.math.BigInteger when `java?` is truthy, read
 * from the shortest decimal digits of `d` as `BigDecimal/valueOf` then
 * `toBigInteger` give (`1e300` is exactly 10^300); nil for NaN and the
 * infinities, whose NumberFormatException the compiled core throws (ADR-0027,
 * #911). Fatal "argumento não-double" for any other Value. GC: allocates the
 * result once. O(n²) in the result's limbs.
 * ABI: counterpart `double_to_integer` in clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_double_to_integer(Value d, Value java) {
    if (obj_type(d) != T_FLOAT) {
        die("double-to-integer: argumento não-double");
    }
    double x = ((Float *)d)->d;
    if (x != x || x - x != 0.0) {
        return NIL;
    }
    int flavor = (java != NIL && java != FALSEV) ? BIG_JAVA : BIG_CLOJURE;
    if (x > -1.0 && x < 1.0) { /* also -0.0, whose text carries a sign */
        return big_from_scratch(0, big_scratch(1), 0, flavor);
    }
    char digits[330];
    size_t len = double_integer_digits(x, digits);
    int sign;
    size_t mlen;
    uint32_t *mag = big_parse_mag(digits, len, 10, &sign, &mlen);
    return big_from_scratch(x < 0 ? -1 : 1, mag, mlen, flavor);
}
/* Whether the Long operation `op` (PROMOTE_*) on `x` and `y` overflows; when it
 * does not, `*r` holds its result. Pure. */
static int long_op_overflows(intptr_t op, int64_t x, int64_t y, int64_t *r) {
    if (op == PROMOTE_ADD) {
        return __builtin_add_overflow(x, y, r);
    }
    if (op == PROMOTE_SUB) {
        return __builtin_sub_overflow(x, y, r);
    }
    return __builtin_mul_overflow(x, y, r);
}
/* The BigInt result of Long operation `op` on `a` and `b`, which overflowed.
 * GC: allocates the result; both operands are Longs read into views. */
static Value long_op_promoted(intptr_t op, Value a, Value b) {
    BigView x;
    BigView y;
    big_view(a, &x);
    big_view(b, &y);
    if (op == PROMOTE_MUL) {
        return big_mul_views(&x, &y);
    }
    return big_add_views(&x, &y, op == PROMOTE_ADD ? 1 : -1);
}
/*
 * `(__cljn-promoting-arith op a b)`: `+'`, `-'` or `*'` of numbers `a` and `b`
 * for `op` 0, 1 or 2 (ADR-0027 §3, #911). Two Longs give their Long result,
 * or the exact clojure.lang.BigInt where the Long operation would overflow; a
 * BigInt operand gives a BigInt and a double operand a double, as `+ - *` do.
 * Bytes widen to Longs. Accepts fixnums, boxed Longs, Bytes, BigInts and
 * doubles; other operands are the numeric diagnostics of `+ - *`, and an `op`
 * outside 0..2 is fatal. GC: may allocate the result; inputs need no rooting
 * beyond the caller's. O(n·m) in limbs for a BigInt product.
 * ABI: counterpart `promoting_arith` in clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_promoting_arith(Value op, Value a, Value b) {
    if (!IS_FIX(op) || FIX(op) < PROMOTE_ADD || FIX(op) > PROMOTE_MUL) {
        die("promoting-arith: operação inválida");
    }
    a = num_unbyte(a);
    b = num_unbyte(b);
    if (!num_is_int64(a) || !num_is_int64(b)) {
        Value (*inexact[])(Value, Value) = {cljn_add, cljn_sub, cljn_mul};
        return inexact[FIX(op)](a, b);
    }
    int64_t r;
    if (!long_op_overflows(FIX(op), num_int64(a), num_int64(b), &r)) {
        return num_long(r);
    }
    return long_op_promoted(FIX(op), a, b);
}
