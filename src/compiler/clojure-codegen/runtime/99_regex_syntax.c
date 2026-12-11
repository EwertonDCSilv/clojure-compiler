/*
 * Regular expressions, part 1 of 4: syntax (ADR-0022, #371).
 *
 * The runtime compiles a closed subset of java.util.regex.Pattern syntax to a
 * small instruction program (99_regex_program.c) that a priority NFA runs
 * (99_regex_match.c). This fragment holds the shared program and parse-tree
 * types and limits, and the lexical layer of the parser: escapes, class
 * shorthands and character classes (`rxp_*`), classifying every failure as
 * outside the dialect (E0150) or invalid (E0151), the same classes and messages
 * as the analyzer's build-time recognizer (clojure-analyzer regex_dialect.rs).
 *
 * Ownership: the parser's node and range arenas are malloc'd and owned by the
 * caller of `rxp_parse` (99_regex_program.c frees them). Nothing here allocates
 * Values, throws or touches the GC.
 */

/* Limits of ADR-0022 §8. */
enum {
    RX_MAX_SOURCE = 65536,  /* bytes of pattern source */
    RX_MAX_INSTS = 65535,   /* instructions per program */
    RX_MAX_REPEAT = 1000,   /* bound of a counted repetition */
    RX_MAX_NULLABLE_DEPTH = 16, /* nesting of loops over sub-patterns matching "" */
    RX_MAGIC = 0x52583031u  /* "RX01": header tag of a serialized program */
};

/* Instruction opcodes. */
enum { RXO_CHAR, RXO_ANY, RXO_CLASS, RXO_SPLIT, RXO_JMP, RXO_SAVE, RXO_ASSERT,
       RXO_MARK, RXO_CHECK, RXO_MATCH };

/* Assertion kinds: `^`/`\A`, `\z`, `$`/`\Z` (end of input or before a final line
 * terminator), multiline `^` and `$`, `\b` and `\B`. */
enum { RXA_BEGIN, RXA_END, RXA_END_LINE, RXA_BOL, RXA_EOL, RXA_WORD, RXA_NOT_WORD };

/* Leaf and parser flags. */
enum { RXF_ICASE = 1, RXF_DOTALL = 2, RXF_MULTI = 4, RXF_COMMENTS = 8, RXF_NEGATE = 16 };

/* One instruction: CHAR (x = code point), CLASS (ranges [x, x+y)), SPLIT
 * (prefer x, then y), JMP x, SAVE (slot x), ASSERT (kind x), MARK (register x),
 * CHECK (register x; exit to y when the iteration was empty). */
typedef struct { uint8_t op; uint8_t flags; int32_t x; int32_t y; } RxInst;
typedef struct { uint32_t lo; uint32_t hi; } RxRange; /* Inclusive code-point range. */
/* Serialized program header; `ngroups` counts group 0, `depth` is the deepest
 * nesting of MARK/CHECK loops (at most RX_MAX_NULLABLE_DEPTH). */
typedef struct {
    uint32_t magic;
    uint32_t ninst;
    uint32_t nranges;
    uint32_t ngroups;
    uint32_t nregs;
    uint32_t depth;
} RxHeader;

/* Node kinds of the parse tree; CAT and ALT are binary. */
enum { RXN_EMPTY, RXN_CHAR, RXN_ANY, RXN_CLASS, RXN_CAT, RXN_ALT, RXN_GROUP, RXN_REPEAT, RXN_ASSERT };
/* `a`/`b`: code point, class first/count, group index, repeat min/max (-1 for
 * none) or assertion kind; `left`/`right`: child node indices. */
typedef struct { uint8_t kind; uint8_t flags; uint8_t greedy; int32_t a; int32_t b; int32_t left; int32_t right; } RxNode;

/* Error classes: a construct outside the dialect, or an invalid pattern. */
enum { RXE_NONE, RXE_DIALECT, RXE_INVALID };

/* Parser state: the pattern bytes and cursor, the active flags, the node and
 * class-range arenas, the group count and the first error with its message
 * and position. */
typedef struct {
    const uint8_t *src;
    size_t len;
    size_t pos;
    int flags;
    RxNode *nodes;
    size_t nnodes;
    size_t capnodes;
    RxRange *ranges;
    size_t nranges;
    size_t capranges;
    int ngroups;
    int error;
    const char *message;
    size_t error_pos;
} RxParser;

/* Records the first error at the current position; returns -1. */
static int32_t rxp_fail(RxParser *p, int error, const char *message) {
    if (p->error == RXE_NONE) {
        p->error = error;
        p->message = message;
        p->error_pos = p->pos;
    }
    return -1;
}

/* Grows `*buf` (of `*cap` items of `size` bytes) to hold `need` items; returns
 * 0 when allocation fails. Ownership stays with the caller. */
static int rx_reserve(void **buf, size_t *cap, size_t need, size_t size) {
    if (need <= *cap) {
        return 1;
    }
    size_t next = *cap ? *cap * 2 : 16;
    while (next < need) {
        next *= 2;
    }
    void *grown = realloc(*buf, next * size);
    if (!grown) {
        return 0;
    }
    *buf = grown;
    *cap = next;
    return 1;
}

/* Appends a node and returns its index, or -1 on allocation failure. */
static int32_t rxp_node(RxParser *p, int kind, int32_t a, int32_t b) {
    if (!rx_reserve((void **)&p->nodes, &p->capnodes, p->nnodes + 1, sizeof(RxNode))) {
        return rxp_fail(p, RXE_INVALID, "memória insuficiente");
    }
    RxNode *n = &p->nodes[p->nnodes];
    n->kind = (uint8_t)kind;
    n->flags = (uint8_t)(p->flags & (RXF_ICASE | RXF_DOTALL | RXF_MULTI));
    n->greedy = 1;
    n->a = a;
    n->b = b;
    n->left = -1;
    n->right = -1;
    return (int32_t)p->nnodes++;
}

/* Joins two nodes with CAT or ALT; -1 operands propagate. */
static int32_t rxp_join(RxParser *p, int kind, int32_t left, int32_t right) {
    if (left < 0 || right < 0) {
        return -1;
    }
    int32_t n = rxp_node(p, kind, 0, 0);
    if (n >= 0) {
        p->nodes[n].left = left;
        p->nodes[n].right = right;
    }
    return n;
}

/* Appends the range [lo, hi]; returns 0 on allocation failure. */
static int rxp_range(RxParser *p, uint32_t lo, uint32_t hi) {
    if (!rx_reserve((void **)&p->ranges, &p->capranges, p->nranges + 1, sizeof(RxRange))) {
        rxp_fail(p, RXE_INVALID, "memória insuficiente");
        return 0;
    }
    p->ranges[p->nranges].lo = lo;
    p->ranges[p->nranges].hi = hi;
    p->nranges++;
    return 1;
}

/* ASCII character tests, independent of the C locale. */
static int rx_digit(int c) {
    return c >= '0' && c <= '9';
}
/* Whether `c` is an ASCII letter. */
static int rx_alpha(int c) {
    return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z');
}
/* ASCII lowercase of `c`; other values are returned unchanged. */
static int rx_lower(int c) {
    return (c >= 'A' && c <= 'Z') ? c + ('a' - 'A') : c;
}
/* The value of hexadecimal digit `c`, or -1. */
static int rx_hex_digit(int c) {
    if (rx_digit(c)) {
        return c - '0';
    }
    c = rx_lower(c);
    return (c >= 'a' && c <= 'f') ? c - 'a' + 10 : -1;
}

/* Whether `cp` is one of Java's line terminators. */
static int rx_line_terminator(int64_t cp) {
    return cp == '\n' || cp == '\r' || cp == 0x85 || cp == 0x2028 || cp == 0x2029;
}

/* Whether `cp` is an ASCII word character ([A-Za-z0-9_]), as `\w` and `\b`. */
static int rx_word(int64_t cp) {
    return (cp >= 'a' && cp <= 'z') || (cp >= 'A' && cp <= 'Z') || (cp >= '0' && cp <= '9') ||
           cp == '_';
}

/* ASCII lower case of `cp` (the only folding of `(?i)` without UNICODE_CASE). */
static int64_t rx_fold(int64_t cp) {
    return (cp >= 'A' && cp <= 'Z') ? cp + ('a' - 'A') : cp;
}

/* The code point at byte `pos` of the source, and its byte length in `*n`. */
static uint32_t rxp_peek_cp(const RxParser *p, int *n) {
    return utf8_decode((const char *)p->src + p->pos, (int64_t)(p->len - p->pos), n);
}

/* Skips a `#` comment up to, not including, the next line terminator. */
static void rxp_skip_comment_line(RxParser *p) {
    while (p->pos < p->len) {
        int n;
        uint32_t cp = rxp_peek_cp(p, &n);
        if (rx_line_terminator(cp)) {
            return;
        }
        p->pos += (size_t)n;
    }
}

/* In comments mode, skips whitespace and `#` comments to the end of the line. */
static void rxp_skip_comments(RxParser *p) {
    if (!(p->flags & RXF_COMMENTS)) {
        return;
    }
    while (p->pos < p->len) {
        uint8_t c = p->src[p->pos];
        if (c == '#') {
            rxp_skip_comment_line(p);
        } else if (c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\f' || c == 0x0B) {
            p->pos++;
        } else {
            return;
        }
    }
}

/* The next significant source byte, or -1 at the end. */
static int rxp_peek(RxParser *p) {
    rxp_skip_comments(p);
    return p->pos < p->len ? p->src[p->pos] : -1;
}

/* Reads `digits` hexadecimal digits as a code point, or -1. */
static int64_t rxp_hex(RxParser *p, int digits) {
    int64_t value = 0;
    for (int i = 0; i < digits; i++) {
        if (p->pos >= p->len || rx_hex_digit(p->src[p->pos]) < 0) {
            return -1;
        }
        value = value * 16 + rx_hex_digit(p->src[p->pos++]);
    }
    return value;
}

/* `\x{h...}`: a braced hexadecimal code point up to U+10FFFF, or -1. */
static int64_t rxp_hex_braced(RxParser *p) {
    int64_t value = 0;
    size_t start = ++p->pos;
    while (p->pos < p->len && rx_hex_digit(p->src[p->pos]) >= 0 && value <= 0x10FFFF) {
        value = value * 16 + rx_hex_digit(p->src[p->pos++]);
    }
    if (p->pos == start || p->pos >= p->len || p->src[p->pos] != '}' || value > 0x10FFFF) {
        return -1;
    }
    p->pos++;
    return value;
}

/* `\0ooo`: one to three octal digits with a value up to 0377, or -1. */
static int64_t rxp_octal(RxParser *p) {
    int64_t value = 0;
    int count = 0;
    while (count < 3 && p->pos < p->len && p->src[p->pos] >= '0' && p->src[p->pos] <= '7' &&
           value * 8 + (p->src[p->pos] - '0') <= 0377) {
        value = value * 8 + (p->src[p->pos++] - '0');
        count++;
    }
    return count ? value : -1;
}

/* A parsed escape: a literal code point, a class shorthand (`cls` is one of
 * dDwWsS), an assertion (`cp` is its kind) or the start of `\Q` quoting. */
enum { RXX_CHAR, RXX_CLASS, RXX_ASSERT, RXX_QUOTE };
typedef struct { int kind; int64_t cp; int cls; } RxEscape; /* One parsed escape (RXX_*). */

/* The code point of a control escape letter (`\t`, `\n`, `\r`, `\f`, `\a`, `\e`),
 * or -1 for another letter. */
static int64_t rx_control_escape(uint32_t c) {
    switch (c) {
    case 't': return '\t';
    case 'n': return '\n';
    case 'r': return '\r';
    case 'f': return '\f';
    case 'a': return 0x07;
    case 'e': return 0x1B;
    default: return -1;
    }
}

/* Parses a numeric escape after `\x`, `\u` or `\0` into `out->cp`; returns -1
 * with an error for malformed digits. */
static int rxp_numeric_escape(RxParser *p, uint32_t c, RxEscape *out) {
    if (c == 'x') {
        int braced = p->pos < p->len && p->src[p->pos] == '{';
        out->cp = braced ? rxp_hex_braced(p) : rxp_hex(p, 2);
    } else if (c == 'u') {
        out->cp = rxp_hex(p, 4);
    } else {
        out->cp = rxp_octal(p);
    }
    return out->cp < 0 ? rxp_fail(p, RXE_INVALID, "escape numérico inválido") : 0;
}

/* Classifies an escape letter that is neither control, numeric nor shorthand:
 * assertions and `\Q` outside classes; other letters are invalid or outside the
 * dialect. Returns -1 with an error, else 0. */
static int rxp_letter_escape(RxParser *p, uint32_t c, int in_class, RxEscape *out) {
    const char *kinds = "bBAzZ";
    const char *where = strchr(kinds, (int)c);
    if (where && !in_class) {
        static const int assertion[] = {RXA_WORD, RXA_NOT_WORD, RXA_BEGIN, RXA_END, RXA_END_LINE};
        out->kind = RXX_ASSERT;
        out->cp = assertion[where - kinds];
        return 0;
    }
    if (c == 'Q') {
        out->kind = RXX_QUOTE;
        return in_class ? rxp_fail(p, RXE_DIALECT, "\\Q dentro de classe") : 0;
    }
    if (strchr("cGhHvVRXpPkN", (int)c)) {
        return rxp_fail(p, RXE_DIALECT, "escape fora do dialeto");
    }
    return rxp_fail(p, RXE_INVALID, "escape desconhecido");
}

/* Parses the escape after a backslash at `p->pos` into `out`; returns -1 with an
 * error, else 0. */
static int rxp_escape(RxParser *p, int in_class, RxEscape *out) {
    if (p->pos >= p->len) {
        return rxp_fail(p, RXE_INVALID, "barra invertida no fim do padrão");
    }
    int n;
    uint32_t c = rxp_peek_cp(p, &n);
    p->pos += (size_t)n;
    out->kind = RXX_CHAR;
    out->cp = rx_control_escape(c);
    if (out->cp >= 0) {
        return 0;
    }
    if (c == 'x' || c == 'u' || c == '0') {
        return rxp_numeric_escape(p, c, out);
    }
    if (c < 0x80 && c != 0 && strchr("dDwWsS", (int)c)) {
        out->kind = RXX_CLASS;
        out->cls = (int)c;
        return 0;
    }
    if (c >= '1' && c <= '9') {
        return rxp_fail(p, RXE_DIALECT, "referência a grupo");
    }
    if (rx_alpha((int)c)) {
        return rxp_letter_escape(p, c, in_class, out);
    }
    out->cp = c;
    return 0;
}

static const RxRange RX_DIGIT[] = {{'0', '9'}};
static const RxRange RX_WORD[] = {{'0', '9'}, {'A', 'Z'}, {'_', '_'}, {'a', 'z'}};
static const RxRange RX_SPACE[] = {{'\t', '\r'}, {' ', ' '}};

/* Adds the ranges of shorthand `cls` (dDwWsS), complementing the upper-case
 * forms over all code points; returns 0 on allocation failure. */
static int rxp_shorthand(RxParser *p, int cls) {
    int lower = rx_lower(cls);
    const RxRange *table = lower == 'd' ? RX_DIGIT : lower == 'w' ? RX_WORD : RX_SPACE;
    size_t count = lower == 'd' ? 1 : lower == 'w' ? 4 : 2;
    if (cls == lower) {
        for (size_t i = 0; i < count; i++) {
            if (!rxp_range(p, table[i].lo, table[i].hi)) {
                return 0;
            }
        }
        return 1;
    }
    uint32_t next = 0;
    for (size_t i = 0; i < count; i++) {
        if (table[i].lo > next && !rxp_range(p, next, table[i].lo - 1)) {
            return 0;
        }
        next = table[i].hi + 1;
    }
    return rxp_range(p, next, 0x10FFFF);
}

/* Parses one class endpoint: a literal or escaped code point into `*cp` (returns
 * 1), a shorthand added to the ranges (returns 2), or -1 with an error. */
static int rxp_class_endpoint(RxParser *p, int64_t *cp) {
    if (p->src[p->pos] != '\\') {
        int n;
        *cp = rxp_peek_cp(p, &n);
        p->pos += (size_t)n;
        return 1;
    }
    p->pos++;
    RxEscape e;
    if (rxp_escape(p, 1, &e) < 0) {
        return -1;
    }
    if (e.kind == RXX_CLASS) {
        return rxp_shorthand(p, e.cls) ? 2 : -1;
    }
    *cp = e.cp;
    return 1;
}

/* Parses one class item: an endpoint, a shorthand or a range `lo-hi`. */
static int rxp_class_item(RxParser *p) {
    int64_t lo;
    int kind = rxp_class_endpoint(p, &lo);
    if (kind != 1) {
        return kind < 0 ? -1 : 0;
    }
    int dash = rxp_peek(p) == '-';
    if (!dash || p->pos + 1 >= p->len || p->src[p->pos + 1] == ']') {
        return rxp_range(p, (uint32_t)lo, (uint32_t)lo) ? 0 : -1;
    }
    p->pos++;
    rxp_skip_comments(p);
    int64_t hi;
    if (p->pos >= p->len || rxp_class_endpoint(p, &hi) != 1 || hi < lo) {
        return rxp_fail(p, RXE_INVALID, "intervalo de caracteres inválido");
    }
    return rxp_range(p, (uint32_t)lo, (uint32_t)hi) ? 0 : -1;
}

/* Parses a class after `[`: optional `^`, items, `]`; a leading `]` is literal. */
static int32_t rxp_class(RxParser *p) {
    int negate = p->pos < p->len && p->src[p->pos] == '^';
    p->pos += (size_t)negate;
    size_t first = p->nranges;
    for (int first_item = 1;; first_item = 0) {
        int c = rxp_peek(p);
        if (c < 0) {
            return rxp_fail(p, RXE_INVALID, "classe de caracteres não fechada");
        }
        if (c == ']' && !first_item) {
            p->pos++;
            break;
        }
        if (c == '[' || (c == '&' && p->pos + 1 < p->len && p->src[p->pos + 1] == '&')) {
            return rxp_fail(p, RXE_DIALECT, "união ou interseção de classes");
        }
        if (rxp_class_item(p) < 0) {
            return -1;
        }
    }
    int32_t node = rxp_node(p, RXN_CLASS, (int32_t)first, (int32_t)(p->nranges - first));
    if (node >= 0 && negate) {
        p->nodes[node].flags |= RXF_NEGATE;
    }
    return node;
}
