/*
 * String search, replacement, ASCII case mapping, trimming (issue #230),
 * substrings and capitalization (issue #229).
 *
 * These entries back the regex-free native `clojure.string` namespace. Strings
 * are UTF-8 byte arrays, so substring search compares bytes: UTF-8 is
 * self-synchronizing and a byte match is a code-point match. Indices are byte
 * offsets, which equal the JVM's UTF-16 indices for ASCII text (#216). Case
 * mapping changes ASCII letters only; trimming removes the ASCII characters that
 * Java's Character.isWhitespace accepts. Non-ASCII text is left unchanged.
 *
 * Ownership: results are fresh runtime strings; temporary buffers are freed
 * before returning. GC: every Value input must be rooted by the caller; a result
 * is allocated once, after its bytes are prepared in malloc'd memory.
 * ABI: counterparts in clojure-codegen/src/runtime_abi.rs (`str_*` fields).
 */

/* Copy `n` bytes; empty strings have NULL data, which memcpy may not receive. */
static char *str_copy(char *out, const char *src, size_t n) {
    if (n > 0) {
        memcpy(out, src, n);
    }
    return out + n;
}

/* Whether `n` bytes at `a` and `b` are equal; NULL is fine when `n` is 0. */
static int str_bytes_equal(const char *a, const char *b, size_t n) {
    return n == 0 || memcmp(a, b, n) == 0;
}

/* Abort with `message` unless `v` is a runtime string. */
static Str *str_require(Value v, const char *message) {
    if (obj_type(v) != T_STR) {
        die(message);
    }
    return (Str *)v;
}

/* Byte offset of `needle` in `hay` at or after `from`, or -1. Pure. O(n*m). */
static int64_t str_find(const Str *hay, const Str *needle, size_t from) {
    if (needle->len == 0) {
        return from <= hay->len ? (int64_t)from : -1;
    }
    if (needle->len > hay->len) {
        return -1;
    }
    for (size_t i = from; i + needle->len <= hay->len; i++) {
        if (str_bytes_equal(hay->data + i, needle->data, needle->len)) {
            return (int64_t)i;
        }
    }
    return -1;
}

/*
 * `(index-of s sub from)`: byte offset of `sub` in `s` at or after `from`, or nil.
 *
 * `from` is a fixnum clamped to [0, len]. Non-string inputs are fatal. Does not
 * allocate. ABI: counterpart `str_index_of`.
 */
Value cljn_str_index_of(Value s, Value sub, Value from) {
    Str *hay = str_require(s, "index-of: esperava string");
    Str *needle = str_require(sub, "index-of: esperava string ou char a buscar");
    int64_t start = IS_FIX(from) ? FIX(from) : 0;
    if (start < 0) {
        start = 0;
    }
    if ((size_t)start > hay->len) {
        return NIL;
    }
    int64_t at = str_find(hay, needle, (size_t)start);
    return at < 0 ? NIL : MK_FIX(at);
}

/* `(starts-with? s prefix)`: tagged boolean. Non-strings are fatal; no allocation. */
Value cljn_str_starts_with(Value s, Value prefix) {
    Str *text = str_require(s, "starts-with?: esperava string");
    Str *head = str_require(prefix, "starts-with?: esperava string");
    return b2v(head->len <= text->len && str_bytes_equal(text->data, head->data, head->len));
}

/* `(ends-with? s suffix)`: tagged boolean. Non-strings are fatal; no allocation. */
Value cljn_str_ends_with(Value s, Value suffix) {
    Str *text = str_require(s, "ends-with?: esperava string");
    Str *tail = str_require(suffix, "ends-with?: esperava string");
    if (tail->len == 0) {
        return TRUEV;
    }
    if (tail->len > text->len) {
        return FALSEV;
    }
    return b2v(str_bytes_equal(text->data + text->len - tail->len, tail->data, tail->len));
}

/* Count non-overlapping occurrences of non-empty `needle`, left to right. Pure. */
static size_t str_count_matches(const Str *hay, const Str *needle) {
    size_t count = 0;
    int64_t at = str_find(hay, needle, 0);
    while (at >= 0) {
        count++;
        at = str_find(hay, needle, (size_t)at + needle->len);
    }
    return count;
}

/* Copy `hay` into `out`, writing `repl` for each non-overlapping `needle`. Pure. */
static void str_fill_replaced(const Str *hay, const Str *needle, const Str *repl, char *out) {
    if (hay->len == 0) {
        return;
    }
    size_t read = 0;
    int64_t at = str_find(hay, needle, 0);
    while (at >= 0) {
        out = str_copy(out, hay->data + read, (size_t)at - read);
        out = str_copy(out, repl->data, repl->len);
        read = (size_t)at + needle->len;
        at = str_find(hay, needle, read);
    }
    str_copy(out, hay->data + read, hay->len - read);
}

/*
 * Insert `repl` before every byte of `hay` and at its end: replacement of an
 * empty match. Builds the bytes in malloc'd memory and allocates the result once,
 * so no intermediate Value needs rooting. O(n * repl).
 */
static Value str_interleave(const Str *hay, const Str *repl) {
    size_t len = hay->len + (hay->len + 1) * repl->len;
    char *buffer = xalloc(len > 0 ? len : 1);
    char *out = buffer;
    for (size_t i = 0; i <= hay->len; i++) {
        out = str_copy(out, repl->data, repl->len);
        if (i < hay->len) {
            *out++ = hay->data[i];
        }
    }
    Value result = cljn_str_from(buffer, (long)len);
    free(buffer);
    return result;
}

/*
 * `(replace s match replacement)` for string arguments: every non-overlapping
 * occurrence of `match`, left to right, becomes `replacement`.
 *
 * An empty `match` inserts `replacement` before every byte and at the end, as the
 * JVM does for ASCII text. Allocates the result; non-strings are fatal. O(n*m).
 * ABI: counterpart `str_replace`.
 */
Value cljn_str_replace(Value s, Value match, Value replacement) {
    Str *hay = str_require(s, "replace: esperava string");
    Str *needle = str_require(match, "replace: esperava string ou char a substituir");
    Str *repl = str_require(replacement, "replace: esperava string ou char de substituição");
    if (needle->len == 0) {
        return str_interleave(hay, repl);
    }
    size_t count = str_count_matches(hay, needle);
    size_t len = hay->len - count * needle->len + count * repl->len;
    char *buffer = xalloc(len > 0 ? len : 1);
    str_fill_replaced(hay, needle, repl, buffer);
    Value result = cljn_str_from(buffer, (long)len);
    free(buffer);
    return result;
}

/* Copy `s` with ASCII letters mapped to upper (`upper` != 0) or lower case. */
static Value str_ascii_case(Value s, int upper, const char *message) {
    Str *text = str_require(s, message);
    char *buffer = xalloc(text->len > 0 ? text->len : 1);
    for (size_t i = 0; i < text->len; i++) {
        unsigned char c = (unsigned char)text->data[i];
        if (upper && c >= 'a' && c <= 'z') {
            c = (unsigned char)(c - 'a' + 'A');
        } else if (!upper && c >= 'A' && c <= 'Z') {
            c = (unsigned char)(c - 'A' + 'a');
        }
        buffer[i] = (char)c;
    }
    Value result = cljn_str_from(buffer, (long)text->len);
    free(buffer);
    return result;
}

/* `(upper-case s)`: ASCII letters only. Allocates; non-strings are fatal. */
Value cljn_str_upper(Value s) { return str_ascii_case(s, 1, "upper-case: esperava string"); }

/* `(lower-case s)`: ASCII letters only. Allocates; non-strings are fatal. */
Value cljn_str_lower(Value s) { return str_ascii_case(s, 0, "lower-case: esperava string"); }

/* Whether byte `c` is ASCII whitespace for Java Character.isWhitespace. */
static int str_is_space(unsigned char c) {
    return c == ' ' || (c >= '\t' && c <= '\r') || (c >= 0x1c && c <= 0x1f);
}

/*
 * Trim ASCII whitespace from the left when `mode` has bit 1 and from the right
 * when it has bit 2: `(trim s)` is 3, `triml` 1, `trimr` 2 (raw C ints).
 *
 * Returns `s` itself when nothing is removed; otherwise allocates. Non-strings
 * are fatal. ABI: counterpart `str_trim`; `mode` is a tagged fixnum.
 */
Value cljn_str_trim(Value s, Value mode) {
    Str *text = str_require(s, "trim: esperava string");
    int64_t bits = IS_FIX(mode) ? FIX(mode) : 3;
    size_t start = 0;
    size_t end = text->len;
    while ((bits & 1) && start < end && str_is_space((unsigned char)text->data[start])) {
        start++;
    }
    while ((bits & 2) && end > start && str_is_space((unsigned char)text->data[end - 1])) {
        end--;
    }
    if (start == 0 && end == text->len) {
        return s;
    }
    return cljn_str_from(text->data + start, (long)(end - start));
}

/* Whether byte offset `at` of `s` is 0, its end, or the start of a UTF-8 character. */
static int str_is_boundary(const Str *s, size_t at) {
    return at == 0 || at == s->len || ((unsigned char)s->data[at] & 0xC0) != 0x80;
}

/*
 * `(subs s start end)`: the bytes of `s` from `start` (inclusive) to `end`
 * (exclusive), both tagged fixnums.
 *
 * Offsets are UTF-8 byte offsets, equal to the JVM's UTF-16 indices for ASCII
 * text (#216). They must satisfy 0 <= start <= end <= length and fall on
 * character boundaries; otherwise the call is fatal, where the JVM throws
 * StringIndexOutOfBoundsException. Allocates the result; `s` must be rooted by
 * the caller. O(end - start). ABI: counterpart `str_sub`.
 */
Value cljn_str_sub(Value s, Value start, Value end) {
    Str *text = str_require(s, "subs: esperava string");
    if (!IS_FIX(start) || !IS_FIX(end)) {
        die("subs: índices devem ser inteiros");
    }
    int64_t from = FIX(start);
    int64_t to = FIX(end);
    if (from < 0 || to < from || (uint64_t)to > text->len) {
        die("subs: índices fora dos limites");
    }
    if (!str_is_boundary(text, (size_t)from) || !str_is_boundary(text, (size_t)to)) {
        die("subs: índice no meio de um caractere UTF-8");
    }
    if (from == to) {
        return cljn_str_from("", 0);
    }
    return cljn_str_from(text->data + from, (long)(to - from));
}

/*
 * `(capitalize s)`: `s` with its first character in upper case and the rest in
 * lower case. Only ASCII letters change. Allocates; non-strings are fatal.
 * ABI: counterpart `str_capitalize`. O(n).
 */
Value cljn_str_capitalize(Value s) {
    Str *text = str_require(s, "capitalize: esperava string");
    char *buffer = xalloc(text->len > 0 ? text->len : 1);
    for (size_t i = 0; i < text->len; i++) {
        unsigned char c = (unsigned char)text->data[i];
        if (i == 0 && c >= 'a' && c <= 'z') {
            c = (unsigned char)(c - 'a' + 'A');
        } else if (i > 0 && c >= 'A' && c <= 'Z') {
            c = (unsigned char)(c - 'A' + 'a');
        }
        buffer[i] = (char)c;
    }
    Value result = cljn_str_from(buffer, (long)text->len);
    free(buffer);
    return result;
}
