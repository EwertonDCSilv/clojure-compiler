/*
 * Arbitrary-precision integers: clojure.lang.BigInt and java.math.BigInteger
 * (ADR-0027, #909).
 *
 * A T_BIGINT holds a sign, a class flavor and a little-endian magnitude of
 * 32-bit limbs inline. Both flavors share every operation, and arithmetic
 * returns clojure.lang.BigInt, as clojure.lang.Numbers does. Unlike a T_LONG
 * box, a BigInt is not normalized: `2N` keeps its class and prints with `N`,
 * while `=`, `hash` and `compare` treat it as the integer of the same value.
 *
 * Operations read any integer (fixnum, boxed Long or BigInt) through a BigView,
 * which does not allocate. Pure limb algorithms are static and allocate
 * nothing. An operation computes its result in an owned scratch buffer, then
 * `big_from_scratch` copies it into one T_BIGINT allocated at its final length
 * and frees the buffer on every path, before any throw.
 * Complexity, in limbs: addition and subtraction O(n + m), multiplication
 * O(n·m), parsing and text in any radix O(n²).
 * GC: T_BIGINT is a leaf. obj_alloc is a safepoint; the collector does not move
 * objects, so a view of an operand rooted by the caller stays valid across it.
 */

/* The largest magnitude in limbs: 2^31 bits, the java.math.BigInteger limit. */
#define BIG_MAX_LIMBS ((size_t)1 << 26)
/* The JVM message for a magnitude past BIG_MAX_LIMBS. */
#define BIG_OVERFLOW_MESSAGE "BigInteger would overflow supported range"

/* A read-only view of an integer's sign and magnitude. `limbs` points into a
 * BigInt or into `small`, so a view is only used through its address. */
typedef struct {
    int sign;
    size_t len;
    const uint32_t *limbs;
    uint32_t small[2];
} BigView;

/* Whether `v` is an integer of the Long or BigInt categories: a fixnum, boxed
 * Long or T_BIGINT. Callers widen Bytes first. Pure. */
static int num_is_integer(Value v) {
    return num_is_int64(v) || obj_type(v) == T_BIGINT;
}
/* Fill `w` with a view of integer `v`, a fixnum, boxed Long or BigInt. The
 * view borrows a BigInt's limbs, so `v` stays rooted while `w` is used. Pure. */
static void big_view(Value v, BigView *w) {
    if (obj_type(v) == T_BIGINT) {
        const BigInt *b = (const BigInt *)v;
        w->sign = b->sign;
        w->len = b->len;
        w->limbs = b->limbs;
        return;
    }
    int64_t n = num_int64(v);
    uint64_t mag = n < 0 ? 0 - (uint64_t)n : (uint64_t)n;
    w->small[0] = (uint32_t)mag;
    w->small[1] = (uint32_t)(mag >> 32);
    w->sign = (n > 0) - (n < 0);
    w->len = w->small[1] ? 2 : (w->small[0] ? 1 : 0);
    w->limbs = w->small;
}

/* -- Pure magnitude algorithms ------------------------------------------- */

/* The length of magnitude `m[0..len)` without its leading zero limbs. Pure. */
static size_t big_trim(const uint32_t *m, size_t len) {
    while (len > 0 && m[len - 1] == 0) {
        len--;
    }
    return len;
}
/* -1, 0 or 1 as trimmed magnitude `a` is below, equal to or above trimmed
 * magnitude `b`. Pure. */
static int big_cmp_mag(const uint32_t *a, size_t na, const uint32_t *b, size_t nb) {
    if (na != nb) {
        return na < nb ? -1 : 1;
    }
    for (size_t i = na; i > 0; i--) {
        if (a[i - 1] != b[i - 1]) {
            return a[i - 1] < b[i - 1] ? -1 : 1;
        }
    }
    return 0;
}
/* Write `a + b` to `out`, which has room for max(na, nb) + 1 limbs, and return
 * that untrimmed length. Pure. */
static size_t big_add_mag(uint32_t *out, const uint32_t *a, size_t na, const uint32_t *b, size_t nb) {
    if (na < nb) {
        return big_add_mag(out, b, nb, a, na);
    }
    uint64_t carry = 0;
    for (size_t i = 0; i < na; i++) {
        carry += (uint64_t)a[i] + (i < nb ? b[i] : 0);
        out[i] = (uint32_t)carry;
        carry >>= 32;
    }
    out[na] = (uint32_t)carry;
    return na + 1;
}
/* Write `a - b` to `out`, which has room for `na` limbs, and return `na`, the
 * untrimmed length. Requires magnitude `a` >= magnitude `b`. Pure. */
static size_t big_sub_mag(uint32_t *out, const uint32_t *a, size_t na, const uint32_t *b, size_t nb) {
    uint64_t borrow = 0;
    for (size_t i = 0; i < na; i++) {
        uint64_t take = (uint64_t)(i < nb ? b[i] : 0) + borrow;
        uint64_t have = a[i];
        out[i] = (uint32_t)(have - take);
        borrow = have < take;
    }
    return na;
}
/* Write `a * b` to `out`, which has room for na + nb limbs, and return that
 * untrimmed length. Schoolbook O(na·nb); every partial sum fits 64 bits
 * because (2^32 - 1)^2 + 2·(2^32 - 1) = 2^64 - 1. Pure. */
static size_t big_mul_mag(uint32_t *out, const uint32_t *a, size_t na, const uint32_t *b, size_t nb) {
    memset(out, 0, (na + nb) * sizeof *out);
    for (size_t i = 0; i < na; i++) {
        uint64_t carry = 0;
        for (size_t j = 0; j < nb; j++) {
            carry += (uint64_t)a[i] * b[j] + out[i + j];
            out[i + j] = (uint32_t)carry;
            carry >>= 32;
        }
        out[i + nb] = (uint32_t)carry;
    }
    return na + nb;
}
/* Replace `m[0..len)` with `m * mul + add` and return the carry-out limb. Pure. */
static uint32_t big_mul_add_small(uint32_t *m, size_t len, uint32_t mul, uint32_t add) {
    uint64_t carry = add;
    for (size_t i = 0; i < len; i++) {
        carry += (uint64_t)m[i] * mul;
        m[i] = (uint32_t)carry;
        carry >>= 32;
    }
    return (uint32_t)carry;
}
/* Replace `m[0..len)` with `m / d`, for `d` > 0, and return the remainder. Pure. */
static uint32_t big_div_small(uint32_t *m, size_t len, uint32_t d) {
    uint64_t rem = 0;
    for (size_t i = len; i > 0; i--) {
        uint64_t cur = (rem << 32) | m[i - 1];
        m[i - 1] = (uint32_t)(cur / d);
        rem = cur % d;
    }
    return (uint32_t)rem;
}
/* The value of ASCII digit `c` in radixes up to 36, or 36 for any other byte. Pure. */
static unsigned big_digit(char c) {
    if (c >= '0' && c <= '9') {
        return (unsigned)(c - '0');
    }
    if (c >= 'a' && c <= 'z') {
        return (unsigned)(c - 'a') + 10;
    }
    if (c >= 'A' && c <= 'Z') {
        return (unsigned)(c - 'A') + 10;
    }
    return 36;
}

/* -- Allocation ------------------------------------------------------------ */

/* A new zeroed scratch magnitude of `n` limbs, at least one. Ownership: the
 * caller frees it or hands it to big_from_scratch. Fatal on OOM. */
static uint32_t *big_scratch(size_t n) {
    uint32_t *m = calloc(n ? n : 1, sizeof *m);
    if (!m) {
        die("sem memória");
    }
    return m;
}
/*
 * The T_BIGINT of `flavor` with sign `sign` and magnitude `mag[0..len)`. `mag`
 * is a scratch buffer that this function frees on every path. Leading zero
 * limbs are dropped, and a zero magnitude gets sign 0. Throws the catchable
 * ArithmeticException BIG_OVERFLOW_MESSAGE past BIG_MAX_LIMBS, as the JVM does.
 * GC: a safepoint; the new object is unrooted on return.
 */
static Value big_from_scratch(int sign, uint32_t *mag, size_t len, int flavor) {
    len = big_trim(mag, len);
    if (len > BIG_MAX_LIMBS) {
        free(mag);
        arith_exception(BIG_OVERFLOW_MESSAGE);
    }
    BigInt *b = (BigInt *)obj_alloc(sizeof(BigInt) + len * sizeof(uint32_t), T_BIGINT);
    b->sign = (int8_t)(len ? sign : 0);
    b->flavor = (uint8_t)flavor;
    b->len = (uint32_t)len;
    memcpy(b->limbs, mag, len * sizeof(uint32_t));
    free(mag);
    return (Value)b;
}

/* -- Signed arithmetic over views ------------------------------------------ */

/* The clojure.lang.BigInt `a + bsign·b`, where `bsign` is 1 for a sum and -1
 * for a difference. GC: a safepoint; see the header for the views. */
static Value big_add_views(const BigView *a, const BigView *b, int bsign) {
    int sb = b->sign * bsign;
    uint32_t *out = big_scratch((a->len > b->len ? a->len : b->len) + 1);
    size_t len;
    int sign;
    if (a->sign == 0 || sb == 0 || a->sign == sb) {
        len = big_add_mag(out, a->limbs, a->len, b->limbs, b->len);
        sign = a->sign ? a->sign : sb;
    } else if (big_cmp_mag(a->limbs, a->len, b->limbs, b->len) >= 0) {
        len = big_sub_mag(out, a->limbs, a->len, b->limbs, b->len);
        sign = a->sign;
    } else {
        len = big_sub_mag(out, b->limbs, b->len, a->limbs, a->len);
        sign = sb;
    }
    return big_from_scratch(sign, out, len, BIG_CLOJURE);
}
/* The clojure.lang.BigInt `a * b`. Throws BIG_OVERFLOW_MESSAGE before
 * computing a product that cannot fit. GC: a safepoint. */
static Value big_mul_views(const BigView *a, const BigView *b) {
    if (a->len + b->len > BIG_MAX_LIMBS + 1) {
        arith_exception(BIG_OVERFLOW_MESSAGE);
    }
    uint32_t *out = big_scratch(a->len + b->len);
    size_t len = big_mul_mag(out, a->limbs, a->len, b->limbs, b->len);
    return big_from_scratch(a->sign * b->sign, out, len, BIG_CLOJURE);
}

/* -- Integer operations of the runtime slow paths --------------------------- */

/* `a + b` for integers `a` and `b` (fixnum, boxed Long or BigInt): Long
 * arithmetic, which throws "long overflow" past 2^63 (ADR-0026), when both are
 * Longs; otherwise a clojure.lang.BigInt (ADR-0027 §3). GC: may allocate; the
 * caller roots `a` and `b`. */
static Value int_add(Value a, Value b) {
    if (num_is_int64(a) && num_is_int64(b)) {
        return long_add(num_int64(a), num_int64(b));
    }
    BigView x;
    BigView y;
    big_view(a, &x);
    big_view(b, &y);
    return big_add_views(&x, &y, 1);
}
/* `a - b` for integers, as int_add. GC: may allocate; the caller roots both. */
static Value int_sub(Value a, Value b) {
    if (num_is_int64(a) && num_is_int64(b)) {
        return long_sub(num_int64(a), num_int64(b));
    }
    BigView x;
    BigView y;
    big_view(a, &x);
    big_view(b, &y);
    return big_add_views(&x, &y, -1);
}
/* `a * b` for integers, as int_add. GC: may allocate; the caller roots both. */
static Value int_mul(Value a, Value b) {
    if (num_is_int64(a) && num_is_int64(b)) {
        return long_mul(num_int64(a), num_int64(b));
    }
    BigView x;
    BigView y;
    big_view(a, &x);
    big_view(b, &y);
    return big_mul_views(&x, &y);
}
/* -1, 0 or 1 as integer `a` is below, equal to or above integer `b`, whatever
 * their representations and flavors (ADR-0027 §4). Pure. */
static int int_compare(Value a, Value b) {
    if (num_is_int64(a) && num_is_int64(b)) {
        int64_t x = num_int64(a);
        int64_t y = num_int64(b);
        return (x > y) - (x < y);
    }
    BigView x;
    BigView y;
    big_view(a, &x);
    big_view(b, &y);
    if (x.sign != y.sign) {
        return x.sign < y.sign ? -1 : 1;
    }
    return x.sign * big_cmp_mag(x.limbs, x.len, y.limbs, y.len);
}
/* Whether integers `a` and `b` have the same value: Clojure `=` within the
 * integer category (ADR-0027 §4). Pure. */
static int int_equal(Value a, Value b) {
    return int_compare(a, b) == 0;
}
/* Whether integer `v` (fixnum, boxed Long or BigInt) lies in the 64-bit Long
 * range, storing its value in `*out`. Returns 0 for any other Value. Pure. */
static int int_as_int64(Value v, int64_t *out) {
    if (num_is_int64(v)) {
        *out = num_int64(v);
        return 1;
    }
    if (obj_type(v) != T_BIGINT || ((const BigInt *)v)->len > 2) {
        return 0;
    }
    const BigInt *b = (const BigInt *)v;
    uint64_t mag = 0;
    for (uint32_t i = 0; i < b->len; i++) {
        mag |= (uint64_t)b->limbs[i] << (32 * i);
    }
    uint64_t limit = b->sign < 0 ? (uint64_t)INT64_MAX + 1 : (uint64_t)INT64_MAX;
    if (mag > limit) {
        return 0;
    }
    *out = b->sign < 0 ? (int64_t)(0 - mag) : (int64_t)mag;
    return 1;
}
/* The hash of a BigInt outside the 64-bit range, mixing its sign and limbs.
 * cljn_hash hashes a BigInt inside that range as the Long of the same value,
 * so hashing stays consistent with `=`. Pure. */
static uint32_t big_hash_wide(const BigInt *b) {
    uint64_t h = (uint64_t)(b->sign < 0);
    for (uint32_t i = 0; i < b->len; i++) {
        h = (h ^ b->limbs[i]) * 0x9e3779b97f4a7c15ull;
        h ^= h >> 29;
    }
    return (uint32_t)(h ^ (h >> 32));
}

/* -- Text ------------------------------------------------------------------- */

/* The largest power of `radix` (2..36) that fits a limb, with its exponent,
 * the digits one chunk holds, in `*digits`. Pure. */
static uint32_t big_radix_chunk(unsigned radix, unsigned *digits) {
    uint64_t chunk = radix;
    unsigned k = 1;
    while (chunk * radix <= UINT32_MAX) {
        chunk *= radix;
        k++;
    }
    *digits = k;
    return (uint32_t)chunk;
}
/* Write the digits of `chunk` in `radix`, most significant first, padded with
 * zeros to `width` digits (at least one digit), to `out`; return the count.
 * Lowercase letters, as Java writes them. At most 32 digits. Pure. */
static size_t big_chunk_digits(char *out, uint32_t chunk, unsigned radix, unsigned width) {
    static const char alphabet[] = "0123456789abcdefghijklmnopqrstuvwxyz";
    char tmp[32];
    unsigned n = 0;
    do {
        tmp[n++] = alphabet[chunk % radix];
        chunk /= radix;
    } while (chunk);
    while (n < width) {
        tmp[n++] = '0';
    }
    for (unsigned i = 0; i < n; i++) {
        out[i] = tmp[n - 1 - i];
    }
    return n;
}
/* The text of `count` chunks of `digits` radix digits each, least significant
 * first: the top chunk unpadded, the others padded, "0" without chunks, after
 * a `-` when `negative`. Ownership: returns a malloc'd NUL-terminated string of
 * `*len` bytes that the caller frees. Fatal on OOM. */
static char *big_chunks_text(const uint32_t *chunks, size_t count, unsigned radix, int negative,
                             size_t *len) {
    unsigned digits;
    big_radix_chunk(radix, &digits);
    char *text = malloc(count * digits + 3);
    if (!text) {
        die("sem memória");
    }
    size_t at = negative ? 1 : 0;
    text[0] = '-';
    if (count == 0) {
        text[0] = '0';
        at = 1;
    }
    for (size_t i = count; i > 0; i--) {
        at += big_chunk_digits(text + at, chunks[i - 1], radix, i == count ? 0 : digits);
    }
    text[at] = '\0';
    *len = at;
    return text;
}
/* The text of integer view `w` in `radix` (2..36), with a leading `-` when
 * negative, by repeated division by the largest chunk power of the radix:
 * O(n²). Ownership: returns a malloc'd NUL-terminated string of `*len` bytes
 * that the caller frees. Fatal on OOM. */
static char *big_view_text(const BigView *w, unsigned radix, size_t *len) {
    size_t n = w->len;
    uint32_t *mag = big_scratch(n);
    memcpy(mag, w->limbs, n * sizeof *mag);
    unsigned digits;
    uint32_t chunk = big_radix_chunk(radix, &digits);
    /* Every chunk carries at least 27.5 bits (radix 24): under 1.25 per limb. */
    uint32_t *chunks = big_scratch(n + n / 4 + 1);
    size_t count = 0;
    while (n > 0) {
        chunks[count++] = big_div_small(mag, n, chunk);
        n = big_trim(mag, n);
    }
    char *text = big_chunks_text(chunks, count, radix, w->sign < 0, len);
    free(chunks);
    free(mag);
    return text;
}
/* INVARIANT: the text buffer of int_print_text, reused across calls and never
 * shrunk; NULL until the first BigInt is printed. The runtime is
 * single-threaded (ADR-0023). */
static char *int_text_buf = NULL;
static size_t int_text_cap = 0;
/* Make int_text_buf hold at least `n` bytes. Fatal on OOM. */
static void int_text_reserve(size_t n) {
    if (n <= int_text_cap) {
        return;
    }
    int_text_buf = xrealloc(int_text_buf, n);
    int_text_cap = n;
}
/*
 * The printed text of integer `v` (fixnum, boxed Long or BigInt): its signed
 * decimal value, with `N` appended for a clojure.lang.BigInt when `suffix` is
 * set, the `pr` form (ADR-0027 §5). Returns a NUL-terminated string owned by
 * this module and valid until the next call. Allocates no GC object. Fatal on
 * OOM.
 */
static const char *int_print_text(Value v, int suffix) {
    int_text_reserve(32);
    if (num_is_int64(v)) {
        snprintf(int_text_buf, int_text_cap, "%lld", (long long)num_int64(v));
        return int_text_buf;
    }
    BigView w;
    big_view(v, &w);
    size_t n;
    char *text = big_view_text(&w, 10, &n);
    int_text_reserve(n + 2);
    memcpy(int_text_buf, text, n);
    free(text);
    if (suffix && ((const BigInt *)v)->flavor == BIG_CLOJURE) {
        int_text_buf[n++] = 'N';
    }
    int_text_buf[n] = '\0';
    return int_text_buf;
}
/*
 * `(__cljn-integer-to-string n radix)`: the text of integer `n` (fixnum, boxed
 * Long or BigInt of either flavor) in `radix`, with lowercase digits and a
 * leading `-` when negative, never an `N` suffix: java.math.BigInteger's and
 * Long's `toString(radix)`. A radix outside 2..36 means 10, as on the JVM
 * (ADR-0027, #910). GC: allocates the result string once, after reading `n`.
 * Fatal "argumento não-numérico" when `n` is not an integer or `radix` not a
 * fixnum. O(n²) in limbs.
 * ABI: counterpart `integer_to_string` in clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_integer_to_string(Value n, Value radix) {
    n = num_unbyte(n);
    if (!num_is_integer(n) || !IS_FIX(radix)) {
        die("argumento não-numérico em integer-to-string");
    }
    unsigned base = FIX(radix) >= 2 && FIX(radix) <= 36 ? (unsigned)FIX(radix) : 10;
    BigView w;
    big_view(n, &w);
    size_t len;
    char *text = big_view_text(&w, base, &len);
    Value s = cljn_str_from(text, (long)len);
    free(text);
    return s;
}
/*
 * Parse `text[0..len)`: an optional `+` or `-`, then one or more ASCII digits
 * of `radix` (2..36), as java.math.BigInteger(String, int) accepts. Stores the
 * sign in `*sign` and the untrimmed limb count in `*mlen`, and returns the
 * magnitude, or NULL for malformed text. Ownership: the caller frees the
 * returned scratch buffer. O(len²). Fatal on OOM.
 */
static uint32_t *big_parse_mag(const char *text, size_t len, unsigned radix, int *sign, size_t *mlen) {
    size_t i = 0;
    *sign = 1;
    if (len > 0 && (text[0] == '-' || text[0] == '+')) {
        *sign = text[0] == '-' ? -1 : 1;
        i = 1;
    }
    if (i == len) {
        return NULL;
    }
    /* A digit of radix 36 carries under 5.2 bits: under one limb per 6 digits. */
    uint32_t *mag = big_scratch((len - i) / 6 + 2);
    size_t n = 0;
    for (; i < len; i++) {
        unsigned d = big_digit(text[i]);
        if (d >= radix) {
            free(mag);
            return NULL;
        }
        uint32_t carry = big_mul_add_small(mag, n, radix, d);
        if (carry) {
            mag[n++] = carry;
        }
    }
    *mlen = n;
    return mag;
}
/*
 * `(__cljn-bigint-parse text radix java?)`: the integer that string `text`
 * spells in `radix`, with an optional sign, as a clojure.lang.BigInt, or as a
 * java.math.BigInteger when `java?` is truthy; nil when `text` is malformed
 * (ADR-0027 §7, #909). Accepts ASCII digits only. The result keeps its class
 * even when its value fits a Long. GC: allocates once, after reading `text`.
 * Fatal "argumento não-string" when `text` is not a string and "base fora de
 * 2..36" when `radix` is not such a fixnum. O(len²).
 * ABI: counterpart `bigint_parse` in clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_bigint_parse(Value text, Value radix, Value java) {
    if (obj_type(text) != T_STR) {
        die("bigint-parse: argumento não-string");
    }
    if (!IS_FIX(radix) || FIX(radix) < 2 || FIX(radix) > 36) {
        die("bigint-parse: base fora de 2..36");
    }
    const Str *s = (const Str *)text;
    int sign;
    size_t len;
    uint32_t *mag = big_parse_mag(s->data, s->len, (unsigned)FIX(radix), &sign, &len);
    if (!mag) {
        return NIL;
    }
    int flavor = (java != NIL && java != FALSEV) ? BIG_JAVA : BIG_CLOJURE;
    return big_from_scratch(sign, mag, len, flavor);
}
