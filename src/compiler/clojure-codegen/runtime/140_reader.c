
/*
 * Runtime EDN reader used by read-string.
 *
 * Recursive descent produces native Values for nil, booleans, fixnum integers,
 * strings, keywords, characters, vectors, maps, namespaced maps `#:ns{...}`
 * (#642), sets, and lists. Symbols, floats, ratios, and other reader macros are
 * unsupported and throw {:kind :invalid-input}.
 *
 * A form nested more than RS_MAX_DEPTH levels deep is :invalid-input (#93).
 *
 * Trivia matches the compiler reader: separators are the comma and the UTF-8
 * decoded Character.isWhitespace domain, and a `;` comment ends at CR, LF, or end
 * of input.
 *
 * GC: parsing runs in a bounded no-GC region because partial structures are not
 * individually rooted. Allocation is bounded by the already-resident input.
 */

/* Deepest form level read-string accepts, as the compiler reader's
 * MAX_NESTING_DEPTH (#93); the top-level form is level 1. */
#define RS_MAX_DEPTH 2048

/* Reader cursor over the UTF-8 text `p[0..len)` of the source Str; `pos` is the
 * byte offset of the next character and `depth` the level of the form being
 * read, zero between top-level forms. */
typedef struct { const char *p; int64_t len; int64_t pos; int depth; } RS;

static Value rs_form(RS *r); /* fwd */

/* Reader parse errors are catchable: throw {:kind :invalid-input} so read/
 * read-string callers can recover with try/catch instead of aborting. */
static void rs_fail(void) {
    gc_disabled++;
    Value m = cljn_map_alloc(1);
    cljn_map_set(m, 0, cljn_kw("kind", 4), cljn_kw("invalid-input", 13));
    gc_disabled--;
    cljn_throw(m);
}

/* Byte at the cursor as 0..255, or -1 at end of input; does not advance. */
static int rs_peek(RS *r) { return r->pos < r->len ? (unsigned char)r->p[r->pos] : -1; }

/* True when code point `cp` is whitespace for Character.isWhitespace on the
 * JDK 21 tables: U+0009..U+000D, U+001C..U+0020, U+1680, U+2000..U+2006,
 * U+2008..U+200A, U+2028, U+2029, U+205F, and U+3000. NEL (U+0085) and the
 * non-breaking spaces U+00A0, U+2007, and U+202F are token constituents.
 * INVARIANT: mirrors clojure-reader `trivia::is_whitespace`, so compiled and
 * runtime reads split source text identically. */
static int rs_is_whitespace(uint32_t cp) {
    if (cp >= 0x09 && cp <= 0x0D) {
        return 1;
    }
    if (cp >= 0x1C && cp <= 0x20) {
        return 1;
    }
    if (cp >= 0x2000 && cp <= 0x200A) {
        return cp != 0x2007;
    }
    return cp == 0x1680 || cp == 0x2028 || cp == 0x2029 || cp == 0x205F || cp == 0x3000;
}

/* Byte length of the UTF-8 character at the cursor, or 0 at end of input.
 * An invalid or truncated sequence counts as one byte. */
static int rs_char_len(const RS *r) {
    if (r->pos >= r->len) {
        return 0;
    }
    int n;
    utf8_decode(r->p + r->pos, r->len - r->pos, &n);
    return n;
}

/* Byte length of the separator (whitespace or comma) at the cursor, or 0 when
 * the cursor is at end of input or on any other character. */
static int rs_separator_len(const RS *r) {
    if (r->pos >= r->len) {
        return 0;
    }
    int n;
    uint32_t cp = utf8_decode(r->p + r->pos, r->len - r->pos, &n);
    return (cp == ',' || rs_is_whitespace(cp)) ? n : 0;
}

/* True when the cursor ends a token: end of input, a separator, a collection
 * bracket, a string quote, or a comment. */
static int rs_at_delim(const RS *r) {
    int c = r->pos < r->len ? (unsigned char)r->p[r->pos] : -1;
    if (c == -1 || c == '[' || c == ']' || c == '{' || c == '}' || c == '(' ||
        c == ')' || c == '"' || c == ';') {
        return 1;
    }
    return rs_separator_len(r) > 0;
}

/* Advances the cursor over whole UTF-8 characters up to the next delimiter. */
static void rs_skip_token(RS *r) {
    while (!rs_at_delim(r)) {
        r->pos += rs_char_len(r);
    }
}

/* Consumes a line comment through its CR or LF terminator, or to end of input,
 * as LispReader$CommentReader does. The cursor starts on the `;`. */
static void rs_skip_comment(RS *r) {
    while (r->pos < r->len) {
        char c = r->p[r->pos++];
        if (c == '\n' || c == '\r') {
            return;
        }
    }
}

/* Consumes separators and line comments before the next form. */
static void rs_ws(RS *r) {
    for (;;) {
        int n = rs_separator_len(r);
        if (n > 0) {
            r->pos += n;
            continue;
        }
        if (rs_peek(r) != ';') {
            return;
        }
        rs_skip_comment(r);
    }
}

/* Stores the decimal value of the `len` ASCII digits at `digits` in `*out` and
 * returns 1, or returns 0 when the value exceeds `limit`. The runtime has only
 * fixnums, so a literal outside FIXNUM_MIN..FIXNUM_MAX is invalid input rather
 * than a BigInt as on the JVM. INVARIANT: the check runs before each multiply,
 * so the accumulator never overflows int64_t. */
static int rs_digits_value(const char *digits, int64_t len, int64_t limit, int64_t *out) {
    int64_t value = 0;
    for (int64_t i = 0; i < len; i++) {
        int64_t digit = digits[i] - '0';
        if (value > (limit - digit) / 10) {
            return 0;
        }
        value = value * 10 + digit;
    }
    *out = value;
    return 1;
}

/* Read an optionally signed decimal integer as a fixnum. Floating-point, ratio,
 * BigInt and BigDecimal syntax (`.`, `e`, `/`, `M` or `N` after the digits) and
 * values outside the fixnum range fail with `:invalid-input`. */
static Value rs_number(RS *r) {
    int64_t start = r->pos;
    if (rs_peek(r) == '-' || rs_peek(r) == '+') r->pos++;
    while (r->pos < r->len && r->p[r->pos] >= '0' && r->p[r->pos] <= '9') r->pos++;
    if (r->pos < r->len) {
        char c = r->p[r->pos];
        if (c == '.' || c == 'e' || c == 'E' || c == '/' || c == 'M' || c == 'N')
            rs_fail();
    }
    int64_t i = start, neg = 0;
    if (r->p[i] == '-') { neg = 1; i++; } else if (r->p[i] == '+') i++;
    int64_t magnitude;
    if (!rs_digits_value(r->p + i, r->pos - i, FIXNUM_MAX + neg, &magnitude)) {
        rs_fail();
    }
    return MK_FIX(neg ? -magnitude : magnitude);
}

/* Read a string literal from its opening quote. The escapes `\n`, `\t`, `\r`,
 * `\"` and `\\` are decoded; any other escaped character, including `u`, stands
 * for itself, where the JVM reader decodes or rejects it. An unterminated string
 * fails with `:invalid-input`. */
static Value rs_string(RS *r) {
    r->pos++; /* " */
    size_t cap = 16, len = 0;
    char *buf = (char *)xalloc(cap);
    while (r->pos < r->len) {
        char c = r->p[r->pos++];
        if (c == '"') { Value s = cljn_str_from(buf, (long)len); free(buf); return s; }
        if (c == '\\' && r->pos < r->len) {
            char e = r->p[r->pos++];
            switch (e) {
                case 'n': c = '\n'; break;
                case 't': c = '\t'; break;
                case 'r': c = '\r'; break;
                case '"': c = '"'; break;
                case '\\': c = '\\'; break;
                default: c = e;
            }
        }
        if (len + 1 > cap) { cap *= 2; buf = (char *)xrealloc(buf, cap); }
        buf[len++] = c;
    }
    free(buf);
    rs_fail();
    return NIL;
}

/* Read a keyword from its colon: the rest of the token, namespace included,
 * names the interned keyword. `::` keywords are not auto-resolved. */
static Value rs_keyword(RS *r) {
    r->pos++; /* : */
    int64_t start = r->pos;
    rs_skip_token(r);
    return cljn_kw(r->p + start, r->pos - start);
}

/* Read a character literal from its backslash: one UTF-8 character, `\u`
 * followed by hex digits, or the names space, newline, tab, return, formfeed
 * and backspace. Anything else fails with `:invalid-input`. */
static Value rs_char(RS *r) {
    r->pos++; /* backslash */
    if (r->pos >= r->len) rs_fail();
    int64_t start = r->pos;
    r->pos += rs_char_len(r); /* Always consume the first token character. */
    rs_skip_token(r);
    int64_t tl = r->pos - start;
    const char *t = r->p + start;
    if (tl == 1) return MK_CHAR((unsigned char)t[0]);
    if (t[0] == 'u' && tl > 1) {
        uint32_t cp = 0;
        for (int64_t i = 1; i < tl; i++) {
            char c = t[i]; int d;
            if (c >= '0' && c <= '9') d = c - '0';
            else if (c >= 'a' && c <= 'f') d = c - 'a' + 10;
            else if (c >= 'A' && c <= 'F') d = c - 'A' + 10;
            else rs_fail();
            cp = cp * 16 + (uint32_t)d;
        }
        return MK_CHAR(cp);
    }
    if (tl == 5 && !memcmp(t, "space", 5)) return MK_CHAR(' ');
    if (tl == 7 && !memcmp(t, "newline", 7)) return MK_CHAR('\n');
    if (tl == 3 && !memcmp(t, "tab", 3)) return MK_CHAR('\t');
    if (tl == 6 && !memcmp(t, "return", 6)) return MK_CHAR('\r');
    if (tl == 8 && !memcmp(t, "formfeed", 8)) return MK_CHAR('\f');
    if (tl == 9 && !memcmp(t, "backspace", 9)) return MK_CHAR('\b');
    { int n; uint32_t cp = utf8_decode(t, tl, &n); if (n == tl) return MK_CHAR(cp); }
    rs_fail();
    return NIL;
}

/* Read a vector from `[` by conjoining each form; end of input fails. */
static Value rs_vector(RS *r) {
    r->pos++; /* [ */
    Value v = cljn_vec_empty();
    for (;;) {
        rs_ws(r);
        int c = rs_peek(r);
        if (c == ']') { r->pos++; return v; }
        if (c == -1) rs_fail();
        v = cljn_conj(v, rs_form(r));
    }
}
/* Read a set from the `{` of `#{`. Duplicate elements collapse, where the JVM
 * reader rejects them. */
static Value rs_set(RS *r) {
    r->pos++; /* { (o '#' já foi consumido) */
    Value s = cljn_set_alloc(0);
    for (;;) {
        rs_ws(r);
        int c = rs_peek(r);
        if (c == '}') { r->pos++; return s; }
        if (c == -1) rs_fail();
        s = cljn_conj(s, rs_form(r));
    }
}
/* The namespace token of a `#:ns{...}` map: `len` bytes at `p`. */
typedef struct { const char *p; int64_t len; } RsNs;

/* Key `k` of a map body read under namespace `ns` (NULL for a plain map), as
 * the JVM reader qualifies it: a simple keyword takes `ns`, `:_/name` becomes
 * `:name`, and qualified keywords and other keys stay unchanged.
 * GC: runs inside the caller's no-GC region; the temporary name is freed. */
static Value rs_ns_key(Value k, const RsNs *ns) {
    if (ns == NULL || obj_type(k) != T_KW) {
        return k;
    }
    const Str *s = (const Str *)k;
    size_t slash = named_slash(s);
    if (slash == 1 && s->data[0] == '_') {
        return cljn_kw(s->data + 2, (long)(s->len - 2));
    }
    if (slash < s->len) {
        return k;
    }
    size_t n = (size_t)ns->len + 1 + s->len;
    char *name = xalloc(n);
    memcpy(name, ns->p, (size_t)ns->len);
    name[ns->len] = '/';
    memcpy(name + ns->len + 1, s->data, s->len);
    Value qualified = cljn_kw(name, (long)n);
    free(name);
    return qualified;
}

/* Read a map from `{`, qualifying its keys under `ns` (NULL for a plain map).
 * A key without a value fails; a duplicate key keeps the last value, where the
 * JVM reader rejects it. */
static Value rs_map(RS *r, const RsNs *ns) {
    r->pos++; /* { */
    Value m = cljn_map_alloc(0);
    for (;;) {
        rs_ws(r);
        int c = rs_peek(r);
        if (c == '}') { r->pos++; return m; }
        if (c == -1) rs_fail();
        Value k = rs_ns_key(rs_form(r), ns);
        rs_ws(r);
        if (rs_peek(r) == '}' || rs_peek(r) == -1) rs_fail();
        Value val = rs_form(r);
        m = cljn_assoc(m, k, val);
    }
}
/* Reads a list. Items are consed in reverse onto GC-managed cells and then
 * reversed, so a nested rs_fail that unwinds past this frame leaves no malloc'd
 * buffer behind.
 * GC: the caller holds the no-GC region, so the partial cells stay valid. */
static Value rs_list(RS *r) {
    r->pos++; /* ( */
    Value reversed = EMPTY;
    for (;;) {
        rs_ws(r);
        int c = rs_peek(r);
        if (c == ')') {
            r->pos++;
            break;
        }
        if (c == -1) {
            rs_fail();
        }
        reversed = cljn_cons(rs_form(r), reversed);
    }
    Value list = EMPTY;
    for (Value cell = reversed; cell != EMPTY; cell = ((Cons *)cell)->tail) {
        list = cljn_cons(((Cons *)cell)->head, list);
    }
    return list;
}

/* Read a namespaced map from the `:` of `#:ns{...}` (#642). The namespace is a
 * simple token that does not start with a digit or `:`; whitespace may precede
 * the `{`. `#::` auto-resolution has no current namespace at run time and,
 * as in clojure.edn, fails with `:invalid-input`, like any other malformed map. */
static Value rs_namespaced_map(RS *r) {
    r->pos++; /* : */
    int64_t start = r->pos;
    rs_skip_token(r);
    RsNs ns = {r->p + start, r->pos - start};
    if (ns.len == 0 || ns.p[0] == ':' || (ns.p[0] >= '0' && ns.p[0] <= '9') ||
        memchr(ns.p, '/', (size_t)ns.len) != NULL) {
        rs_fail();
    }
    rs_ws(r);
    if (rs_peek(r) != '{') {
        rs_fail();
    }
    return rs_map(r, &ns);
}

/* Read one form after any whitespace: a list, vector, map, namespaced map, set,
 * string, keyword, character, integer, `nil`, `true` or `false`. Symbols, other
 * dispatch macros and end of input fail with `:invalid-input`. */
static Value rs_form_at_level(RS *r) {
    rs_ws(r);
    int c = rs_peek(r);
    if (c == -1) rs_fail();
    if (c == '[') return rs_vector(r);
    if (c == '(') return rs_list(r);
    if (c == '{') return rs_map(r, NULL);
    if (c == '#') {
        r->pos++;
        if (rs_peek(r) == '{') return rs_set(r);
        if (rs_peek(r) == ':') return rs_namespaced_map(r);
        rs_fail();
    }
    if (c == '"') return rs_string(r);
    if (c == ':') return rs_keyword(r);
    if (c == '\\') return rs_char(r);
    if ((c == '-' || c == '+') && r->pos + 1 < r->len &&
        r->p[r->pos + 1] >= '0' && r->p[r->pos + 1] <= '9')
        return rs_number(r);
    if (c >= '0' && c <= '9') return rs_number(r);
    /* Only nil/true/false are accepted as non-numeric bare tokens. */
    int64_t start = r->pos;
    rs_skip_token(r);
    int64_t tl = r->pos - start;
    const char *t = r->p + start;
    if (tl == 3 && !memcmp(t, "nil", 3)) return NIL;
    if (tl == 4 && !memcmp(t, "true", 4)) return TRUEV;
    if (tl == 5 && !memcmp(t, "false", 5)) return FALSEV;
    rs_fail();
    return NIL;
}

/* Read one form one level down. A level past RS_MAX_DEPTH fails with
 * `:invalid-input` (#93), so adversarial nesting cannot exhaust the C stack;
 * the recursion is otherwise bounded only by the input. */
static Value rs_form(RS *r) {
    if (r->depth >= RS_MAX_DEPTH) {
        rs_fail();
    }
    r->depth++;
    Value v = rs_form_at_level(r);
    r->depth--;
    return v;
}

/* Parse and return the first supported EDN value in runtime string `sv`.
 * Parse errors throw {:kind :invalid-input} (catchable by read-string callers). */
Value cljn_read_string(Value sv) {
    if (obj_type(sv) != T_STR) die("read-string: esperava string");
    Str *s = (Str *)sv;
    RS r = { s->data, (int64_t)s->len, 0, 0 };
    gc_disabled++;
    Value v = rs_form(&r);
    gc_disabled--;
    return v;
}

/* Read one form from an open string reader, advancing its position. Parse errors
 * throw {:kind :invalid-input}. Only string readers are supported. */
Value cljn_read_from(Value rv) {
    Reader *rd = (Reader *)rv;
    if (rd->kind != RD_STRING || obj_type(rd->src) != T_STR) rs_fail();
    Str *s = (Str *)rd->src;
    RS r = { s->data, (int64_t)s->len, rd->pos, 0 };
    gc_disabled++;
    Value v = rs_form(&r);
    gc_disabled--;
    rd->pos = r.pos;
    return v;
}

/* True when a string reader has only whitespace remaining; consumes that
 * whitespace so a following read-from starts at end-of-input. */
Value cljn_reader_eof(Value rv) {
    Reader *rd = (Reader *)rv;
    if (rd->kind != RD_STRING || obj_type(rd->src) != T_STR) return b2v(1);
    Str *s = (Str *)rd->src;
    RS r = { s->data, (int64_t)s->len, rd->pos, 0 };
    rs_ws(&r);
    rd->pos = r.pos;
    return b2v(r.pos >= r.len);
}
