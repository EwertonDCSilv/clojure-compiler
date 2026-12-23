
/*
 * Runtime EDN reader used by read-string.
 *
 * Recursive descent produces native Values for nil, booleans, 64-bit integers,
 * strings, keywords, characters, symbols, vectors, maps, namespaced maps
 * `#:ns{...}` (#642), sets, and lists. The reader runs in one of two syntaxes
 * (#988): RS_CLOJURE for clojure.core `read-string` and `read` also reads the
 * reader macros `'x`, `@x`, `~x`, `~@x` and `#'x` as `(quote x)`,
 * `(clojure.core/deref x)`, `(clojure.core/unquote x)`,
 * `(clojure.core/unquote-splicing x)` and `(var x)`, and regex literals
 * `#"..."` as Patterns; RS_EDN for clojure.edn keeps the EDN grammar. Floats,
 * ratios, syntax-quote, metadata, `#(...)`, `#_`, reader conditionals and
 * `#=` are unsupported and throw {:kind :invalid-input}.
 *
 * A tagged literal `#tag value` (#752) reads its symbolic tag and its value and
 * passes both to the reader's tag callback, whose result is the form; the
 * callback runs before the enclosing collection takes the form, as the JVM
 * calls a data reader. `clojure.edn` builds the callback from `:readers` and
 * `:default`. Without a callback (`read-string`, `read-from`), or with a tag
 * that is not a symbol, the literal is :invalid-input; `#inst` and `#uuid` get
 * no built-in reader here.
 *
 * A form nested more than RS_MAX_DEPTH levels deep is :invalid-input (#93).
 *
 * Trivia matches the compiler reader: separators are the comma and the UTF-8
 * decoded Character.isWhitespace domain, and a `;` comment ends at CR, LF, or end
 * of input.
 *
 * GC: parsing runs in a bounded no-GC region because partial structures are not
 * individually rooted. Allocation is bounded by the already-resident input,
 * except for what a tag callback allocates; the callback also runs with
 * collection deferred, and a throw out of it restores the region through the
 * catching handler.
 */

/* Deepest form level read-string accepts, as the compiler reader's
 * MAX_NESTING_DEPTH (#93); the top-level form is level 1. */
#define RS_MAX_DEPTH 2048

/* The grammar a cursor reads (#988): EDN for clojure.edn, or Clojure for
 * clojure.core `read-string` and `read`, which add reader macros and regex
 * literals. */
typedef enum { RS_EDN, RS_CLOJURE } RsSyntax;

/* Reader cursor over the UTF-8 text `p[0..len)` of the source Str; `pos` is the
 * byte offset of the next character, `depth` the level of the form being read,
 * zero between top-level forms, `tagfn` the tag callback, a function of the
 * tag symbol and the value (#752), or NIL when tagged literals are invalid, and
 * `syntax` the grammar read (#988). */
typedef struct { const char *p; int64_t len; int64_t pos; int depth; Value tagfn; RsSyntax syntax; } RS;

/* A cursor at byte `pos` of Str `s` reading `syntax` with tag callback `tagfn`. */
static RS rs_at(const Str *s, int64_t pos, Value tagfn, RsSyntax syntax) {
    RS r = { .p = s->data, .len = (int64_t)s->len, .pos = pos, .depth = 0, .tagfn = tagfn,
             .syntax = syntax };
    return r;
}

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
 * bracket, a string quote, or a comment, and in the Clojure syntax also the
 * terminating macro characters `@`, `~`, `^`, backquote and backslash, as
 * LispReader.isTerminatingMacro (#988). */
static int rs_at_delim(const RS *r) {
    int c = r->pos < r->len ? (unsigned char)r->p[r->pos] : -1;
    if (c == -1 || c == '[' || c == ']' || c == '{' || c == '}' || c == '(' ||
        c == ')' || c == '"' || c == ';') {
        return 1;
    }
    if (r->syntax == RS_CLOJURE && c != 0 && strchr("@~^`\\", c) != NULL) {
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
 * returns 1, or returns 0 when the value exceeds `limit`. A literal outside the
 * 64-bit Long range is invalid input rather than a BigInt as on the JVM.
 * INVARIANT: the check runs before each multiply, so the accumulator never
 * overflows uint64_t. */
static int rs_digits_value(const char *digits, int64_t len, uint64_t limit, uint64_t *out) {
    uint64_t value = 0;
    for (int64_t i = 0; i < len; i++) {
        uint64_t digit = (uint64_t)(digits[i] - '0');
        if (value > (limit - digit) / 10) {
            return 0;
        }
        value = value * 10 + digit;
    }
    *out = value;
    return 1;
}

/* Read an optionally signed decimal integer as a Long, a fixnum or a box
 * (ADR-0026). Floating-point, ratio, BigInt and BigDecimal syntax (`.`, `e`,
 * `/`, `M` or `N` after the digits) and values outside the 64-bit range fail
 * with `:invalid-input`. GC: may allocate a box inside the no-GC region. */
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
    uint64_t magnitude;
    if (!rs_digits_value(r->p + i, r->pos - i, (uint64_t)INT64_MAX + (uint64_t)neg, &magnitude)) {
        rs_fail();
    }
    /* Negate in unsigned arithmetic: -2^63 has no positive int64_t. */
    return num_long(neg ? (int64_t)(0 - magnitude) : (int64_t)magnitude);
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
    if (slash == 1 && slash < s->len && s->data[0] == '_') {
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

/* Whether byte `c` after `#` starts a reader tag (#752): an ASCII letter, a
 * non-ASCII character, or a symbol punctuation character that no EDN dispatch
 * macro uses. `_` (discard), `#` (`##Inf`), `:` (namespaced map), `{`, digits
 * and the other dispatch characters are excluded. Pure. */
static int rs_tag_start(int c) {
    if ((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || c >= 0x80) {
        return 1;
    }
    return c != -1 && strchr("*+!-.$&%>|", c) != NULL;
}

/* Whether the `len` bytes at `t` spell a symbol usable as a tag: not a number
 * (`-1`), not `nil`, `true` or `false`, and with a non-empty namespace and name
 * around any `/`. Pure. */
static int rs_tag_symbol_ok(const char *t, int64_t len) {
    if (len >= 2 && (t[0] == '-' || t[0] == '+') && t[1] >= '0' && t[1] <= '9') {
        return 0;
    }
    if ((len == 3 && !memcmp(t, "nil", 3)) || (len == 4 && !memcmp(t, "true", 4)) ||
        (len == 5 && !memcmp(t, "false", 5))) {
        return 0;
    }
    const char *slash = memchr(t, '/', (size_t)len);
    return slash == NULL || (slash > t && slash < t + len - 1);
}

/* Read `#tag value` from the first character of the tag (#752) and return the
 * tag callback's result for the tag symbol and the value. A missing callback or
 * value, or a tag that is not a symbol, fails with `:invalid-input`; a throw out
 * of the callback propagates unchanged. The callback receives both Values
 * rooted on the shadow stack (call_fn2). */
static Value rs_tagged(RS *r) {
    int64_t start = r->pos;
    rs_skip_token(r);
    if (!rs_tag_symbol_ok(r->p + start, r->pos - start) || r->tagfn == NIL) {
        rs_fail();
    }
    Value tag = cljn_sym(r->p + start, (long)(r->pos - start));
    Value value = rs_form(r);
    return call_fn2(r->tagfn, tag, value);
}

/* Whether the `len` bytes at `t` spell a symbol as LispReader.matchSymbol
 * accepts it (#988): `/` alone, or a token that does not start with `/`, end
 * with `:`, or hold `::` past its first character, whose namespace (the text
 * before its last `/`) does not end with `:`, and whose name after the last `/`
 * is not empty unless the token ends in `ns//`. The caller has excluded
 * numbers, keywords and macro characters. Pure. */
static int rs_symbol_ok(const char *t, int64_t len) {
    if (len == 1 && t[0] == '/') {
        return 1;
    }
    if (t[0] == '/' || t[len - 1] == ':') {
        return 0;
    }
    int64_t slash = -1;
    for (int64_t i = 0; i < len; i++) {
        if (i > 0 && t[i] == ':' && t[i - 1] == ':' && i - 1 >= 1) {
            return 0;
        }
        slash = t[i] == '/' ? i : slash;
    }
    if (slash == len - 1) { /* `ns//`: the name is `/` itself. */
        return len >= 3 && t[len - 2] == '/' && t[len - 3] != ':';
    }
    return slash < 0 || t[slash - 1] != ':';
}

/* Read a bare token from the cursor: `nil`, `true`, `false` or a symbol. In
 * the EDN syntax a token holding `@` or `~` is invalid, as in EdnReader. Any
 * other malformed symbol fails with `:invalid-input`. */
static Value rs_token(RS *r) {
    int64_t start = r->pos;
    rs_skip_token(r);
    int64_t tl = r->pos - start;
    const char *t = r->p + start;
    if (tl == 3 && !memcmp(t, "nil", 3)) return NIL;
    if (tl == 4 && !memcmp(t, "true", 4)) return TRUEV;
    if (tl == 5 && !memcmp(t, "false", 5)) return FALSEV;
    if (tl == 0 || !rs_symbol_ok(t, tl) ||
        (r->syntax == RS_EDN && (memchr(t, '@', (size_t)tl) || memchr(t, '~', (size_t)tl)))) {
        rs_fail();
    }
    return cljn_sym(t, (long)tl);
}

/* `(head form)` for the reader macro whose character the cursor has passed:
 * the next form wrapped in a list under symbol `head` (#988). */
static Value rs_wrapped(RS *r, const char *head) {
    Value form = rs_form(r);
    return cljn_cons(cljn_sym(head, (long)strlen(head)), cljn_cons(form, EMPTY));
}

/* Read a Clojure-syntax reader macro from its `'`, `@` or `~` (#988): quote,
 * deref, unquote, or unquote-splicing for `~@`. Whitespace may separate the
 * macro from its form, but not `~` from the `@` of `~@`. */
static Value rs_macro(RS *r) {
    char c = r->p[r->pos++];
    if (c == '\'') {
        return rs_wrapped(r, "quote");
    }
    if (c == '@') {
        return rs_wrapped(r, "clojure.core/deref");
    }
    if (rs_peek(r) == '@') {
        r->pos++;
        return rs_wrapped(r, "clojure.core/unquote-splicing");
    }
    return rs_wrapped(r, "clojure.core/unquote");
}

/* Read a regex literal from the `"` of `#"..."` (#988). The text up to the
 * closing quote is the pattern source as written: a backslash keeps itself and
 * the character after it, as LispReader$RegexReader does. The result is a
 * java.util.regex.Pattern host object, as `re-pattern` builds. An unterminated
 * literal or a pattern outside the ADR-0022 dialect fails with
 * `:invalid-input`, where the JVM throws PatternSyntaxException.
 * GC: allocates inside the caller's no-GC region. */
static Value rs_regex(RS *r) {
    int64_t start = ++r->pos;
    while (r->pos < r->len && r->p[r->pos] != '"') {
        r->pos += r->p[r->pos] == '\\' && r->pos + 1 < r->len ? 2 : 1;
    }
    if (r->pos >= r->len) {
        rs_fail();
    }
    Value source = cljn_str_from(r->p + start, (long)(r->pos - start));
    r->pos++; /* " */
    Value program = cljn_regex_compile(source);
    if (obj_type(program) == T_STR) {
        rs_fail();
    }
    Value fields = cljn_conj(cljn_conj(cljn_vec_empty(), source), program);
    return cljn_host_object_new(cljn_sym("java.util.regex.Pattern", 23), fields);
}

/* Read the form after `#` (the cursor is past it): a set, a namespaced map, a
 * tagged literal, and in the Clojure syntax a var quote `#'x` as `(var x)` or a
 * regex literal (#988). Any other dispatch fails with `:invalid-input`. */
static Value rs_dispatch(RS *r) {
    r->pos++; /* # */
    int c = rs_peek(r);
    if (c == '{') return rs_set(r);
    if (c == ':') return rs_namespaced_map(r);
    if (rs_tag_start(c)) return rs_tagged(r);
    if (r->syntax == RS_CLOJURE && c == '\'') {
        r->pos++;
        return rs_wrapped(r, "var");
    }
    if (r->syntax == RS_CLOJURE && c == '"') return rs_regex(r);
    rs_fail();
    return NIL;
}

/* Read one form after any whitespace: a list, vector, map, namespaced map, set,
 * string, keyword, character, integer, symbol, `nil`, `true` or `false`, and in
 * the Clojure syntax the reader macros and regex literals (#988). Other
 * dispatch macros and end of input fail with `:invalid-input`. */
static Value rs_form_at_level(RS *r) {
    rs_ws(r);
    int c = rs_peek(r);
    if (c == -1) rs_fail();
    if (c == '[') return rs_vector(r);
    if (c == '(') return rs_list(r);
    if (c == '{') return rs_map(r, NULL);
    if (c == '#') return rs_dispatch(r);
    if (c == '"') return rs_string(r);
    if (c == ':') return rs_keyword(r);
    if (c == '\\') return rs_char(r);
    if ((c == '-' || c == '+') && r->pos + 1 < r->len &&
        r->p[r->pos + 1] >= '0' && r->p[r->pos + 1] <= '9')
        return rs_number(r);
    if (c >= '0' && c <= '9') return rs_number(r);
    if (r->syntax == RS_CLOJURE && (c == '\'' || c == '@' || c == '~')) return rs_macro(r);
    return rs_token(r);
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

/* Read one form of `r` in a no-GC region. Parse errors throw
 * {:kind :invalid-input}; a throw unwinds the region through its handler. */
static Value rs_read_one(RS *r) {
    gc_disabled++;
    Value v = rs_form(r);
    gc_disabled--;
    return v;
}

/* The first form of runtime string `sv` read in `syntax` with tag callback
 * `tagfn`. Fatal unless `sv` is a string and `tagfn` NIL or a function. */
static Value rs_read_string(Value sv, Value tagfn, RsSyntax syntax) {
    if (obj_type(sv) != T_STR) die("read-string: esperava string");
    if (tagfn != NIL && obj_type(tagfn) != T_FN) die("read-string: callback de tag inválido");
    RS r = rs_at((Str *)sv, 0, tagfn, syntax);
    return rs_read_one(&r);
}

/* One form of string reader `rv`, read in `syntax` with tag callback `tagfn`,
 * advancing the reader past it. Fails with :invalid-input for any other
 * reader. */
static Value rs_read_from(Value rv, Value tagfn, RsSyntax syntax) {
    Reader *rd = (Reader *)rv;
    if (rd->kind != RD_STRING || obj_type(rd->src) != T_STR) rs_fail();
    if (tagfn != NIL && obj_type(tagfn) != T_FN) die("read-from: callback de tag inválido");
    RS r = rs_at((Str *)rd->src, rd->pos, tagfn, syntax);
    Value v = rs_read_one(&r);
    rd->pos = r.pos;
    return v;
}

/* Parse and return the first form in runtime string `sv` in the Clojure
 * syntax: EDN plus the quote, deref, unquote and var reader macros and regex
 * literals (#988). Parse errors, tagged literals included, throw
 * {:kind :invalid-input} (catchable by read-string callers).
 * ABI: counterpart `read_string` in clojure-codegen/src/runtime_abi.rs (unary). */
Value cljn_read_string(Value sv) {
    return rs_read_string(sv, NIL, RS_CLOJURE);
}

/* `clojure.edn/read-string` with tags (#752): the first EDN value of runtime
 * string `sv`, where each `#tag value` becomes `(tagfn tag value)`. `tagfn` is
 * a function of two arguments. Parse errors throw {:kind :invalid-input}; a
 * throw out of `tagfn` propagates. GC: `tagfn` runs inside the reader's no-GC
 * region, so its allocations are collected only after the read.
 * ABI: counterpart `read_string_tagged` in clojure-codegen/src/runtime_abi.rs
 * (binary). */
Value cljn_read_string_tagged(Value sv, Value tagfn) {
    return rs_read_string(sv, tagfn, RS_EDN);
}

/* Read one form in the Clojure syntax, as cljn_read_string, from an open string
 * reader, advancing its position. Parse errors, tagged literals included, throw
 * {:kind :invalid-input}. Only string readers are supported.
 * ABI: counterpart `read_from` in clojure-codegen/src/runtime_abi.rs (unary). */
Value cljn_read_from(Value rv) {
    return rs_read_from(rv, NIL, RS_CLOJURE);
}

/* `clojure.edn/read` with tags (#752): one form of string reader `rv`, read as
 * cljn_read_string_tagged reads, advancing the reader past it. A throw out of
 * `tagfn` leaves the reader where it was.
 * ABI: counterpart `read_from_tagged` in clojure-codegen/src/runtime_abi.rs
 * (binary). */
Value cljn_read_from_tagged(Value rv, Value tagfn) {
    return rs_read_from(rv, tagfn, RS_EDN);
}

/* True when a string reader has only whitespace remaining; consumes that
 * whitespace so a following read-from starts at end-of-input. */
Value cljn_reader_eof(Value rv) {
    Reader *rd = (Reader *)rv;
    if (rd->kind != RD_STRING || obj_type(rd->src) != T_STR) return b2v(1);
    RS r = rs_at((Str *)rd->src, rd->pos, NIL, RS_EDN);
    rs_ws(&r);
    rd->pos = r.pos;
    return b2v(r.pos >= r.len);
}
