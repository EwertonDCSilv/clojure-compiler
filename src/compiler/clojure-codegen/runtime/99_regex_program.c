/*
 * Regular expressions, part 3 of 4: program generation (ADR-0022, #371).
 *
 * Emits instructions from the parse tree by Thompson's construction (`rxg_*`):
 * one instruction per leaf, SPLIT/JMP for alternation and repetition, SAVE for
 * group boundaries. A loop over a sub-pattern that can match empty brackets each
 * iteration with MARK/CHECK and leaves when an iteration consumed nothing, which
 * reproduces Java's zero-length iteration rule (`(a*)*b` on "aaab" captures "").
 * Counted repetitions copy their sub-program, bounded by RX_MAX_INSTS.
 *
 * `cljn_regex_compile` serializes the program as `RxHeader`, the instructions
 * and the class ranges into one immutable T_BYTES value. Ownership: the parser
 * arenas and the instruction buffer are malloc'd here and freed before return on
 * every path. GC: only the returned Bytes or Str is allocated, after the source
 * is copied out of the heap. ABI: `cljn_regex_compile` (runtime_abi.rs
 * `regex_compile`).
 */

/* Generator state: the growing instruction buffer, the number of MARK/CHECK
 * registers, the current and deepest MARK/CHECK nesting, the sticky failure
 * flag and the parser whose tree is emitted. */
typedef struct {
    RxInst *code;
    size_t n;
    size_t cap;
    int32_t nregs;
    int32_t depth;     /* MARK/CHECK loops enclosing the current emission */
    int32_t max_depth; /* deepest such nesting, the header's `depth` */
    int failed;
    const RxParser *p;
} RxGen;

/* Appends an instruction and returns its index, or -1 past RX_MAX_INSTS or on
 * allocation failure (both set `failed`). */
static int32_t rxg_emit(RxGen *g, int op, int flags, int32_t x, int32_t y) {
    if (g->failed || g->n >= RX_MAX_INSTS ||
        !rx_reserve((void **)&g->code, &g->cap, g->n + 1, sizeof(RxInst))) {
        g->failed = 1;
        return -1;
    }
    RxInst *inst = &g->code[g->n];
    inst->op = (uint8_t)op;
    inst->flags = (uint8_t)flags;
    inst->x = x;
    inst->y = y;
    return (int32_t)g->n++;
}

/* Whether node `i` can match the empty string. */
static int rxg_nullable(const RxParser *p, int32_t i) {
    const RxNode *n = &p->nodes[i];
    switch (n->kind) {
    case RXN_CHAR:
    case RXN_ANY:
    case RXN_CLASS: return 0;
    case RXN_CAT: return rxg_nullable(p, n->left) && rxg_nullable(p, n->right);
    case RXN_ALT: return rxg_nullable(p, n->left) || rxg_nullable(p, n->right);
    case RXN_GROUP: return rxg_nullable(p, n->left);
    case RXN_REPEAT: return n->a == 0 || rxg_nullable(p, n->left);
    default: return 1;
    }
}

static void rxg_node(RxGen *g, int32_t i);

/* Points SPLIT `s` at its preferred and other targets, in greedy or lazy order. */
static void rxg_patch_split(RxGen *g, int32_t s, int32_t body, int32_t exit, int greedy) {
    if (s < 0 || g->failed) {
        return;
    }
    g->code[s].x = greedy ? body : exit;
    g->code[s].y = greedy ? exit : body;
}

/* `x|y`: SPLIT a, b; a: x; JMP end; b: y; end. */
static void rxg_alt(RxGen *g, const RxNode *n) {
    int32_t split = rxg_emit(g, RXO_SPLIT, 0, 0, 0);
    rxg_node(g, n->left);
    int32_t jump = rxg_emit(g, RXO_JMP, 0, 0, 0);
    int32_t other = (int32_t)g->n;
    rxg_node(g, n->right);
    rxg_patch_split(g, split, split + 1, other, 1);
    if (!g->failed) {
        g->code[jump].x = (int32_t)g->n;
    }
}

/* `x*` or `x*?`; a nullable `x` leaves the loop after an empty iteration. */
static void rxg_star(RxGen *g, int32_t child, int greedy) {
    int nullable = rxg_nullable(g->p, child);
    int32_t loop = rxg_emit(g, RXO_SPLIT, 0, 0, 0);
    int32_t reg = nullable ? g->nregs++ : -1;
    if (nullable) {
        rxg_emit(g, RXO_MARK, 0, reg, 0);
        g->depth++;
        g->max_depth = g->depth > g->max_depth ? g->depth : g->max_depth;
    }
    rxg_node(g, child);
    g->depth -= nullable;
    int32_t check = nullable ? rxg_emit(g, RXO_CHECK, 0, reg, 0) : -1;
    rxg_emit(g, RXO_JMP, 0, loop, 0);
    int32_t exit = (int32_t)g->n;
    rxg_patch_split(g, loop, loop + 1, exit, greedy);
    if (check >= 0 && !g->failed) {
        g->code[check].y = exit;
    }
}

/* Up to `count` optional copies of `child`: each copy's SPLIT leaves to the
 * common end, which the SPLITs record as a chain through `y` until patched. */
static void rxg_optional(RxGen *g, int32_t child, int32_t count, int greedy) {
    int32_t chain = -1;
    for (int32_t i = 0; i < count && !g->failed; i++) {
        int32_t split = rxg_emit(g, RXO_SPLIT, 0, 0, chain);
        chain = split;
        rxg_node(g, child);
    }
    int32_t end = (int32_t)g->n;
    while (chain >= 0 && !g->failed) {
        int32_t previous = g->code[chain].y;
        rxg_patch_split(g, chain, chain + 1, end, greedy);
        chain = previous;
    }
}

/* `x{min,max}` (max -1: unbounded), with `*`, `+` and `?` as special cases. */
static void rxg_repeat(RxGen *g, const RxNode *n) {
    for (int32_t i = 0; i < n->a && !g->failed; i++) {
        rxg_node(g, n->left);
    }
    if (n->b < 0) {
        rxg_star(g, n->left, n->greedy);
    } else {
        rxg_optional(g, n->left, n->b - n->a, n->greedy);
    }
}

/* Emits node `i`. */
static void rxg_node(RxGen *g, int32_t i) {
    const RxNode *n = &g->p->nodes[i];
    switch (n->kind) {
    case RXN_CHAR: rxg_emit(g, RXO_CHAR, n->flags & RXF_ICASE, n->a, 0); break;
    case RXN_ANY: rxg_emit(g, RXO_ANY, n->flags & RXF_DOTALL, 0, 0); break;
    case RXN_CLASS: rxg_emit(g, RXO_CLASS, n->flags & (RXF_ICASE | RXF_NEGATE), n->a, n->b); break;
    case RXN_ASSERT: rxg_emit(g, RXO_ASSERT, 0, n->a, 0); break;
    case RXN_CAT:
        rxg_node(g, n->left);
        rxg_node(g, n->right);
        break;
    case RXN_ALT: rxg_alt(g, n); break;
    case RXN_GROUP:
        rxg_emit(g, RXO_SAVE, 0, 2 * n->a, 0);
        rxg_node(g, n->left);
        rxg_emit(g, RXO_SAVE, 0, 2 * n->a + 1, 0);
        break;
    case RXN_REPEAT: rxg_repeat(g, n); break;
    default: break;
    }
}

/* UTF-16 units in source bytes [0, pos), the index unit of error messages. */
static int64_t rx_units_before(const RxParser *p, size_t pos) {
    int64_t units = 0;
    for (size_t i = 0; i < pos && i < p->len;) {
        int n;
        uint32_t cp = utf8_decode((const char *)p->src + i, (int64_t)(p->len - i), &n);
        units += cp > 0xFFFF ? 2 : 1;
        i += (size_t)n;
    }
    return units;
}

/* Outcomes of `rx_build`, and the source limit checked before it. */
enum { RXB_OK, RXB_PARSE, RXB_TOO_LARGE, RXB_TOO_DEEP, RXB_SOURCE };

/* The Portuguese error message Str of a failed parse or of a limit (`status`). */
static Value rx_error_value(const RxParser *p, int status) {
    char buf[256];
    const char *kind = p->error == RXE_DIALECT ? "construção regex fora do dialeto suportado"
                                               : "padrão regex inválido";
    if (status == RXB_SOURCE) {
        snprintf(buf, sizeof buf, "%s: fonte acima de 64 KiB", kind);
    } else if (status == RXB_TOO_LARGE) {
        snprintf(buf, sizeof buf, "%s: programa acima de %d instruções", kind, RX_MAX_INSTS);
    } else if (status == RXB_TOO_DEEP) {
        snprintf(buf, sizeof buf, "%s: repetições anuláveis aninhadas acima de %d", kind,
                 RX_MAX_NULLABLE_DEPTH);
    } else {
        snprintf(buf, sizeof buf, "%s: %s perto do índice %lld", kind, p->message,
                 (long long)rx_units_before(p, p->error_pos));
    }
    return cljn_str_from(buf, (long)strlen(buf));
}

/* Serializes the generated program into a new T_BYTES value. */
static Value rx_program_value(const RxGen *g, const RxParser *p) {
    RxHeader h = {RX_MAGIC,
                  (uint32_t)g->n,
                  (uint32_t)p->nranges,
                  (uint32_t)p->ngroups + 1,
                  (uint32_t)g->nregs,
                  (uint32_t)g->max_depth};
    size_t code_size = g->n * sizeof(RxInst);
    size_t size = sizeof h + code_size + p->nranges * sizeof(RxRange);
    Bytes *b = (Bytes *)obj_alloc(sizeof(Bytes), T_BYTES);
    b->len = (int64_t)size;
    b->data = gc_owned_alloc(size);
    memcpy(b->data, &h, sizeof h);
    memcpy(b->data + sizeof h, g->code, code_size);
    if (p->nranges) {
        memcpy(b->data + sizeof h + code_size, p->ranges, p->nranges * sizeof(RxRange));
    }
    return (Value)b;
}

/* Parses and generates `src[0..len)` into `g` (SAVE 0, body, SAVE 1, MATCH).
 * Returns an `RXB_*` outcome. */
static int rx_build(RxParser *p, RxGen *g) {
    int32_t root = rxp_parse(p);
    if (root < 0) {
        return RXB_PARSE;
    }
    g->p = p;
    rxg_emit(g, RXO_SAVE, 0, 0, 0);
    rxg_node(g, root);
    rxg_emit(g, RXO_SAVE, 0, 1, 0);
    rxg_emit(g, RXO_MATCH, 0, 0, 0);
    if (g->failed) {
        return RXB_TOO_LARGE;
    }
    return g->max_depth > RX_MAX_NULLABLE_DEPTH ? RXB_TOO_DEEP : RXB_OK;
}

/*
 * Compile the pattern in string `source` into a program.
 *
 * Accepts: a T_STR; another type is fatal (the compiled core checks first).
 * Returns: a new T_BYTES program, or a new T_STR holding the Portuguese error
 * message (outside the dialect, invalid, or above the ADR-0022 limits, including
 * RX_MAX_NULLABLE_DEPTH nested loops over sub-patterns matching "") that the
 * compiled core raises as PatternSyntaxException.
 * GC: `source` need not be rooted; it is copied before the single allocation.
 * Never throws. Complexity: O(source + program).
 */
Value cljn_regex_compile(Value source) {
    if (obj_type(source) != T_STR) {
        die("re-pattern: esperava string");
    }
    Str *s = (Str *)source;
    RxParser p = {0};
    RxGen g = {0};
    p.len = s->len;
    p.src = (const uint8_t *)xalloc(s->len ? s->len : 1);
    if (s->len) {
        memcpy((void *)p.src, s->data, s->len); /* data may be NULL when empty */
    }
    int status = s->len > RX_MAX_SOURCE ? RXB_SOURCE : rx_build(&p, &g);
    Value result = status == RXB_OK ? rx_program_value(&g, &p) : rx_error_value(&p, status);
    free((void *)p.src);
    free(p.nodes);
    free(p.ranges);
    free(g.code);
    return result;
}
