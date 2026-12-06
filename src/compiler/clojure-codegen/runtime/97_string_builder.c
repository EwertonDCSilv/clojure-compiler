/*
 * Mutable string builders backing `java.lang.StringBuilder` (ADR-0021, #324).
 *
 * A T_SBUILDER object owns a malloc'd WTF-8 buffer that grows geometrically, so
 * `append` is amortized O(appended bytes). Lengths visible to Clojure count UTF-16
 * units, as for strings. The logical capacity follows the JVM rule (initial 16, n
 * or 16 + length; on overflow max(needed, 2 * old + 2)) and is reported by
 * `.capacity`; it is bookkeeping only and never sizes the byte buffer, so a large
 * requested capacity does not allocate.
 *
 * INVARIANT: the buffer holds no adjacent high/low surrogate pair; a high half
 * ending the content joins a low half starting the appended text, as in
 * cljn_str_concat (#322).
 *
 * Ownership: the builder owns `buf`; gc_sweep frees it. The GC treats the builder
 * as a leaf: it references no Value. GC: only the constructor and toString
 * allocate GC objects; append reallocates malloc memory and is not a safepoint.
 * ABI: counterparts in clojure-codegen/src/runtime_abi.rs (`sb_*` fields).
 */

/* Initial capacity of `(StringBuilder.)` and the extra room of
 * `(StringBuilder. s)` on the JVM. */
enum { SBUILDER_DEFAULT_CAPACITY = 16 };

/* Abort unless `v` is a string builder; generated callers guarantee the type. */
static StrBuilder *sbuilder_require(Value v) {
    if (obj_type(v) != T_SBUILDER) {
        die("StringBuilder: receptor inválido");
    }
    /* SAFETY: the type tag was checked above. */
    return (StrBuilder *)v;
}

/* Number of UTF-16 units of WTF-8 bytes `data[0..len)`. Pure. O(len). */
static int64_t sbuilder_units(const char *data, size_t len) {
    int64_t units = 0;
    for (size_t i = 0; i < len; i++) {
        units += str_lead_units((unsigned char)data[i]);
    }
    return units;
}

/* JVM logical capacity after content grows to `units` from capacity `old`:
 * unchanged when it fits, else max(units, 2 * old + 2). Pure. */
static int64_t sbuilder_next_capacity(int64_t old, int64_t units) {
    if (units <= old) {
        return old;
    }
    int64_t doubled = old > (INT64_MAX - 2) / 2 ? INT64_MAX : 2 * old + 2;
    return units > doubled ? units : doubled;
}

/* Ensure `b->buf` has room for `extra` more bytes, doubling its byte size.
 * Ownership: `b` keeps the (re)allocated buffer. Fatal on overflow or OOM. */
static void sbuilder_reserve(StrBuilder *b, size_t extra) {
    if (extra > SIZE_MAX - b->len) {
        die("StringBuilder: tamanho excessivo");
    }
    size_t needed = b->len + extra;
    if (needed <= b->cap) {
        return;
    }
    size_t cap = b->cap ? b->cap : SBUILDER_DEFAULT_CAPACITY;
    while (cap < needed) {
        cap = cap > SIZE_MAX / 2 ? needed : 2 * cap;
    }
    char *grown = realloc(b->buf, cap);
    if (!grown) {
        die("sem memória");
    }
    b->buf = grown;
    b->cap = cap;
}

/* Append `n` WTF-8 bytes to `b`, joining a surrogate pair across the boundary.
 * Does not allocate GC objects. O(n) amortized. */
static void sbuilder_append_bytes(StrBuilder *b, const char *data, size_t n) {
    if (n == 0) {
        return;
    }
    sbuilder_reserve(b, n);
    memcpy(b->buf + b->len, data, n);
    b->units += sbuilder_units(data, n);
    /* A pair can only form across the boundary: rescan from the last 3 bytes. */
    size_t start = b->len >= 3 ? b->len - 3 : 0;
    b->len = start + str_join_surrogates(b->buf + start, b->len + n - start);
    b->capacity = sbuilder_next_capacity(b->capacity, b->units);
}

/*
 * `(StringBuilder. n)`: allocate an empty builder with logical capacity `capacity`
 * (a fixnum >= 0, checked by the compiled core). Allocates one GC object and no
 * byte buffer. Fatal on a non-fixnum or negative argument. O(1).
 */
Value cljn_sb_new(Value capacity) {
    if (!IS_FIX(capacity) || FIX(capacity) < 0) {
        die("StringBuilder: capacidade inválida");
    }
    StrBuilder *b = (StrBuilder *)obj_alloc(sizeof(StrBuilder), T_SBUILDER);
    b->buf = NULL;
    b->len = 0;
    b->cap = 0;
    b->units = 0;
    b->capacity = FIX(capacity);
    return (Value)b;
}

/*
 * `(.append sb s)` for string `s`: append its text to builder `sb` and return
 * `sb`. Converting other values with `str` is the compiled core's job. Does not
 * allocate GC objects, so neither argument needs rooting for this call. Fatal on
 * wrong types or OOM. O(len(s)) amortized.
 */
Value cljn_sb_append(Value sb, Value s) {
    StrBuilder *b = sbuilder_require(sb);
    Str *text = str_require(s, "StringBuilder.append: esperava string");
    sbuilder_append_bytes(b, text->data, text->len);
    return sb;
}

/*
 * `(.toString sb)`: a fresh runtime string with the current content of builder
 * `sb`. GC: `sb` must be rooted by the caller across the allocation. Fatal on a
 * non-builder. O(length).
 */
Value cljn_sb_to_string(Value sb) {
    StrBuilder *b = sbuilder_require(sb);
    return cljn_str_from(b->buf, (long)b->len);
}

/* `(.length sb)`: the content length of builder `sb` in UTF-16 units, as a
 * fixnum. Does not allocate; fatal on a non-builder. O(1). */
Value cljn_sb_length(Value sb) {
    return MK_FIX(sbuilder_require(sb)->units);
}

/* `(.capacity sb)`: the JVM logical capacity of builder `sb`, as a fixnum. Does
 * not allocate; fatal on a non-builder. O(1). */
Value cljn_sb_capacity(Value sb) {
    return MK_FIX(sbuilder_require(sb)->capacity);
}

/* Whether `x` is a string builder, as a boolean Value. Does not allocate. O(1). */
Value cljn_sbp(Value x) {
    return b2v(obj_type(x) == T_SBUILDER);
}
