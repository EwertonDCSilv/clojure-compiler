/*
 * Decimal numbers: java.math.BigDecimal and `bigdec` (ADR-0027, #914).
 *
 * A T_BIGDEC holds the value unscaled · 10^-scale, with a java.math.BigInteger
 * flavored T_BIGINT `unscaled` and a 32-bit `scale`, unnormalized: 1.0M and
 * 1.00M keep their scales. The exact operations follow java.math.BigDecimal
 * and clojure.lang.Numbers: a BigDecimal operand turns an integer (scale 0)
 * or a Ratio (its exact decimal expansion, or ArithmeticException
 * DEC_NON_TERMINATING) into a BigDecimal, `+ -` take the larger scale, `*` the
 * sum of the scales and `/` the exact quotient at the preferred scale
 * `a.scale - b.scale` or the smallest scale above it that represents it.
 * A double operand makes the operation a double one. The exact_* functions
 * dispatch the rational (28_ratio.c) and decimal operations for the slow paths
 * of 80_core_operations.c. `with-precision` and `*math-context*` are Planned
 * (#915).
 *
 * Intermediate values are owned scratch decimals (DecTemp) that every path
 * frees before returning or throwing; comparison, equality, hashing and the
 * double value allocate no heap object. GC: T_BIGDEC has one Value edge,
 * traced by gc_mark; dec_value allocates the object with collection disabled,
 * so the new `unscaled` needs no root. Complexity, in limbs: O(n·m) products,
 * O(s·n) to align scales that differ by s, O(n²) quotients and text.
 */

/* The JVM message of a quotient without a finite decimal expansion. */
#define DEC_NON_TERMINATING "Non-terminating decimal expansion; no exact representable decimal result."
/* The java.lang.NumberFormatException class of malformed decimal text. */
#define DEC_FORMAT_EXCEPTION "java.lang.NumberFormatException"
/* Size of the Double.toString text of a double: sign, 17 digits, padding
 * zeros, point and exponent. */
#define DEC_DOUBLE_TEXT 48

/* An owned scratch decimal: the value unscaled · 10^-scale, with a scale that
 * may leave the 32-bit range until dec_value checks it. Ownership: whoever
 * holds it frees `unscaled.mag` or hands it to dec_value. */
typedef struct {
    RatTemp unscaled;
    int64_t scale;
} DecTemp;

/* Whether `v` is a java.math.BigDecimal. Pure. */
static int num_is_bigdec(Value v) {
    return obj_type(v) == T_BIGDEC;
}
/* Whether `v` is exact: a rational (num_is_rational) or a BigDecimal. Pure. */
static int num_is_exact(Value v) {
    return num_is_rational(v) || num_is_bigdec(v);
}

/* -- Scratch decimals ------------------------------------------------------ */

/* A signed scratch copy of integer view `w`. Fatal on OOM. */
static RatTemp dec_copy(const BigView *w) {
    RatTemp t = rat_scaled(w, 0);
    t.sign = w->sign;
    return t;
}
/* Replace scratch integer `*t` by `t · 10^s` for `s >= 0`. O(s·n). */
static void dec_scale_up(RatTemp *t, int64_t s) {
    if (s <= 0 || t->len == 0) {
        return;
    }
    BigView w;
    rat_temp_view(t, &w);
    RatTemp u = rat_scaled(&w, (size_t)s);
    u.sign = t->sign;
    free(t->mag);
    *t = u;
}
/* |t| mod 10, from 2^32 ≡ 6 (mod 10) and 6^k ≡ 6 for every k >= 1. Pure. */
static unsigned dec_mod10(const RatTemp *t) {
    uint64_t r = t->len ? t->mag[0] % 10 : 0;
    for (size_t i = 1; i < t->len; i++) {
        r += 6 * (t->mag[i] % 10);
    }
    return (unsigned)(r % 10);
}
/* Drop trailing decimal zeros of non-zero `*t` while `*scale > floor`, as
 * BigDecimal.stripZerosToMatchScale does. O(n) per digit. */
static void dec_strip_zeros(RatTemp *t, int64_t *scale, int64_t floor) {
    while (t->len && *scale > floor && dec_mod10(t) == 0) {
        big_div_small(t->mag, t->len, 10);
        t->len = big_trim(t->mag, t->len);
        (*scale)--;
    }
}
/*
 * The exact decimal of `(num / den) · 10^-base`, both freed, stripped of
 * trailing zeros down to scale `preferred`, as BigDecimal.divide does; a zero
 * `num` gives zero at scale `preferred`. `den` is not zero. With K the bit
 * length of `den`, the quotient terminates exactly when `den` divides
 * `num · 10^K`, since `den`'s powers of 2 and 5 are at most K. Throws
 * ArithmeticException DEC_NON_TERMINATING otherwise, after freeing.
 */
static DecTemp dec_quotient(RatTemp num, RatTemp den, int64_t base, int64_t preferred) {
    DecTemp r = {num, preferred};
    if (num.len == 0) {
        free(den.mag);
        return r;
    }
    BigView nv;
    BigView dv;
    rat_temp_view(&num, &nv);
    rat_temp_view(&den, &dv);
    size_t k = big_bit_length(&dv);
    RatTemp m = rat_scaled(&nv, k);
    BigView mv;
    rat_temp_view(&m, &mv);
    BigDivision d;
    big_divide(&mv, &dv, &d);
    int exact = big_trim(d.r, d.rlen) == 0;
    r.unscaled = (RatTemp){num.sign * den.sign, big_trim(d.q, d.qlen), d.q};
    r.scale = base + (int64_t)k;
    free(d.r);
    free(m.mag);
    free(num.mag);
    free(den.mag);
    if (!exact) {
        free(d.q);
        arith_exception(DEC_NON_TERMINATING);
    }
    dec_strip_zeros(&r.unscaled, &r.scale, preferred);
    return r;
}
/* Exact number `v` as a scratch decimal: a BigDecimal's parts, an integer at
 * scale 0, or a Ratio's exact expansion (dec_quotient, which may throw). */
static DecTemp dec_of(Value v) {
    if (num_is_bigdec(v)) {
        BigView w;
        big_view(((const BigDec *)v)->unscaled, &w);
        DecTemp t = {dec_copy(&w), ((const BigDec *)v)->scale};
        return t;
    }
    RatView r;
    rat_view(v, &r);
    if (obj_type(v) != T_RATIO) {
        DecTemp t = {dec_copy(&r.num), 0};
        return t;
    }
    return dec_quotient(dec_copy(&r.num), dec_copy(&r.den), 0, 0);
}
/* Fill `x` and `y` with exact `a` and `b`, at least one a BigDecimal. The
 * other operand converts first, so a throwing Ratio leaves nothing to free. */
static void dec_pair(Value a, Value b, DecTemp *x, DecTemp *y) {
    if (num_is_bigdec(a)) {
        *y = dec_of(b);
        *x = dec_of(a);
        return;
    }
    *x = dec_of(a);
    *y = dec_of(b);
}
/*
 * The BigDecimal of scratch decimal `t`, freed. A non-zero value whose scale
 * leaves the 32-bit range throws ArithmeticException "Underflow" (scale too
 * large) or "Overflow", as BigDecimal.checkScale; zero saturates the scale.
 * GC: allocates `unscaled`, then the T_BIGDEC with collection disabled; the
 * result is unrooted on return.
 */
static Value dec_value(DecTemp t) {
    if (t.scale > INT32_MAX || t.scale < INT32_MIN) {
        if (t.unscaled.len) {
            free(t.unscaled.mag);
            arith_exception(t.scale > 0 ? "Underflow" : "Overflow");
        }
        t.scale = t.scale > 0 ? INT32_MAX : INT32_MIN;
    }
    Value u = big_from_scratch(t.unscaled.sign, t.unscaled.mag, t.unscaled.len, BIG_JAVA);
    gc_disabled++;
    BigDec *d = (BigDec *)obj_alloc(sizeof(BigDec), T_BIGDEC);
    GC_INIT(d->unscaled, u);
    d->scale = (int32_t)t.scale;
    gc_disabled--;
    return (Value)d;
}

/* -- Arithmetic ------------------------------------------------------------ */

/* `a + bsign·b` for exact operands, one a BigDecimal, at the larger scale.
 * GC: allocates; the caller roots `a` and `b`. */
static Value dec_add(Value a, Value b, int bsign) {
    DecTemp x;
    DecTemp y;
    dec_pair(a, b, &x, &y);
    int64_t s = x.scale > y.scale ? x.scale : y.scale;
    dec_scale_up(&x.unscaled, s - x.scale);
    dec_scale_up(&y.unscaled, s - y.scale);
    DecTemp r = {rat_add_temp(x.unscaled, y.unscaled, bsign), s};
    return dec_value(r);
}
/* `a * b` for exact operands, one a BigDecimal, at the sum of the scales.
 * GC: allocates; the caller roots `a` and `b`. */
static Value dec_mul(Value a, Value b) {
    DecTemp x;
    DecTemp y;
    dec_pair(a, b, &x, &y);
    BigView xv;
    BigView yv;
    rat_temp_view(&x.unscaled, &xv);
    rat_temp_view(&y.unscaled, &yv);
    DecTemp r = {rat_mul_temp(&xv, &yv), x.scale + y.scale};
    free(x.unscaled.mag);
    free(y.unscaled.mag);
    return dec_value(r);
}
/* `a / b` for exact operands, one a BigDecimal, with a non-zero divisor: the
 * exact quotient at the preferred scale (dec_quotient). GC: allocates. */
static Value dec_div(Value a, Value b) {
    DecTemp x;
    DecTemp y;
    dec_pair(a, b, &x, &y);
    int64_t preferred = x.scale - y.scale;
    return dec_value(dec_quotient(x.unscaled, y.unscaled, preferred, preferred));
}
/* Whether exact `v` is zero; a Ratio never is. Pure. */
static int exact_is_zero(Value v) {
    BigView w;
    if (num_is_bigdec(v)) {
        big_view(((const BigDec *)v)->unscaled, &w);
        return w.sign == 0;
    }
    return num_is_integer(v) && int_compare(v, MK_FIX(0)) == 0;
}

/* Return tagged true for numeric zero in every supported representation;
 * non-numbers are false, matching the compiled core's existing contract.
 * Pure: no allocation or safepoint. ABI: Runtime::zerop in runtime_abi.rs. */
Value cljn_zerop(Value v) {
    if (IS_FIX(v)) return b2v(v == MK_FIX(0));
    if (IS_BYTE(v)) return b2v(num_unbyte(v) == MK_FIX(0));
    if (obj_type(v) == T_FLOAT) return b2v(((Float *)v)->d == 0.0);
    return b2v(exact_is_zero(v));
}

/* -- Comparison, equality and hashing --------------------------------------- */

/* An estimate of the decimal exponent of non-zero `t`, exact or one above:
 * the digit-count bound of its unscaled value minus its scale. Pure. */
static int64_t dec_magnitude(const DecTemp *t) {
    BigView w;
    rat_temp_view(&t->unscaled, &w);
    return (int64_t)rat_digits_bound(&w) - t->scale;
}
/* -1, 0 or 1 as `x` is below, equal to or above `y`, freeing both. Exponent
 * estimates two or more apart decide without aligning, which bounds the
 * scale difference that alignment multiplies out. */
static int dec_compare_temps(DecTemp x, DecTemp y) {
    int sign = x.unscaled.sign;
    int c = (sign > y.unscaled.sign) - (sign < y.unscaled.sign);
    int64_t gap = sign && !c ? dec_magnitude(&x) - dec_magnitude(&y) : 0;
    if (gap >= 2 || gap <= -2) {
        c = gap > 0 ? sign : -sign;
    } else if (sign && !c) {
        int64_t s = x.scale > y.scale ? x.scale : y.scale;
        dec_scale_up(&x.unscaled, s - x.scale);
        dec_scale_up(&y.unscaled, s - y.scale);
        c = sign * big_cmp_mag(x.unscaled.mag, x.unscaled.len, y.unscaled.mag, y.unscaled.len);
    }
    free(x.unscaled.mag);
    free(y.unscaled.mag);
    return c;
}
/* -1, 0 or 1 comparing exact `a` and `b` by value: rat_compare for two
 * rationals, otherwise as BigDecimal.compareTo (a non-terminating Ratio
 * throws, as on the JVM). Allocates no heap object. */
static int exact_compare(Value a, Value b) {
    if (!num_is_bigdec(a) && !num_is_bigdec(b)) {
        return rat_compare(a, b);
    }
    DecTemp x;
    DecTemp y;
    dec_pair(a, b, &x, &y);
    return dec_compare_temps(x, y);
}
/* Whether exact `a` and `b` are `=`: rat_equal for rationals; a BigDecimal
 * equals only a BigDecimal of the same value, whatever the scales. Pure. */
static int exact_equal(Value a, Value b) {
    if (!num_is_bigdec(a) && !num_is_bigdec(b)) {
        return rat_equal(a, b);
    }
    return num_is_bigdec(a) && num_is_bigdec(b) && exact_compare(a, b) == 0;
}
/* The hash of BigDecimal `d`, equal for equal values: the JVM
 * `d.stripTrailingZeros().hashCode()` that clojure.lang.Numbers.hasheq uses,
 * 31 * BigInteger.hashCode(unscaled) + scale, where BigInteger.hashCode folds
 * the big-endian 32-bit magnitude words (`h = 31h + word`) and multiplies by
 * the signum. Every zero hashes as BigDecimal.ZERO, 0. Allocates and frees one
 * scratch magnitude. O(n + stripped zeros). */
static uint32_t dec_hash(const BigDec *d) {
    BigView w;
    big_view(d->unscaled, &w);
    if (w.sign == 0) {
        return 0;
    }
    RatTemp t = dec_copy(&w);
    int64_t scale = d->scale;
    dec_strip_zeros(&t, &scale, INT64_MIN);
    uint32_t h = 0;
    for (size_t i = t.len; i > 0; i--) {
        h = h * 31u + t.mag[i - 1];
    }
    free(t.mag);
    uint32_t signed_hash = t.sign < 0 ? 0u - h : h;
    return signed_hash * 31u + (uint32_t)scale;
}

/* -- Exact dispatch for 80_core_operations.c -------------------------------- */

/* `a + bsign·b` for exact operands: decimal when either is a BigDecimal,
 * otherwise rat_add. GC: may allocate; the caller roots `a` and `b`. */
static Value exact_add(Value a, Value b, int bsign) {
    if (num_is_bigdec(a) || num_is_bigdec(b)) {
        return dec_add(a, b, bsign);
    }
    return rat_add(a, b, bsign);
}
/* `a * b` for exact operands, as exact_add. GC: may allocate. */
static Value exact_mul(Value a, Value b) {
    if (num_is_bigdec(a) || num_is_bigdec(b)) {
        return dec_mul(a, b);
    }
    return rat_mul(a, b);
}
/* `a / b` for exact operands: a zero divisor throws "Divide by zero" before
 * any conversion, as clojure.lang.Numbers.divide; then dec_div or rat_div.
 * GC: may allocate. */
static Value exact_div(Value a, Value b) {
    if (!num_is_bigdec(a) && !num_is_bigdec(b)) {
        return rat_div(a, b);
    }
    if (exact_is_zero(b)) {
        arith_exception("Divide by zero");
    }
    return dec_div(a, b);
}
/* The double of exact `v`: rat_to_double, or for a BigDecimal the nearest
 * double of its decimal text, as BigDecimal.doubleValue. Allocates no heap
 * object. */
static double exact_to_double(Value v) {
    if (!num_is_bigdec(v)) {
        return rat_to_double(v);
    }
    BigView w;
    big_view(((const BigDec *)v)->unscaled, &w);
    size_t len;
    char *digits = big_view_text(&w, 10, &len);
    char *text = malloc(len + 24);
    if (!text) {
        die("sem memória");
    }
    snprintf(text, len + 24, "%se%ld", digits, -(long)((const BigDec *)v)->scale);
    double x = strtod(text, NULL);
    free(text);
    free(digits);
    return x;
}

/* -- Text ------------------------------------------------------------------ */

/* Append `n` bytes of `s` to `out` at `*at`. */
static void dec_put(char *out, size_t *at, const char *s, size_t n) {
    memcpy(out + *at, s, n);
    *at += n;
}
/* Append the plain text of digits `c[0..n)` at positive `scale`, whose
 * adjusted exponent is at least -6: at most six zeros pad the fraction. */
static void dec_plain_text(char *out, size_t *at, const char *c, size_t n, int64_t scale) {
    if ((int64_t)n > scale) {
        dec_put(out, at, c, n - (size_t)scale);
        dec_put(out, at, ".", 1);
        dec_put(out, at, c + n - (size_t)scale, (size_t)scale);
        return;
    }
    dec_put(out, at, "0.", 2);
    for (int64_t i = (int64_t)n; i < scale; i++) {
        dec_put(out, at, "0", 1);
    }
    dec_put(out, at, c, n);
}
/* Append the E notation of digits `c[0..n)` with non-zero exponent
 * `adjusted`: one digit, the others after a point, then `E`, a `+` for a
 * positive exponent and the exponent. */
static void dec_scientific_text(char *out, size_t *at, const char *c, size_t n, int64_t adjusted) {
    dec_put(out, at, c, 1);
    if (n > 1) {
        dec_put(out, at, ".", 1);
        dec_put(out, at, c + 1, n - 1);
    }
    *at += (size_t)snprintf(out + *at, 24, adjusted > 0 ? "E+%lld" : "E%lld", (long long)adjusted);
}
/*
 * The text of exact `v` in the runtime-owned int_text_buf: a rational as
 * rat_print_text, a BigDecimal as BigDecimal.toString followed by `M` when
 * `suffix` (pr): plain digits at scale 0, a decimal point for a positive
 * scale with an adjusted exponent of at least -6, E notation otherwise.
 * Valid until the next integer text.
 */
static const char *exact_print_text(Value v, int suffix) {
    if (!num_is_bigdec(v)) {
        return rat_print_text(v, suffix);
    }
    BigView w;
    big_view(((const BigDec *)v)->unscaled, &w);
    int negative = w.sign < 0;
    w.sign = w.sign ? 1 : 0;
    size_t n;
    char *c = big_view_text(&w, 10, &n);
    int64_t scale = ((const BigDec *)v)->scale;
    int64_t adjusted = (int64_t)n - 1 - scale;
    int_text_reserve(n + 32);
    size_t at = 0;
    dec_put(int_text_buf, &at, "-", (size_t)negative);
    if (scale == 0) {
        dec_put(int_text_buf, &at, c, n);
    } else if (scale > 0 && adjusted >= -6) {
        dec_plain_text(int_text_buf, &at, c, n, scale);
    } else {
        dec_scientific_text(int_text_buf, &at, c, n, adjusted);
    }
    dec_put(int_text_buf, &at, "M", (size_t)(suffix != 0));
    int_text_buf[at] = '\0';
    free(c);
    return int_text_buf;
}

/* -- Parsing --------------------------------------------------------------- */

/* The NumberFormatException message for character `s[0]`, a UTF-8 sequence,
 * written to `buf`, which holds 128 bytes. Pure. */
static const char *dec_char_message(const char *s, size_t avail, char *buf) {
    unsigned char lead = (unsigned char)s[0];
    size_t n = lead < 0xC0 ? 1 : lead < 0xE0 ? 2 : lead < 0xF0 ? 3 : 4;
    n = n < avail ? n : avail;
    snprintf(buf, 128, "Character %.*s is neither a decimal digit number, decimal point, nor \"e\" notation exponential mark.",
             (int)n, s);
    return buf;
}
/* Stands for the JVM's message-less NumberFormatException, which an empty
 * text or a missing exponent raises. */
#define DEC_NO_MESSAGE ""
/*
 * Parse the exponent `s[0..n)` after an `e`, as BigDecimal.parseExp: an
 * optional sign and at most ten digits after leading zeros. Returns NULL with
 * `*exp` set, or the JVM message, DEC_NO_MESSAGE for a missing exponent. Pure.
 */
static const char *dec_parse_exponent(const char *s, size_t n, int64_t *exp) {
    size_t i = (n > 0 && (s[0] == '-' || s[0] == '+')) ? 1 : 0;
    if (i >= n) {
        return DEC_NO_MESSAGE;
    }
    while (n - i > 10 && s[i] == '0') {
        i++;
    }
    if (n - i > 10) {
        return "Too many nonzero exponent digits.";
    }
    int64_t e = 0;
    for (; i < n; i++) {
        if (s[i] < '0' || s[i] > '9') {
            return "Not a digit.";
        }
        e = e * 10 + (s[i] - '0');
    }
    *exp = s[0] == '-' ? -e : e;
    return *exp > INT32_MAX || *exp < INT32_MIN ? "Exponent overflow." : NULL;
}
/* The parse state of decimal text: digits kept so far, fraction digits and
 * the exponent. `digits` is owned scratch of the text's length. */
typedef struct {
    char *digits;
    size_t count;
    int64_t fraction;
    int64_t exp;
} DecParse;
/* Scan the significand and exponent of `s[0..len)` after the sign into `p`,
 * as the BigDecimal(String) loop. Returns NULL or the JVM message. Pure. */
static const char *dec_scan(const char *s, size_t len, DecParse *p, char *buf) {
    int dot = 0;
    for (size_t i = 0; i < len; i++) {
        char c = s[i];
        if (c >= '0' && c <= '9') {
            p->digits[p->count++] = c;
            p->fraction += dot;
        } else if (c == '.') {
            if (dot) {
                return "Character array contains more than one decimal point.";
            }
            dot = 1;
        } else if (c == 'e' || c == 'E') {
            const char *m = dec_parse_exponent(s + i + 1, len - i - 1, &p->exp);
            if (m) {
                return m;
            }
            break;
        } else {
            return dec_char_message(s + i, len - i, buf);
        }
    }
    return p->count ? NULL : "No digits found.";
}
/* Throw java.lang.NumberFormatException with JVM message `msg`, no message
 * for DEC_NO_MESSAGE. Does not return. */
static void dec_format_exception(const char *msg) {
    host_exception(DEC_FORMAT_EXCEPTION, msg[0] ? msg : NULL);
}
/*
 * The BigDecimal of text `s[0..len)`, as `new BigDecimal(String)`: an optional
 * sign, decimal digits with at most one point, then an optional exponent.
 * Malformed text throws NumberFormatException with the JDK 21 message.
 * GC: allocates; `s` need not stay valid across the allocation.
 */
static Value dec_from_text(const char *s, size_t len) {
    if (len == 0) {
        dec_format_exception(DEC_NO_MESSAGE);
    }
    size_t at = (s[0] == '-' || s[0] == '+') ? 1 : 0;
    DecParse p = {malloc(len + 1), 0, 0, 0};
    if (!p.digits) {
        die("sem memória");
    }
    char buf[128];
    const char *m = dec_scan(s + at, len - at, &p, buf);
    int64_t scale = p.fraction - p.exp;
    if (!m && (scale > INT32_MAX || scale < INT32_MIN)) {
        m = "Scale out of range.";
    }
    if (m) {
        free(p.digits);
        dec_format_exception(m);
    }
    int sign;
    size_t mlen;
    uint32_t *mag = big_parse_mag(p.digits, p.count, 10, &sign, &mlen);
    free(p.digits);
    mlen = big_trim(mag, mlen);
    DecTemp t = {{mlen ? (s[0] == '-' ? -1 : 1) : 0, mlen, mag}, scale};
    return dec_value(t);
}
/* Write to `out` the Double.toString text of finite non-zero `d` from its
 * shortest digits: plain for 10^-3 <= |d| < 10^7, otherwise d.dddE±x. Pure. */
static void dec_double_text(double d, char out[DEC_DOUBLE_TEXT]) {
    char e[DOUBLE_E_TEXT];
    double a = d < 0 ? -d : d;
    double_shortest_e(a, e);
    char digits[24];
    size_t n = 0;
    const char *p = e;
    for (; *p != 'e'; p++) {
        if (*p != '.') {
            digits[n++] = *p;
        }
    }
    while (n > 1 && digits[n - 1] == '0') {
        n--;
    }
    long x = strtol(p + 1, NULL, 10);
    size_t at = 0;
    dec_put(out, &at, "-", d < 0);
    int64_t fraction = (int64_t)n - 1 - x;
    if (a >= 1e-3 && a < 1e7 && fraction > 0) {
        dec_plain_text(out, &at, digits, n, fraction);
    } else if (a >= 1e-3 && a < 1e7) {
        dec_put(out, &at, digits, n);
        dec_put(out, &at, "0000000", (size_t)-fraction);
        dec_put(out, &at, ".0", 2);
    } else {
        dec_put(out, &at, digits, 1);
        dec_put(out, &at, ".", 1);
        dec_put(out, &at, n > 1 ? digits + 1 : "0", n > 1 ? n - 1 : 1);
        at += (size_t)snprintf(out + at, 16, "E%ld", x);
    }
    out[at] = '\0';
}
/* The BigDecimal of double `d`, as BigDecimal.valueOf: the decimal that
 * Double.toString spells, so 0.1 is 0.1M and -0.0 is 0.0M. NaN and the
 * infinities throw NumberFormatException at their first letter, as the JVM
 * parses their text. GC: allocates. */
static Value dec_from_double(double d) {
    if (d != d) {
        return dec_from_text("NaN", 3);
    }
    if (d - d != 0) {
        return d < 0 ? dec_from_text("-Infinity", 9) : dec_from_text("Infinity", 8);
    }
    if (d == 0) {
        return dec_from_text("0.0", 3);
    }
    char text[DEC_DOUBLE_TEXT];
    dec_double_text(d, text);
    return dec_from_text(text, strlen(text));
}

/* -- Runtime ABI ----------------------------------------------------------- */

/*
 * `(__cljn-to-bigdec x)`: `x` as a java.math.BigDecimal, as `bigdec` converts
 * it (ADR-0027, #914): a BigDecimal unchanged, an integer or Byte at scale 0, a
 * Ratio as its exact expansion (ArithmeticException DEC_NON_TERMINATING when
 * there is none), a double as dec_from_double and a string as
 * `new BigDecimal(String)` (NumberFormatException when malformed). nil for any
 * other value, which the compiled core rejects. GC: allocates; the caller
 * roots `x`. O(n²) in the digits of a string or Ratio.
 * ABI: counterpart `to_bigdec` in clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_to_bigdec(Value x) {
    x = num_unbyte(x);
    if (num_is_bigdec(x)) {
        return x;
    }
    if (num_is_rational(x)) {
        return dec_value(dec_of(x));
    }
    if (obj_type(x) == T_FLOAT) {
        return dec_from_double(((const Float *)x)->d);
    }
    if (obj_type(x) == T_STR) {
        return dec_from_text(((const Str *)x)->data, (size_t)((const Str *)x)->len);
    }
    return NIL;
}
/*
 * `(__cljn-bigdec-integer d)`: the integer part of BigDecimal `d` truncated
 * toward zero, a java.math.BigInteger, as BigDecimal.toBigInteger; nil when
 * `d` is not a BigDecimal. A fraction-only value gives zero without
 * computing 10^scale. GC: allocates once; the caller roots `d`. O(s·n) for a
 * scale of magnitude s.
 * ABI: counterpart `bigdec_integer` in clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_bigdec_integer(Value d) {
    if (!num_is_bigdec(d)) {
        return NIL;
    }
    DecTemp t = dec_of(d);
    BigView w;
    rat_temp_view(&t.unscaled, &w);
    if (t.scale <= 0) {
        dec_scale_up(&t.unscaled, -t.scale);
        return big_from_scratch(t.unscaled.sign, t.unscaled.mag, t.unscaled.len, BIG_JAVA);
    }
    if (t.unscaled.len == 0 || (uint64_t)t.scale >= rat_digits_bound(&w)) {
        return big_from_scratch(0, t.unscaled.mag, 0, BIG_JAVA);
    }
    BigView one;
    big_view(MK_FIX(1), &one);
    RatTemp ten = rat_scaled(&one, (size_t)t.scale);
    BigView tv;
    rat_temp_view(&ten, &tv);
    BigDivision q;
    big_divide(&w, &tv, &q);
    free(q.r);
    free(ten.mag);
    free(t.unscaled.mag);
    return big_from_scratch(t.unscaled.sign, q.q, q.qlen, BIG_JAVA);
}
