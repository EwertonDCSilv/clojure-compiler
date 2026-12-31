/*
 * String search, replacement, ASCII case mapping, trimming (issue #230),
 * substrings and capitalization (issue #229), and the `%f`/`%e` text of a
 * double for `format` (issue #649).
 *
 * These entries back the regex-free native `clojure.string` namespace and the
 * view of strings as sequences of UTF-16 units (issues #216, #322). Strings are
 * generalized UTF-8 (WTF-8) byte arrays: valid UTF-8 plus the 3-byte encoding of
 * an unpaired surrogate. Substring search compares bytes: the encoding is
 * self-synchronizing and a byte match is a code-point match.
 *
 * INVARIANT: every index visible to Clojure code (`count`, `nth`, `get`, `subs`,
 * `index-of`, seq positions) counts UTF-16 code units, as on the JVM (ADR-0021).
 * A character outside the BMP is one 4-byte sequence and two units; reading
 * either unit yields its surrogate half. INVARIANT: strings built by
 * cljn_str_from and cljn_str_concat hold no adjacent high/low surrogate pair; it
 * is joined into its 4-byte character, so equal texts have equal bytes. Unit
 * indices are converted to byte offsets by scanning, so they cost O(n), except
 * in ASCII text, where unit i is byte i: the first query records the unit count
 * and an ASCII flag in the string's `h.hash` (#1099). Case mapping changes
 * ASCII letters only; trimming removes the ASCII characters that Java's
 * Character.isWhitespace accepts. Non-ASCII text is left unchanged.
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

/* Whether byte `c` starts a UTF-8 character rather than continuing one. Pure. */
static int str_is_lead(unsigned char c) {
    return (c & 0xC0) != 0x80;
}

/* UTF-16 units of the character whose lead byte is `c`: 2 for a 4-byte sequence
 * (outside the BMP), 0 for a continuation byte, otherwise 1. Pure. */
static int str_lead_units(unsigned char c) {
    if (!str_is_lead(c)) {
        return 0;
    }
    return (c >= 0xF0 && c <= 0xF7) ? 2 : 1;
}

/* Unit cache word of a T_STR, kept in `h.hash` (#1099): STR_UNITS_KNOWN once
 * computed, STR_UNITS_ASCII when every byte is below 0x80, and the UTF-16 unit
 * count in STR_UNITS_MASK. INVARIANT: the allocator zeroes `h.hash` and string
 * text never changes after creation, so a set word stays exact. */
#define STR_UNITS_KNOWN 0x80000000u
#define STR_UNITS_ASCII 0x40000000u
#define STR_UNITS_MASK 0x3FFFFFFFu
/* ABI: generated code tests STR_UNITS_ASCII inline (constants.rs, #1386). */
_Static_assert(STR_UNITS_ASCII == 0x40000000u, "string ASCII unit flag");

/* Number of UTF-16 units of the characters that start in bytes [0, end) of
 * `data`, ORing every byte into `*bits`. Pure. O(end). */
static int64_t str_scan_units(const char *data, size_t end, unsigned *bits) {
    int64_t units = 0;
    unsigned seen = 0;
    for (size_t i = 0; i < end; i++) {
        unsigned char c = (unsigned char)data[i];
        seen |= c;
        units += str_lead_units(c);
    }
    *bits = seen;
    return units;
}

/*
 * The unit cache word of string `s`, computed and stored on the first call.
 * Returns 0 without caching for symbols and keywords, whose `h.hash` holds
 * other data, and for text of STR_UNITS_MASK units or more.
 * O(len) on the first call for a string, O(1) afterwards.
 */
static uint32_t str_unit_cache(const Str *s) {
    uint32_t word = s->h.hash;
    if (word != 0 || s->h.type != T_STR) {
        return s->h.type == T_STR ? word : 0;
    }
    unsigned bits;
    int64_t units = str_scan_units(s->data, s->len, &bits);
    if (units >= (int64_t)STR_UNITS_MASK) {
        return 0;
    }
    word = STR_UNITS_KNOWN | (bits < 0x80 ? STR_UNITS_ASCII : 0) | (uint32_t)units;
    /* SAFETY: every Str is a mutable heap object; `const` only promises that
     * the text is not changed, and the cache word does not change it. */
    ((Str *)s)->h.hash = word;
    return word;
}

/* Number of UTF-16 units of the characters that start in bytes [0, end) of `s`.
 * Pure apart from filling the unit cache. O(1) for ASCII text and for the whole
 * of a cached string, otherwise O(end). */
static int64_t str_units_before(const Str *s, size_t end) {
    uint32_t word = str_unit_cache(s);
    if (word & STR_UNITS_ASCII) {
        return (int64_t)end;
    }
    if (word != 0 && end == s->len) {
        return (int64_t)(word & STR_UNITS_MASK);
    }
    unsigned bits;
    return str_scan_units(s->data, end, &bits);
}

/* Byte width of the character starting at offset `at` of `s`, clamped to its end. */
static size_t str_width_at(const Str *s, size_t at) {
    size_t width = (size_t)utf8_len((unsigned char)s->data[at]);
    return at + width > s->len ? s->len - at : width;
}

/*
 * Byte offset of UTF-16 unit `index` (>= 0) in borrowed WTF-8 bytes. Sets
 * `*low` for the second unit of a four-byte character. Returns `len` one past
 * the final unit and `len + 1` beyond it. Pure, O(len).
 */
static size_t str_bytes_unit_offset(const char *data, size_t len,
                                    int64_t index, int *low) {
    size_t at = 0;
    int64_t unit = 0;
    *low = 0;
    while (unit < index) {
        if (at >= len) {
            return len + 1;
        }
        unsigned char lead = (unsigned char)data[at];
        int units = str_lead_units(lead);
        if (unit + units > index) {
            *low = 1;
            return at;
        }
        unit += units;
        size_t width = (size_t)utf8_len(lead);
        at += width < len - at ? width : len - at;
    }
    return at;
}

/* Byte offset of a UTF-16 unit (>= 0) in a runtime string, with the result
 * convention of str_bytes_unit_offset. O(1) for ASCII text, otherwise O(len). */
static size_t str_unit_offset(const Str *s, int64_t index, int *low) {
    if (str_unit_cache(s) & STR_UNITS_ASCII) {
        *low = 0;
        return (uint64_t)index <= s->len ? (size_t)index : s->len + 1;
    }
    return str_bytes_unit_offset(s->data, s->len, index, low);
}

/* Code point of the character at byte offset `at` (< len) of `s`. Pure. */
static uint32_t str_code_at(const Str *s, size_t at) {
    int width;
    return utf8_decode(s->data + at, (int64_t)(s->len - at), &width);
}

/* The high (`low` == 0) or low surrogate half of astral code point `code`. Pure. */
static uint32_t str_surrogate(uint32_t code, int low) {
    uint32_t offset = code - 0x10000;
    return low ? 0xDC00 + (offset & 0x3FF) : 0xD800 + (offset >> 10);
}

/* UTF-16 unit `index` of `s` as an immediate Char (a surrogate half for a
 * character outside the BMP), or MNOTFOUND out of range. Pure. O(len). */
static Value str_unit_at(const Str *s, int64_t index) {
    if (index < 0) {
        return MNOTFOUND;
    }
    int low;
    size_t at = str_unit_offset(s, index, &low);
    if (at >= s->len) {
        return MNOTFOUND;
    }
    uint32_t code = str_code_at(s, at);
    return MK_CHAR(code >= 0x10000 ? str_surrogate(code, low) : code);
}

/* Prepends Char `code` to the rooted list at gc_sp - 1. Allocates one cell. */
static void str_cons_char(uint32_t code) {
    gc_stack[gc_sp - 1] = cljn_cons(MK_CHAR(code), gc_stack[gc_sp - 1]);
}

/*
 * The UTF-16 units of string `s` from unit `skip` on, as a fresh list of immediate
 * Chars (both surrogate halves for a character outside the BMP), or EMPTY. Built
 * from the end, so no reversal is needed.
 * GC: `s` must be rooted by the caller; the partial list is rooted while cells
 * are allocated. Allocates one cell per unit. O(len).
 */
static Value str_unit_seq(Value s, int64_t skip) {
    const Str *text = (const Str *)s;
    int low;
    size_t from = str_unit_offset(text, skip, &low);
    cljn_gc_push(EMPTY);
    size_t end = text->len;
    while (from < end) {
        size_t start = end - 1;
        while (start > from && !str_is_lead((unsigned char)text->data[start])) {
            start--;
        }
        uint32_t code = str_code_at(text, start);
        if (code < 0x10000) {
            str_cons_char(code);
        } else {
            str_cons_char(str_surrogate(code, 1));
            if (start > from || !low) {
                str_cons_char(str_surrogate(code, 0));
            }
        }
        end = start;
    }
    Value seq = gc_stack[gc_sp - 1];
    cljn_gc_popn(1);
    return seq;
}

/* Whether the 3 bytes at `p` encode a surrogate in WTF-8: low (`low` != 0, DC00..
 * DFFF) or high (D800..DBFF). Pure. */
static int str_is_surrogate3(const char *p, int low) {
    unsigned char second = (unsigned char)p[1];
    return (unsigned char)p[0] == 0xED && (low ? second >= 0xB0 : (second >= 0xA0 && second <= 0xAF));
}

/*
 * Joins each 3-byte high surrogate immediately followed by a 3-byte low surrogate
 * in `data[0..len)` into the 4-byte sequence of their code point, in place (the
 * WTF-8 concatenation rule), and returns the new length. Text without surrogates
 * is unchanged. Pure. O(len).
 */
static size_t str_join_surrogates(char *data, size_t len) {
    if (len < 6 || memchr(data, 0xED, len) == NULL) {
        return len;
    }
    size_t read = 0, write = 0;
    while (read < len) {
        if (read + 6 <= len && str_is_surrogate3(data + read, 0) && str_is_surrogate3(data + read + 3, 1)) {
            int width;
            uint32_t high = utf8_decode(data + read, 3, &width);
            uint32_t low = utf8_decode(data + read + 3, 3, &width);
            write += (size_t)utf8_encode(0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00), data + write);
            read += 6;
        } else {
            data[write++] = data[read++];
        }
    }
    return write;
}

/*
 * Joins a high surrogate ending `data[0..seam)` with a low surrogate starting
 * `data[seam..len)` into the 4-byte sequence of their code point, in place, and
 * returns the new length (#653). Both sides must already hold no adjacent pair,
 * as every runtime string does, so the seam is the only place a pair can form.
 * A 0xED byte is never a continuation byte, so it starts the 3-byte sequence
 * ending at the seam. Pure. O(1) without a join, O(len - seam) with one.
 */
static size_t str_join_seam(char *data, size_t seam, size_t len) {
    if (seam < 3 || len - seam < 3) {
        return len;
    }
    if (!str_is_surrogate3(data + seam - 3, 0) || !str_is_surrogate3(data + seam, 1)) {
        return len;
    }
    int width;
    uint32_t high = utf8_decode(data + seam - 3, 3, &width);
    uint32_t low = utf8_decode(data + seam, 3, &width);
    size_t joined = seam - 3;
    joined += (size_t)utf8_encode(0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00), data + joined);
    size_t rest = len - seam - 3;
    memmove(data + joined, data + seam + 3, rest);
    return joined + rest;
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
 * `(index-of s sub from)`: UTF-16 index of `sub` in `s` at or after unit `from`,
 * or nil.
 *
 * `from` is a fixnum; negative values count as 0 and values past the end count
 * as the end, as Java's String.indexOf does (so an empty `sub` is found there).
 * A `from` on the low half of a character outside the BMP starts after that
 * character. Non-string inputs are fatal. Does not allocate. O(n*m).
 * ABI: counterpart `str_index_of`.
 */
Value cljn_str_index_of(Value s, Value sub, Value from) {
    Str *hay = str_require(s, "index-of: esperava string");
    Str *needle = str_require(sub, "index-of: esperava string ou char a buscar");
    int64_t start = IS_FIX(from) ? FIX(from) : 0;
    int low;
    size_t offset = str_unit_offset(hay, start < 0 ? 0 : start, &low);
    if (offset > hay->len) {
        offset = hay->len;
    }
    if (low) {
        offset += str_width_at(hay, offset);
    }
    int64_t at = str_find(hay, needle, offset);
    return at < 0 ? NIL : MK_FIX(str_units_before(hay, (size_t)at));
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

/* The trim primitive's side flags and the String.trim whitespace rule. */
enum { STR_TRIM_LEFT = 1, STR_TRIM_RIGHT = 2, STR_TRIM_JAVA = 4 };

/* Whether byte c is removable under the mode's whitespace rule. A byte at
 * most U+0020 is always a whole WTF-8 code unit, never a continuation. Pure. */
static int str_is_trim_space(unsigned char c, int64_t mode) {
    if (mode & STR_TRIM_JAVA) {
        return c <= ' ';
    }
    return c == ' ' || (c >= '\t' && c <= '\r') || (c >= 0x1c && c <= 0x1f);
}

/*
 * Trim ASCII whitespace from the left (flag 1) or right (flag 2) of string s.
 * Flag 4 selects code units through U+0020, as in String.trim (#844).
 * Returns s if unchanged. Otherwise allocates a string, so the caller must
 * root s across the call. Non-strings are fatal. O(length).
 * ABI: counterpart str_trim, mode is a tagged fixnum.
 */
Value cljn_str_trim(Value s, Value mode) {
    Str *text = str_require(s, "trim: esperava string");
    int64_t bits = IS_FIX(mode) ? FIX(mode) : STR_TRIM_LEFT | STR_TRIM_RIGHT;
    size_t start = 0;
    size_t end = text->len;
    while ((bits & STR_TRIM_LEFT) && start < end
           && str_is_trim_space((unsigned char)text->data[start], bits)) {
        start++;
    }
    while ((bits & STR_TRIM_RIGHT) && end > start
           && str_is_trim_space((unsigned char)text->data[end - 1], bits)) {
        end--;
    }
    if (start == 0 && end == text->len) {
        return s;
    }
    return cljn_str_from(text->data + start, (long)(end - start));
}

/* Appends the WTF-8 encoding of the `low` or high half of the character at byte
 * offset `at` of `s` to `out`; returns the end. Pure. */
static char *str_put_half(char *out, const Str *s, size_t at, int low) {
    return out + utf8_encode(str_surrogate(str_code_at(s, at), low), out);
}

/* A `subs` bound as an integer: a fixnum as is, a double truncated if it fits
 * an int. A nil bound throws the JVM's NullPointerException and another
 * non-number its ClassCastException through the cast hook (#1063); without the
 * hook, or for a number of another kind, the call is fatal. */
static int64_t subs_bound(Value v) {
    if (IS_FIX(v)) return FIX(v);
    if (obj_type(v) == T_FLOAT) {
        double d = ((Float *)v)->d;
        if (d >= -2147483648.0 && d < 2147483648.0) return (int64_t)d; /* NaN fails both tests */
        die("subs: índices devem ser inteiros");
    }
    if (num_is_exact(v)) die("subs: índices devem ser inteiros");
    die_cast("java.lang.Number",
             "Cannot invoke \"java.lang.Character.charValue()\" because \"x\" is null", v,
             "subs: índices devem ser inteiros");
    return 0;
}
/*
 * `(subs s start end)`: the UTF-16 units of `s` from `start` (inclusive) to `end`
 * (exclusive), both tagged fixnums, as on the JVM.
 *
 * They must satisfy 0 <= start <= end <= (count s); otherwise the call is fatal,
 * where the JVM throws StringIndexOutOfBoundsException. A bound inside a
 * character outside the BMP keeps its surrogate half (WTF-8). A double bound
 * truncates. A non-string `s` or non-number bound throws the JVM's
 * ClassCastException, or for nil its NullPointerException (#1063); the core's
 * two-argument `subs` passes a nil `end` for a non-string `s`, naming the
 * one-argument `substring`. Allocates the result; `s` must be rooted by the
 * caller. O(len). ABI: counterpart `str_sub`.
 */
Value cljn_str_sub(Value s, Value start, Value end) {
    if (obj_type(s) != T_STR) {
        die_cast("java.lang.String",
                 end == NIL ? "Cannot invoke \"String.substring(int)\" because \"s\" is null"
                            : "Cannot invoke \"String.substring(int, int)\" because \"s\" is null",
                 s, "subs: esperava string");
    }
    Str *text = (Str *)s;
    int64_t from = subs_bound(start);
    int64_t to = subs_bound(end);
    if (from < 0 || to < from) {
        die("subs: índices fora dos limites");
    }
    int first_low, last_low;
    size_t first = str_unit_offset(text, from, &first_low);
    size_t last = str_unit_offset(text, to, &last_low);
    if (last > text->len) {
        die("subs: índices fora dos limites");
    }
    if (from == to) {
        return cljn_str_from("", 0);
    }
    char *buffer = xalloc(last - first + 6);
    char *out = buffer;
    size_t body = first;
    if (first_low) {
        out = str_put_half(out, text, first, 1);
        body += str_width_at(text, first);
    }
    if (last > body) {
        out = str_copy(out, text->data + body, last - body);
    }
    if (last_low) {
        out = str_put_half(out, text, last, 0);
    }
    Value result = cljn_str_from(buffer, (long)(out - buffer));
    free(buffer);
    return result;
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

/* Largest number of significant digits a double needs to round-trip. */
#define FLOAT_MAX_DIGITS 17

/*
 * Shortest decimal digits of finite, nonzero `d` (#649): the fewest significant
 * digits whose correctly rounded value is `d` again, without sign or leading
 * zero, into `digits`; the decimal exponent of the first digit goes to `*exp10`.
 * Reads snprintf's %e text without assuming its radix character and checks the
 * round trip with strtod on that same text, so LC_NUMERIC does not matter.
 * Returns the digit count. Does not allocate.
 */
static int float_shortest_digits(double d, char digits[FLOAT_MAX_DIGITS + 1], int *exp10) {
    char text[48];
    int p = 1;
    snprintf(text, sizeof text, "%.*e", p - 1, d);
    while (p < FLOAT_MAX_DIGITS && strtod(text, NULL) != d) {
        p++;
        snprintf(text, sizeof text, "%.*e", p - 1, d);
    }
    int n = 0;
    const char *c = text;
    for (; *c && *c != 'e' && *c != 'E'; c++) {
        if (*c >= '0' && *c <= '9') digits[n++] = *c;
    }
    digits[n] = 0;
    *exp10 = atoi(c + 1);
    return n;
}

/*
 * The first `keep` digits of `ds` (n digits) rounded half up on digit `keep`,
 * zero-padded past `n`, into `out` (room for keep + 2 bytes); a carry out of the
 * first digit prepends '1'. A `keep` of 0 yields "1" or "", and a negative one
 * "". Returns the length written. Does not allocate.
 */
static size_t float_round_digits(const char *ds, int n, long keep, char *out) {
    if (keep <= 0) {
        int up = keep == 0 && ds[0] >= '5';
        if (up) out[0] = '1';
        return (size_t)up;
    }
    for (long i = 0; i < keep; i++) out[i] = i < n ? ds[i] : '0';
    if (keep < n && ds[keep] >= '5') {
        long i = keep - 1;
        while (i >= 0 && out[i] == '9') out[i--] = '0';
        if (i >= 0) {
            out[i]++;
        } else {
            memmove(out + 1, out, (size_t)keep);
            out[0] = '1';
            return (size_t)keep + 1;
        }
    }
    return (size_t)keep;
}

/* Append `%.<precision>f` of the digits `ds`/`exp10` to `b`. */
static void float_fixed_text(SB *b, const char *ds, int n, int exp10, long precision) {
    long keep = (long)exp10 + 1 + precision;
    char *digits = (char *)xalloc((size_t)(keep > 0 ? keep : 0) + (size_t)precision + 3);
    size_t len = float_round_digits(ds, n, keep, digits);
    size_t want = (size_t)precision + 1;
    if (len < want) { /* left-pad to one integer digit plus the fraction */
        memmove(digits + (want - len), digits, len);
        memset(digits, '0', want - len);
        len = want;
    }
    sb_write(b, digits, len - (size_t)precision);
    if (precision > 0) {
        sb_putc(b, '.');
        sb_write(b, digits + len - (size_t)precision, (size_t)precision);
    }
    free(digits);
}

/* Append `%.<precision>e` of the digits `ds`/`exp10` to `b`. */
static void float_scientific_text(SB *b, const char *ds, int n, int exp10, long precision) {
    char *digits = (char *)xalloc((size_t)precision + 3);
    size_t len = float_round_digits(ds, n, precision + 1, digits);
    if (len > (size_t)precision + 1) { /* 9.99 -> 10.0: one more decade */
        exp10++;
        len--;
    }
    sb_putc(b, digits[0]);
    if (precision > 0) {
        sb_putc(b, '.');
        sb_write(b, digits + 1, len - 1);
    }
    char exponent[16];
    int width = snprintf(exponent, sizeof exponent, "e%c%02d", exp10 < 0 ? '-' : '+',
                         exp10 < 0 ? -exp10 : exp10);
    sb_write(b, exponent, (size_t)width);
    free(digits);
}

/*
 * `(__cljn-str-format-float conversion precision x)`: the text of double `x` for
 * `format`'s "f" or "e" conversion with `precision` fraction digits (#649), as
 * java.util.Formatter renders it in an English locale: half-up rounding over the
 * shortest decimal digits of `x`, zeros past them, "-" for any negative value
 * including -0.0, and "NaN", "Infinity" or "-Infinity". Independent of the
 * process locale. Other inputs are fatal: the compiled `format` checks them.
 * Allocates the result once. ABI: counterpart `str_float_text`.
 */
Value cljn_str_format_float(Value conversion, Value precision, Value x) {
    Str *conv = str_require(conversion, "format: conversão inválida");
    if (obj_type(x) != T_FLOAT || !IS_FIX(precision) || FIX(precision) < 0 || conv->len != 1) {
        die("format: argumento de ponto flutuante inválido");
    }
    double d = ((Float *)x)->d;
    if (d != d) return cljn_str_from("NaN", 3);
    uint64_t bits;
    memcpy(&bits, &d, sizeof bits);
    int negative = (int)(bits >> 63);
    if (d > 1.7976931348623157e308 || d < -1.7976931348623157e308) {
        return negative ? cljn_str_from("-Infinity", 9) : cljn_str_from("Infinity", 8);
    }
    char ds[FLOAT_MAX_DIGITS + 1] = "0";
    int n = 1;
    int exp10 = 0;
    if (d != 0) n = float_shortest_digits(negative ? -d : d, ds, &exp10);
    SB b;
    sb_init(&b);
    if (negative) sb_putc(&b, '-');
    if (conv->data[0] == 'e') {
        float_scientific_text(&b, ds, n, exp10, (long)FIX(precision));
    } else {
        float_fixed_text(&b, ds, n, exp10, (long)FIX(precision));
    }
    Value out = cljn_str_from(b.p, (long)b.len);
    free(b.p);
    return out;
}
