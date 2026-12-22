/*
 * Arbitrary-precision integer division: `quot` and `mod` over BigInts
 * (ADR-0027 §6, #910).
 *
 * Division of magnitudes uses Knuth's algorithm D (The Art of Computer
 * Programming, vol. 2, §4.3.1) in base 2^32, in the formulation of Hacker's
 * Delight (§9-2, divmnu): the divisor is normalized so its top limb has the
 * high bit set, each quotient limb is estimated from the top two limbs of the
 * running remainder, corrected at most twice, and the multiply-and-subtract
 * step adds the divisor back when the estimate was one too large.
 * A single-limb divisor uses big_div_small. Both run in O(m·n).
 *
 * A BigInt operand makes the result a clojure.lang.BigInt; a zero divisor
 * then throws the catchable ArithmeticException "Divide by zero", the message
 * of clojure.lang.BigInt. Two Long operands keep the ADR-0026 contract, whose
 * zero divisor is still fatal (#939).
 * GC: magnitudes are computed in owned scratch buffers; only the final
 * big_from_scratch allocates, and the operands stay rooted by the caller.
 */

/* The quotient and remainder magnitudes of one division, in scratch buffers
 * owned by the holder, with their untrimmed lengths. */
typedef struct {
    uint32_t *q;
    size_t qlen;
    uint32_t *r;
    size_t rlen;
} BigDivision;

/* Write `in[0..len)` shifted left by `s` bits (0..31) to `out` and return the
 * bits shifted out of the top limb. `out` may equal `in`. Pure. */
static uint32_t big_shift_left(uint32_t *out, const uint32_t *in, size_t len, unsigned s) {
    if (s == 0) {
        memmove(out, in, len * sizeof *out);
        return 0;
    }
    uint32_t top = len ? in[len - 1] >> (32 - s) : 0;
    for (size_t i = len; i > 1; i--) {
        out[i - 1] = (in[i - 1] << s) | (in[i - 2] >> (32 - s));
    }
    if (len) {
        out[0] = in[0] << s;
    }
    return top;
}
/* Write `in[0..len]` (len + 1 limbs) shifted right by `s` bits (0..31) to
 * `out[0..len)`. Pure. */
static void big_shift_right(uint32_t *out, const uint32_t *in, size_t len, unsigned s) {
    for (size_t i = 0; i < len; i++) {
        out[i] = s == 0 ? in[i] : (in[i] >> s) | (in[i + 1] << (32 - s));
    }
}
/* floor(t / 2^32) for a signed 64-bit `t`, without shifting a negative value. Pure. */
static int64_t big_floor_shift32(int64_t t) {
    return (t - (int64_t)(uint32_t)t) / ((int64_t)1 << 32);
}
/* The estimate of the next quotient limb from the top limbs `u[n-2..n]` of the
 * running remainder and the normalized divisor `v[0..n)`, n >= 2: Knuth's
 * qhat, corrected until it is at most one too large. Pure. */
static uint64_t big_estimate(const uint32_t *u, const uint32_t *v, size_t n) {
    const uint64_t base = (uint64_t)1 << 32;
    uint64_t top = ((uint64_t)u[n] << 32) | u[n - 1];
    uint64_t qhat = top / v[n - 1];
    uint64_t rhat = top % v[n - 1];
    while (qhat >= base || qhat * v[n - 2] > ((rhat << 32) | u[n - 2])) {
        qhat--;
        rhat += v[n - 1];
        if (rhat >= base) {
            break;
        }
    }
    return qhat;
}
/* Subtract `qhat · v[0..n)` from the remainder window `u[0..n]` and return the
 * quotient limb: `qhat`, or `qhat - 1` after adding `v` back when the window
 * went negative. Pure. */
static uint32_t big_sub_product(uint32_t *u, const uint32_t *v, size_t n, uint64_t qhat) {
    int64_t k = 0;
    for (size_t i = 0; i < n; i++) {
        uint64_t p = qhat * v[i];
        int64_t t = (int64_t)u[i] - k - (int64_t)(p & 0xFFFFFFFFu);
        u[i] = (uint32_t)t;
        k = (int64_t)(p >> 32) - big_floor_shift32(t);
    }
    int64_t t = (int64_t)u[n] - k;
    u[n] = (uint32_t)t;
    if (t >= 0) {
        return (uint32_t)qhat;
    }
    uint64_t carry = 0;
    for (size_t i = 0; i < n; i++) {
        carry += (uint64_t)u[i] + v[i];
        u[i] = (uint32_t)carry;
        carry >>= 32;
    }
    u[n] += (uint32_t)carry;
    return (uint32_t)(qhat - 1);
}
/*
 * Algorithm D: write the quotient of trimmed magnitudes `u[0..m)` by `v[0..n)`,
 * with n >= 2 and m >= n, to `q[0..m-n+1)` and the remainder to `r[0..n)`.
 * Ownership: allocates and frees its normalized copies. Fatal on OOM.
 */
static void big_divmod_knuth(uint32_t *q, uint32_t *r, const uint32_t *u, size_t m,
                             const uint32_t *v, size_t n) {
    unsigned s = (unsigned)__builtin_clz(v[n - 1]);
    uint32_t *vn = big_scratch(n);
    uint32_t *un = big_scratch(m + 1);
    big_shift_left(vn, v, n, s);
    un[m] = big_shift_left(un, u, m, s);
    for (size_t j = m - n + 1; j > 0; j--) {
        q[j - 1] = big_sub_product(un + j - 1, vn, n, big_estimate(un + j - 1, vn, n));
    }
    big_shift_right(r, un, n, s);
    free(un);
    free(vn);
}
/*
 * Divide magnitude `a` by non-zero magnitude `b` into `d`: the truncated
 * quotient and the remainder, both as scratch buffers that the caller frees
 * or hands to big_from_scratch. O(m·n). Fatal on OOM.
 */
static void big_divide(const BigView *a, const BigView *b, BigDivision *d) {
    d->q = big_scratch(a->len + 1);
    d->r = big_scratch(b->len + 1);
    if (big_cmp_mag(a->limbs, a->len, b->limbs, b->len) < 0) {
        memcpy(d->r, a->limbs, a->len * sizeof *d->r);
        d->qlen = 0;
        d->rlen = a->len;
        return;
    }
    if (b->len == 1) {
        memcpy(d->q, a->limbs, a->len * sizeof *d->q);
        d->r[0] = big_div_small(d->q, a->len, b->limbs[0]);
        d->qlen = a->len;
        d->rlen = 1;
        return;
    }
    big_divmod_knuth(d->q, d->r, a->limbs, a->len, b->limbs, b->len);
    d->qlen = a->len - b->len + 1;
    d->rlen = b->len;
}
/* Fill the views of integers `a` and `b` for operation `op`, terminating with
 * the numeric diagnostic for a non-integer and throwing "Divide by zero" for a
 * zero divisor of a BigInt (ADR-0027 §3). A zero divisor of a non-integer
 * keeps the fatal "divisão por zero" checked before the dividend (#939, #940).
 * GC: may allocate only to throw. */
static void big_division_views(Value a, Value b, const char *op, BigView *x, BigView *y) {
    if (!num_is_integer(b)) {
        num_need_int64(b, op);
    }
    big_view(b, y);
    if (y->sign == 0 && !num_is_integer(a)) {
        die("divisão por zero");
    }
    if (!num_is_integer(a)) {
        num_need_int64(a, op);
    }
    big_view(a, x);
    if (y->sign == 0) {
        arith_exception("Divide by zero");
    }
}
/* The Long `quot` of ADR-0026: truncated, MIN/-1 is MIN, and a zero divisor
 * is fatal (#939). GC: may allocate a box. */
static Value long_quot(int64_t x, int64_t y) {
    if (y == 0) {
        die("divisão por zero");
    }
    return num_long(y == -1 ? (int64_t)(0 - (uint64_t)x) : x / y);
}
/* The Long floored `mod` of ADR-0026, without the INT64_MIN % -1 trap; a zero
 * divisor is fatal (#939). GC: may allocate a box. */
static Value long_mod(int64_t x, int64_t y) {
    if (y == 0) {
        die("divisão por zero");
    }
    int64_t r = y == -1 ? 0 : x % y;
    if (r != 0 && ((r < 0) != (y < 0))) {
        r += y;
    }
    return num_long(r);
}
/*
 * `(quot a b)` for integers: truncated toward zero. Two Longs follow
 * long_quot; a BigInt operand gives a clojure.lang.BigInt and a zero divisor
 * the catchable "Divide by zero". A non-integer terminates with
 * "argumento não-numérico em quot". GC: may allocate; the caller roots both.
 */
static Value int_quot(Value a, Value b) {
    a = num_unbyte(a);
    b = num_unbyte(b);
    if (num_is_int64(a) && num_is_int64(b)) {
        return long_quot(num_int64(a), num_int64(b));
    }
    BigView x;
    BigView y;
    big_division_views(a, b, "quot", &x, &y);
    BigDivision d;
    big_divide(&x, &y, &d);
    free(d.r);
    return big_from_scratch(x.sign * y.sign, d.q, d.qlen, BIG_CLOJURE);
}
/*
 * `(mod a b)` for integers: floored, so a non-zero result has the sign of
 * `b`. Two Longs follow long_mod; a BigInt operand gives a clojure.lang.BigInt
 * and a zero divisor the catchable "Divide by zero". A non-integer terminates
 * with "argumento não-numérico em mod". GC: may allocate; the caller roots both.
 */
static Value int_mod(Value a, Value b) {
    a = num_unbyte(a);
    b = num_unbyte(b);
    if (num_is_int64(a) && num_is_int64(b)) {
        return long_mod(num_int64(a), num_int64(b));
    }
    BigView x;
    BigView y;
    big_division_views(a, b, "mod", &x, &y);
    BigDivision d;
    big_divide(&x, &y, &d);
    free(d.q);
    size_t rlen = big_trim(d.r, d.rlen);
    if (rlen == 0 || x.sign == y.sign) {
        return big_from_scratch(x.sign, d.r, rlen, BIG_CLOJURE);
    }
    /* r and b have opposite signs: mod = b + r, of magnitude |b| - |r|. */
    uint32_t *m = big_scratch(y.len);
    big_sub_mag(m, y.limbs, y.len, d.r, rlen);
    free(d.r);
    return big_from_scratch(y.sign, m, y.len, BIG_CLOJURE);
}
