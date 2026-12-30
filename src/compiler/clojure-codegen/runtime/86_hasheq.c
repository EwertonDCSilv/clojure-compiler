/*
 * JVM-compatible `hash` (Clojure's hasheq) and System/identityHashCode
 * (#1074, #1078).
 *
 * This fragment computes clojure.lang.Util/hasheq for scalars with
 * clojure.lang.Murmur3 (Murmur3_x86_32, seed 0), and provides the integer
 * steps from which the compiled core hashes collections (hash-ordered-coll,
 * hash-unordered-coll, mix-collection-hash). Every operation is pure and
 * allocation-free: it returns a fixnum. `cljn_hash` in 40_hash_collections.c
 * navigates the native HAMTs with the same scalar values (#1112), so hash
 * sets and maps iterate in the JVM's order; a keyword's value is computed
 * once, at interning, by `keyword_text_hasheq`.
 *
 * Values without a JVM formula here (BigDecimal, UUID, instants, host
 * objects, collections) fall back to `cljn_hash`, which keeps `=` values
 * hashing equal.
 * Functions and other identity objects hash by address, as the JVM's
 * Object.hashCode does; the GC never moves an object.
 */

/* Operation codes of `__cljn-hasheq`, the same numbers as in core_compiled.clj. */
enum {
    HASHEQ_SCALAR = 0,         /* (hasheq x) of a value that is not a collection */
    HASHEQ_ORDERED_STEP = 1,   /* 31 * x + y, as 32-bit ints */
    HASHEQ_UNORDERED_STEP = 2, /* x + y, as 32-bit ints */
    HASHEQ_MIX = 3,            /* Murmur3.mixCollHash(x, y) */
    HASHEQ_IDENTITY = 4        /* System/identityHashCode of x */
};

/* Murmur3 block mixing of one 32-bit word `k1`. */
static uint32_t murmur_mix_k1(uint32_t k1) {
    k1 *= 0xcc9e2d51u;
    k1 = (k1 << 15) | (k1 >> 17);
    return k1 * 0x1b873593u;
}

/* Murmur3 accumulation of mixed word `k1` into `h1`. */
static uint32_t murmur_mix_h1(uint32_t h1, uint32_t k1) {
    h1 ^= k1;
    h1 = (h1 << 13) | (h1 >> 19);
    return h1 * 5u + 0xe6546b64u;
}

/* Murmur3 finalization of `h1` over `length` bytes. */
static uint32_t murmur_fmix(uint32_t h1, uint32_t length) {
    h1 ^= length;
    h1 ^= h1 >> 16;
    h1 *= 0x85ebca6bu;
    h1 ^= h1 >> 13;
    h1 *= 0xc2b2ae35u;
    return h1 ^ (h1 >> 16);
}

/* Murmur3.hashInt. */
static uint32_t murmur_hash_int(uint32_t input) {
    if (input == 0) return 0;
    return murmur_fmix(murmur_mix_h1(0, murmur_mix_k1(input)), 4);
}

/* Murmur3.hashLong: the low word, then the high word. */
static uint32_t murmur_hash_long(int64_t input) {
    if (input == 0) return 0;
    uint64_t bits = (uint64_t)input;
    uint32_t h1 = murmur_mix_h1(0, murmur_mix_k1((uint32_t)bits));
    h1 = murmur_mix_h1(h1, murmur_mix_k1((uint32_t)(bits >> 32)));
    return murmur_fmix(h1, 8);
}

/* Murmur3.mixCollHash of the accumulated `hash` of `count` items. */
static uint32_t murmur_mix_coll(uint32_t hash, uint32_t count) {
    return murmur_fmix(murmur_mix_h1(0, murmur_mix_k1(hash)), count);
}

/* The UTF-16 code units of UTF-8 text `p` of `n` bytes, one at a time:
 * `*pending` holds a low surrogate still to return. Returns -1 at the end. */
static int32_t utf16_next(const char *p, size_t n, size_t *at, int32_t *pending) {
    if (*pending >= 0) {
        int32_t unit = *pending;
        *pending = -1;
        return unit;
    }
    if (*at >= n) {
        return -1;
    }
    int len = 1;
    uint32_t cp = utf8_decode(p + *at, (int64_t)(n - *at), &len);
    *at += (size_t)len;
    if (cp < 0x10000u) return (int32_t)cp;
    cp -= 0x10000u;
    *pending = (int32_t)(0xdc00u + (cp & 0x3ffu));
    return (int32_t)(0xd800u + (cp >> 10));
}

/* java.lang.String.hashCode of UTF-8 text `p` of `n` bytes, decoding every
 * character to UTF-16 units. */
static uint32_t utf16_string_hash(const char *p, size_t n) {
    uint32_t h = 0;
    size_t at = 0;
    int32_t pending = -1;
    for (int32_t unit = utf16_next(p, n, &at, &pending); unit >= 0;
         unit = utf16_next(p, n, &at, &pending)) {
        h = 31u * h + (uint32_t)unit;
    }
    return h;
}

/* java.lang.String.hashCode of UTF-8 text `p` of `n` bytes. ASCII text, whose
 * bytes are its UTF-16 units, needs no decoding. Pure. O(n). */
static uint32_t java_string_hash(const char *p, size_t n) {
    uint32_t h = 0;
    for (size_t i = 0; i < n; i++) {
        unsigned char c = (unsigned char)p[i];
        if (c >= 0x80) {
            return utf16_string_hash(p, n);
        }
        h = 31u * h + c;
    }
    return h;
}

/* Whether the `n` bytes at `p` are ASCII, so each byte is one UTF-16 unit.
 * Pure. O(n). */
static int ascii_text(const char *p, size_t n) {
    for (size_t i = 0; i < n; i++) {
        if ((unsigned char)p[i] >= 0x80) {
            return 0;
        }
    }
    return 1;
}

/* Murmur3.hashUnencodedChars of ASCII text `p` of `n` bytes, its bytes taken
 * in pairs as UTF-16 units without decoding. Pure. O(n). */
static uint32_t murmur_hash_ascii(const unsigned char *p, size_t n) {
    uint32_t h1 = 0;
    size_t i = 0;
    for (; i + 1 < n; i += 2) {
        h1 = murmur_mix_h1(h1, murmur_mix_k1((uint32_t)p[i] | ((uint32_t)p[i + 1] << 16)));
    }
    if (i < n) {
        h1 ^= murmur_mix_k1(p[i]);
    }
    return murmur_fmix(h1, (uint32_t)(2 * n));
}

/* Murmur3.hashUnencodedChars: UTF-16 units taken in pairs, low unit first.
 * ASCII text, the usual keyword and symbol name, takes murmur_hash_ascii. */
static uint32_t murmur_hash_chars(const char *p, size_t n) {
    if (ascii_text(p, n)) {
        return murmur_hash_ascii((const unsigned char *)p, n);
    }
    uint32_t h1 = 0, units = 0;
    size_t at = 0;
    int32_t pending = -1;
    for (;;) {
        int32_t first = utf16_next(p, n, &at, &pending);
        if (first < 0) break;
        int32_t second = utf16_next(p, n, &at, &pending);
        units += second < 0 ? 1 : 2;
        if (second < 0) {
            h1 ^= murmur_mix_k1((uint32_t)first);
            break;
        }
        h1 = murmur_mix_h1(h1, murmur_mix_k1((uint32_t)first | ((uint32_t)second << 16)));
    }
    return murmur_fmix(h1, 2u * units);
}

/* Symbol.hasheq of the `ns/name` text `p` of `n` bytes: Util.hashCombine of
 * the name's Murmur3 hash and the namespace's String.hashCode (0 without
 * one). The namespace ends at the first `/` before the last byte, as
 * named_slash finds it. Pure. O(n). */
static uint32_t named_text_hasheq(const char *p, size_t n) {
    const char *at = n > 1 ? memchr(p, '/', n - 1) : NULL;
    size_t slash = at ? (size_t)(at - p) : n;
    size_t start = slash < n ? slash + 1 : 0;
    uint32_t seed = murmur_hash_chars(p + start, n - start);
    uint32_t ns = slash < n ? java_string_hash(p, slash) : 0;
    /* Java's `seed >> 2` on an int shifts the sign bit in. */
    uint32_t shifted = (seed >> 2) | ((seed & 0x80000000u) ? 0xc0000000u : 0u);
    return seed ^ (ns + 0x9e3779b9u + (seed << 6) + shifted);
}

/* Keyword.hasheq of the keyword whose text is `p` of `n` bytes: its symbol's
 * hash plus 0x9e3779b9. cljn_kw caches it in the keyword's `h.hash`, which
 * also probes the intern table. Pure. O(n). */
static uint32_t keyword_text_hasheq(const char *p, size_t n) {
    return named_text_hasheq(p, n) + 0x9e3779b9u;
}

/* java.math.BigInteger.hashCode of `b`: its 32-bit magnitude words from the
 * most significant, times the sign. */
static uint32_t biginteger_hash(const BigInt *b) {
    uint32_t h = 0;
    for (uint32_t i = b->len; i-- > 0;) {
        h = 31u * h + b->limbs[i];
    }
    return b->sign < 0 ? 0u - h : h;
}

/* BigInteger.hashCode of the long `n`. */
static uint32_t long_biginteger_hash(int64_t n) {
    uint64_t mag = n < 0 ? 0u - (uint64_t)n : (uint64_t)n;
    uint32_t high = (uint32_t)(mag >> 32);
    uint32_t h = high ? 31u * high + (uint32_t)mag : (uint32_t)mag;
    return n < 0 ? 0u - h : h;
}

/* BigInteger.hashCode of integer `v`, a long or a BigInt. */
static uint32_t integer_hash_code(Value v) {
    int64_t n;
    if (int_as_int64(v, &n)) return long_biginteger_hash(n);
    return biginteger_hash((const BigInt *)v);
}

/* Double.hashCode of `d`, with -0.0 as 0 and NaN's canonical bits. */
static uint32_t double_hasheq(double d) {
    if (d == 0.0) return 0;
    uint64_t bits;
    if (d != d) {
        bits = 0x7ff8000000000000ull;
    } else {
        memcpy(&bits, &d, sizeof bits);
    }
    return (uint32_t)(bits ^ (bits >> 32));
}

/* Symbol.hasheq of symbol `s`, cached in `h.hash` of a plain symbol (#1477).
 * INVARIANT: `h.hash` of a symbol is 0 (plain, not yet hashed),
 * SYM_META_FLAG (a MetaSym, never cached) or the cached hash of a plain
 * symbol, which is always above SYM_META_FLAG: a hash of 0 or 1 is
 * recomputed on each call. The text never changes, so the cache never goes
 * stale. O(len) on the first call, O(1) afterwards; allocates nothing. */
static uint32_t symbol_hasheq(Str *s) {
    uint32_t cached = s->h.hash;
    if (cached > SYM_META_FLAG) return cached;
    uint32_t h = named_text_hasheq(s->data, s->len);
    if (cached == 0 && h > SYM_META_FLAG) s->h.hash = h;
    return h;
}

/* The JVM's hasheq of heap scalar `v` in `*out`, returning 1, or 0 when this
 * fragment has no formula for its type. Pure. */
static int heap_scalar_hasheq(Value v, uint32_t *out) {
    switch (obj_type(v)) {
        case T_FLOAT: *out = double_hasheq(((Float *)v)->d); return 1;
        case T_BIGINT: *out = biginteger_hash((const BigInt *)v); return 1;
        case T_RATIO: {
            const Ratio *r = (const Ratio *)v;
            *out = integer_hash_code(r->num) ^ integer_hash_code(r->den);
            return 1;
        }
        case T_STR: {
            const Str *s = (const Str *)v;
            *out = murmur_hash_int(java_string_hash(s->data, s->len));
            return 1;
        }
        case T_SYM: *out = symbol_hasheq((Str *)v); return 1;
        case T_KW: *out = ((const Obj *)v)->hash; return 1; /* cached at interning */
        case T_FN: *out = (uint32_t)((uintptr_t)v >> 3); return 1;
        default: return 0;
    }
}

/* The JVM's hasheq of `v` in `*out`, returning 1, or 0 when `v` has no scalar
 * formula here: a collection, a BigDecimal, a host object or a reserved
 * immediate. Pure. O(1), or O(len) for text. */
static int jvm_scalar_hash(Value v, uint32_t *out) {
    v = num_unbyte(v); /* a Byte hashes as the equal Long (#461) */
    int64_t n;
    if (int_as_int64(v, &n)) {
        *out = murmur_hash_long(n);
        return 1;
    }
    if (IS_CHAR(v)) {
        *out = CHAR_CP(v);
        return 1;
    }
    if (v == NIL || v == TRUEV || v == FALSEV) {
        *out = v == NIL ? 0 : (v == TRUEV ? 1231 : 1237);
        return 1;
    }
    return IS_PTR(v) && v != 0 && heap_scalar_hasheq(v, out);
}

/* The JVM's hasheq of `v`, a value that is not a collection; values without
 * a formula here take `cljn_hash`. Pure. */
static uint32_t scalar_hasheq(Value v) {
    uint32_t h;
    return jvm_scalar_hash(v, &h) ? h : cljn_hash(v);
}

/* System/identityHashCode: 0 for nil, the value's own bits for an immediate,
 * else its address, stable because the GC does not move objects. Pure. */
static uint32_t identity_hash(Value v) {
    if (v == NIL) return 0;
    uint64_t bits = (uint64_t)v >> 3;
    return (uint32_t)(bits ^ (bits >> 32)) & 0x7fffffffu;
}

/* The fixnum of the 32-bit int `h`, sign-extended as the JVM's int. */
static Value int_fix(uint32_t h) {
    return MK_FIX((int32_t)h);
}

/* The 32-bit int of integer operand `v` of `__cljn-hasheq`; the low 32 bits
 * of a long. Fatal for another value; the compiled core passes integers. */
static uint32_t hash_operand(Value v) {
    int64_t n;
    if (!int_as_int64(v, &n)) die("hasheq: operando não inteiro");
    return (uint32_t)n;
}

/*
 * `(__cljn-hasheq op x y)`: hash operation `op` (HASHEQ_*) of `x` and `y`; the
 * one-operand operations ignore `y`. Returns a fixnum in the int range. Does
 * not allocate. O(1), or O(len) for text.
 * ABI: counterpart `hasheq` in clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_hasheq(Value op, Value x, Value y) {
    if (!IS_FIX(op)) die("hasheq: código de operação não-inteiro");
    switch (FIX(op)) {
        case HASHEQ_SCALAR: return int_fix(scalar_hasheq(x));
        case HASHEQ_ORDERED_STEP: return int_fix(31u * hash_operand(x) + hash_operand(y));
        case HASHEQ_UNORDERED_STEP: return int_fix(hash_operand(x) + hash_operand(y));
        case HASHEQ_MIX: return int_fix(murmur_mix_coll(hash_operand(x), hash_operand(y)));
        case HASHEQ_IDENTITY: return int_fix(identity_hash(x));
        default: die("hasheq: código de operação desconhecido");
    }
    return NIL;
}
