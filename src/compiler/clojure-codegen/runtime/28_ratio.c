/*
 * Rational numbers: clojure.lang.Ratio and exact `/` (ADR-0027, #912).
 *
 * A T_RATIO holds a numerator and a denominator, both java.math.BigInteger
 * flavored T_BIGINTs, reduced by their gcd with a positive denominator above 1;
 * a quotient whose denominator reduces to 1 is an integer instead. The rational
 * operations accept integers as ratios over 1: `+ - *` return a BigInt for an
 * integer result, as clojure.lang.Numbers does, while `/` of two Longs returns
 * a Long when exact. A Ratio converts to double through 16 significant decimal
 * digits rounded half to even, as Ratio.doubleValue uses MathContext.DECIMAL64.
 *
 * Products and gcds are computed in owned scratch buffers (RatTemp) that each
 * operation frees on every path; comparison, equality and the double value
 * allocate no heap object. Arithmetic allocates its result with collection
 * disabled, so its intermediate objects need no roots.
 * GC: T_RATIO has two Value edges, traced by gc_mark. Complexity, in limbs:
 * O(n·m) products and O(n²) gcd steps of Euclid's algorithm.
 */

/* An owned signed scratch integer: sign, trimmed length and magnitude buffer.
 * Ownership: whoever holds it frees `mag` or hands it to big_from_scratch. */
typedef struct {
    int sign;
    size_t len;
    uint32_t *mag;
} RatTemp;

/* A view of a rational as numerator over a positive denominator. Both views
 * borrow the operand's limbs or their own `small` storage, so a RatView is
 * used only through its address. */
typedef struct {
    BigView num;
    BigView den;
} RatView;

/* Whether `v` is a rational: an integer (num_is_integer) or a Ratio. Pure. */
static int num_is_rational(Value v) {
    return num_is_integer(v) || obj_type(v) == T_RATIO;
}
/* Fill `r` with rational `v`: a Ratio's parts, or an integer over 1. Pure;
 * `v` stays rooted while `r` is used. */
static void rat_view(Value v, RatView *r) {
    if (obj_type(v) == T_RATIO) {
        big_view(((const Ratio *)v)->num, &r->num);
        big_view(((const Ratio *)v)->den, &r->den);
        return;
    }
    big_view(v, &r->num);
    big_view(MK_FIX(1), &r->den);
}
/* A view of scratch integer `t`. Pure. */
static void rat_temp_view(const RatTemp *t, BigView *w) {
    w->sign = t->sign;
    w->len = t->len;
    w->limbs = t->mag;
}
/* The scratch product `a * b`, trimmed: big_divide needs a divisor without a
 * leading zero limb. Fatal on OOM. */
static RatTemp rat_mul_temp(const BigView *a, const BigView *b) {
    RatTemp t;
    t.mag = big_scratch(a->len + b->len);
    t.len = big_trim(t.mag, big_mul_mag(t.mag, a->limbs, a->len, b->limbs, b->len));
    t.sign = t.len ? a->sign * b->sign : 0;
    return t;
}
/* The scratch sum `a + bsign·b` of scratch integers, freeing both. */
static RatTemp rat_add_temp(RatTemp a, RatTemp b, int bsign) {
    int sb = b.sign * bsign;
    RatTemp t;
    t.mag = big_scratch((a.len > b.len ? a.len : b.len) + 1);
    if (a.sign == 0 || sb == 0 || a.sign == sb) {
        t.len = big_add_mag(t.mag, a.mag, a.len, b.mag, b.len);
        t.sign = a.sign ? a.sign : sb;
    } else if (big_cmp_mag(a.mag, a.len, b.mag, b.len) >= 0) {
        t.len = big_sub_mag(t.mag, a.mag, a.len, b.mag, b.len);
        t.sign = a.sign;
    } else {
        t.len = big_sub_mag(t.mag, b.mag, b.len, a.mag, a.len);
        t.sign = sb;
    }
    t.len = big_trim(t.mag, t.len);
    t.sign = t.len ? t.sign : 0;
    free(a.mag);
    free(b.mag);
    return t;
}
/* The scratch magnitude of gcd(|a|, |b|) by Euclid's algorithm over
 * big_divide; `b` is not zero. O(n²) per step. */
static RatTemp rat_gcd(const BigView *a, const BigView *b) {
    RatTemp x = {1, a->len, big_scratch(a->len)};
    RatTemp y = {1, b->len, big_scratch(b->len)};
    memcpy(x.mag, a->limbs, a->len * sizeof *x.mag);
    memcpy(y.mag, b->limbs, b->len * sizeof *y.mag);
    while (y.len) {
        BigView xv;
        BigView yv;
        rat_temp_view(&x, &xv);
        rat_temp_view(&y, &yv);
        BigDivision d;
        big_divide(&xv, &yv, &d);
        free(d.q);
        free(x.mag);
        x = y;
        y.mag = d.r;
        y.len = big_trim(d.r, d.rlen);
    }
    free(y.mag);
    return x;
}
/* The scratch quotient of `a` by `g`, which divides it exactly. */
static RatTemp rat_exact_quotient(const BigView *a, const RatTemp *g) {
    BigView gv;
    rat_temp_view(g, &gv);
    BigDivision d;
    big_divide(a, &gv, &d);
    free(d.r);
    RatTemp q = {a->sign, big_trim(d.q, d.qlen), d.q};
    return q;
}
/* The integer `t` (freed) as a Value: a Long when `long_ok` and it fits,
 * otherwise a clojure.lang.BigInt. GC: allocates. */
static Value rat_integer_value(RatTemp t, int long_ok) {
    Value v = big_from_scratch(t.sign, t.mag, t.len, BIG_CLOJURE);
    int64_t n;
    if (long_ok && int_as_int64(v, &n)) {
        return num_long(n);
    }
    return v;
}
/*
 * The rational `num / den` of scratch integers, both freed: a reduced
 * T_RATIO, or the integer quotient when the denominator reduces to 1 (a Long
 * only when `long_ok`). `den` is not zero. GC: allocates with collection
 * disabled, so the parts need no roots; the result is unrooted on return.
 */
static Value rat_from_temps(RatTemp num, RatTemp den, int long_ok) {
    if (den.sign < 0) {
        num.sign = -num.sign;
        den.sign = 1;
    }
    if (num.len == 0) {
        free(den.mag);
        return rat_integer_value(num, long_ok);
    }
    BigView nv;
    BigView dv;
    rat_temp_view(&num, &nv);
    rat_temp_view(&den, &dv);
    RatTemp g = rat_gcd(&nv, &dv);
    RatTemp n = rat_exact_quotient(&nv, &g);
    RatTemp d = rat_exact_quotient(&dv, &g);
    free(g.mag);
    free(num.mag);
    free(den.mag);
    if (d.len == 1 && d.mag[0] == 1) {
        free(d.mag);
        return rat_integer_value(n, long_ok);
    }
    gc_disabled++;
    Ratio *r = (Ratio *)obj_alloc(sizeof(Ratio), T_RATIO);
    GC_INIT(r->num, big_from_scratch(n.sign, n.mag, n.len, BIG_JAVA));
    GC_INIT(r->den, big_from_scratch(1, d.mag, d.len, BIG_JAVA));
    gc_disabled--;
    return (Value)r;
}
/* The sum `a + bsign·b` of rationals, at least one a Ratio. GC: allocates. */
static Value rat_add_views(const RatView *a, const RatView *b, int bsign) {
    RatTemp left = rat_mul_temp(&a->num, &b->den);
    RatTemp right = rat_mul_temp(&b->num, &a->den);
    RatTemp num = rat_add_temp(left, right, bsign);
    return rat_from_temps(num, rat_mul_temp(&a->den, &b->den), 0);
}
/* `a + b` (bsign 1) or `a - b` (bsign -1) for rationals: int_add/int_sub for
 * two integers, otherwise the reduced rational. GC: may allocate; the caller
 * roots `a` and `b`. */
static Value rat_add(Value a, Value b, int bsign) {
    if (num_is_integer(a) && num_is_integer(b)) {
        return bsign > 0 ? int_add(a, b) : int_sub(a, b);
    }
    RatView x;
    RatView y;
    rat_view(a, &x);
    rat_view(b, &y);
    return rat_add_views(&x, &y, bsign);
}
/* `a * b` for rationals, as rat_add. GC: may allocate; the caller roots both. */
static Value rat_mul(Value a, Value b) {
    if (num_is_integer(a) && num_is_integer(b)) {
        return int_mul(a, b);
    }
    RatView x;
    RatView y;
    rat_view(a, &x);
    rat_view(b, &y);
    return rat_from_temps(rat_mul_temp(&x.num, &y.num), rat_mul_temp(&x.den, &y.den), 0);
}
/*
 * `a / b` for rationals (ADR-0027 §3): the integer quotient when exact (a Long
 * for two Longs that fits, otherwise a BigInt) or a reduced Ratio. A zero
 * divisor throws the catchable ArithmeticException "Divide by zero".
 * GC: may allocate; the caller roots `a` and `b`.
 */
static Value rat_div(Value a, Value b) {
    RatView x;
    RatView y;
    rat_view(a, &x);
    rat_view(b, &y);
    if (y.num.sign == 0) {
        arith_exception("Divide by zero");
    }
    int long_ok = num_is_int64(a) && num_is_int64(b);
    return rat_from_temps(rat_mul_temp(&x.num, &y.den), rat_mul_temp(&x.den, &y.num), long_ok);
}
/* -1, 0 or 1 as rational `a` is below, equal to or above rational `b`, by
 * cross-multiplying over the positive denominators. Allocates no heap object. */
static int rat_compare(Value a, Value b) {
    if (num_is_integer(a) && num_is_integer(b)) {
        return int_compare(a, b);
    }
    RatView x;
    RatView y;
    rat_view(a, &x);
    rat_view(b, &y);
    RatTemp left = rat_mul_temp(&x.num, &y.den);
    RatTemp right = rat_mul_temp(&y.num, &x.den);
    int c = left.sign != right.sign ? (left.sign > right.sign ? 1 : -1)
                                    : left.sign * big_cmp_mag(left.mag, left.len, right.mag, right.len);
    free(left.mag);
    free(right.mag);
    return c;
}
/* Whether rationals `a` and `b` are `=`: integers by value, Ratios by parts;
 * an integer never equals a Ratio, which is never whole. Pure. */
static int rat_equal(Value a, Value b) {
    if (num_is_integer(a) && num_is_integer(b)) {
        return int_equal(a, b);
    }
    if (obj_type(a) != T_RATIO || obj_type(b) != T_RATIO) {
        return 0;
    }
    const Ratio *x = (const Ratio *)a;
    const Ratio *y = (const Ratio *)b;
    return int_equal(x->num, y->num) && int_equal(x->den, y->den);
}

/* The significant digits of DECIMAL64, the precision of Ratio.doubleValue. */
#define RAT_DECIMAL_DIGITS 16

/* An upper bound on the decimal digit count of non-zero magnitude `w`, at most
 * one above the exact count: floor(bits·log10 2) + 1. Pure. */
static size_t rat_digits_bound(const BigView *w) {
    return (size_t)((double)big_bit_length(w) * 0.30102999566398120) + 1;
}
/* The scratch magnitude `|w| · 10^s`. O(s·n). Fatal on OOM. */
static RatTemp rat_scaled(const BigView *w, size_t s) {
    RatTemp t = {1, w->len, big_scratch(w->len + s / 9 + 2)};
    memcpy(t.mag, w->limbs, w->len * sizeof *t.mag);
    for (size_t i = 0; i < s; i++) {
        uint32_t carry = big_mul_add_small(t.mag, t.len, 10, 0);
        if (carry) {
            t.mag[t.len++] = carry;
        }
    }
    return t;
}
/*
 * Round the decimal digits `text[0..len)`, followed by a remainder that is
 * non-zero when `sticky`, to RAT_DECIMAL_DIGITS digits half to even, in place.
 * Returns 1 when rounding carried into a new leading digit (all nines), which
 * the caller adds to the exponent; `text` then reads 1000…0. Pure.
 */
static int rat_round_digits(char *text, size_t len, int sticky) {
    const size_t keep = RAT_DECIMAL_DIGITS;
    char next = text[keep];
    for (size_t i = keep + 1; i < len && !sticky; i++) {
        sticky = text[i] != '0';
    }
    int odd = (text[keep - 1] - '0') % 2;
    if (next < '5' || (next == '5' && !sticky && !odd)) {
        return 0;
    }
    size_t i = keep;
    while (i > 0 && text[i - 1] == '9') {
        text[--i] = '0';
    }
    if (i > 0) {
        text[i - 1]++;
        return 0;
    }
    text[0] = '1';
    return 1;
}
/*
 * The double of Ratio view `r` as Ratio.doubleValue computes it: the quotient
 * rounded half to even to 16 significant digits (MathContext.DECIMAL64), then
 * read as the nearest double, which strtod gives as BigDecimal.doubleValue
 * does. `|num| · 10^s / den` with s chosen for at least 18 quotient digits
 * yields the digits and the sticky remainder. Allocates no heap object.
 */
static double rat_view_to_double(const RatView *r) {
    long shift = (long)rat_digits_bound(&r->den) - (long)rat_digits_bound(&r->num) + 20;
    size_t s = shift > 0 ? (size_t)shift : 0;
    RatTemp m = rat_scaled(&r->num, s);
    BigView mv;
    rat_temp_view(&m, &mv);
    BigDivision d;
    big_divide(&mv, &r->den, &d);
    int sticky = big_trim(d.r, d.rlen) != 0;
    BigView qv = {1, big_trim(d.q, d.qlen), d.q, {0, 0}};
    size_t len;
    char *text = big_view_text(&qv, 10, &len);
    long exponent = (long)len - 1 - (long)s + rat_round_digits(text, len, sticky);
    char literal[48];
    snprintf(literal, sizeof literal, "%c.%.15se%ld", text[0], text + 1, exponent);
    free(text);
    free(d.q);
    free(d.r);
    free(m.mag);
    double x = strtod(literal, NULL);
    return r->num.sign < 0 ? -x : x;
}
/* The double of rational `v`: an integer correctly rounded (int_to_double),
 * a Ratio as Ratio.doubleValue (rat_view_to_double). Allocates no heap object. */
static double rat_to_double(Value v) {
    if (obj_type(v) != T_RATIO) {
        return int_to_double(v);
    }
    RatView r;
    rat_view(v, &r);
    return rat_view_to_double(&r);
}
/* The printed text of rational `v` in the runtime-owned int_text_buf: an
 * integer as int_print_text (`suffix` adds a BigInt's `N`), a Ratio as
 * `num/den` in both pr and str. Valid until the next integer text. */
static const char *rat_print_text(Value v, int suffix) {
    if (obj_type(v) != T_RATIO) {
        return int_print_text(v, suffix);
    }
    BigView n;
    BigView d;
    big_view(((const Ratio *)v)->num, &n);
    big_view(((const Ratio *)v)->den, &d);
    size_t nl;
    size_t dl;
    char *nt = big_view_text(&n, 10, &nl);
    char *dt = big_view_text(&d, 10, &dl);
    int_text_reserve(nl + dl + 2);
    memcpy(int_text_buf, nt, nl);
    int_text_buf[nl] = '/';
    memcpy(int_text_buf + nl + 1, dt, dl);
    int_text_buf[nl + dl + 1] = '\0';
    free(nt);
    free(dt);
    return int_text_buf;
}
/*
 * `(__cljn-ratio-part r part)`: the numerator (`part` 0) or the denominator
 * (`part` 1) of Ratio `r`, a java.math.BigInteger; nil when `r` is not a
 * Ratio, for which the compiled core throws ClassCastException (ADR-0027,
 * #912). Pure: returns a field without allocating.
 * ABI: counterpart `ratio_part` in clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_ratio_part(Value r, Value part) {
    if (obj_type(r) != T_RATIO) {
        return NIL;
    }
    return part == MK_FIX(0) ? ((const Ratio *)r)->num : ((const Ratio *)r)->den;
}
