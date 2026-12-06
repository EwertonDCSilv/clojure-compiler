/*
 * Regular expressions, part 2 of 4: grammar (ADR-0022, #371).
 *
 * Recursive descent over the syntax of 99_regex_syntax.c: `\Q...\E` quotes,
 * inline and scoped flags, groups, atoms, quantifiers, concatenation and
 * alternation, building the parse tree that 99_regex_program.c compiles.
 *
 * Ownership and GC: as 99_regex_syntax.c; nothing here allocates Values,
 * throws or touches the GC.
 */

/* `\Q...\E`: the quoted code points, to `\E` or the end of the pattern. */
static int32_t rxp_quote(RxParser *p) {
    int32_t acc = rxp_node(p, RXN_EMPTY, 0, 0);
    while (acc >= 0 && p->pos < p->len) {
        if (p->src[p->pos] == '\\' && p->pos + 1 < p->len && p->src[p->pos + 1] == 'E') {
            p->pos += 2;
            break;
        }
        int n;
        uint32_t cp = rxp_peek_cp(p, &n);
        p->pos += (size_t)n;
        acc = rxp_join(p, RXN_CAT, acc, rxp_node(p, RXN_CHAR, (int32_t)cp, 0));
    }
    return acc;
}

/* The node of an escape outside a class. */
static int32_t rxp_escape_atom(RxParser *p) {
    RxEscape e;
    if (rxp_escape(p, 0, &e) < 0) {
        return -1;
    }
    if (e.kind == RXX_QUOTE) {
        return rxp_quote(p);
    }
    if (e.kind == RXX_ASSERT) {
        return rxp_node(p, RXN_ASSERT, (int32_t)e.cp, 0);
    }
    if (e.kind == RXX_CHAR) {
        return rxp_node(p, RXN_CHAR, (int32_t)e.cp, 0);
    }
    size_t first = p->nranges;
    if (!rxp_shorthand(p, e.cls)) {
        return -1;
    }
    return rxp_node(p, RXN_CLASS, (int32_t)first, (int32_t)(p->nranges - first));
}

static int32_t rxp_alt(RxParser *p);

/* Applies inline flag letters after `(?` up to `)` or `:`; returns 1 for `)`
 * (flags apply to the rest of the group), 0 for `:` (a scoped group) or -1. */
static int rxp_flags(RxParser *p) {
    int on = 1;
    while (p->pos < p->len) {
        uint8_t c = p->src[p->pos++];
        int bit = c == 'i' ? RXF_ICASE : c == 's' ? RXF_DOTALL : c == 'm' ? RXF_MULTI
                : c == 'x' ? RXF_COMMENTS : 0;
        if (c == ')' || c == ':') {
            return c == ')';
        }
        if (c == '-' && on) {
            on = 0;
        } else if (bit) {
            p->flags = on ? (p->flags | bit) : (p->flags & ~bit);
        } else if (c == 'u' || c == 'd' || c == 'U') {
            return rxp_fail(p, RXE_DIALECT, "modificador fora do dialeto");
        } else {
            return rxp_fail(p, RXE_INVALID, "modificador desconhecido");
        }
    }
    return rxp_fail(p, RXE_INVALID, "modificador desconhecido");
}

/* Parses what follows `(?`: 0 for a non-capturing group, 1 for inline flags,
 * -1 with an error for lookarounds, named and atomic groups. */
static int rxp_group_prefix(RxParser *p) {
    int c = p->pos < p->len ? p->src[p->pos] : -1;
    if (c == ':') {
        p->pos++;
        return 0;
    }
    if (c == '=' || c == '!' || c == '<' || c == '>') {
        return rxp_fail(p, RXE_DIALECT, "lookaround, grupo nomeado ou atômico");
    }
    return rxp_flags(p);
}

/* Parses a group after `(`; flags set inside it end with it. */
static int32_t rxp_group(RxParser *p) {
    int saved = p->flags;
    int32_t index = -1;
    if (p->pos < p->len && p->src[p->pos] == '?') {
        p->pos++;
        int kind = rxp_group_prefix(p);
        if (kind != 0) {
            return kind < 0 ? -1 : rxp_node(p, RXN_EMPTY, 0, 0);
        }
    } else {
        index = ++p->ngroups;
    }
    int32_t body = rxp_alt(p);
    if (body < 0) {
        return -1;
    }
    if (rxp_peek(p) != ')') {
        return rxp_fail(p, RXE_INVALID, "grupo não fechado");
    }
    p->pos++;
    p->flags = saved;
    if (index < 0) {
        return body;
    }
    int32_t group = rxp_node(p, RXN_GROUP, index, 0);
    if (group >= 0) {
        p->nodes[group].left = body;
    }
    return group;
}

/* One atom: group, class, `.`, anchor, escape or literal code point. */
static int32_t rxp_atom(RxParser *p) {
    int c = rxp_peek(p);
    if (c == '*' || c == '+' || c == '?') {
        return rxp_fail(p, RXE_INVALID, "metacaractere solto");
    }
    if (c == '{') {
        return rxp_fail(p, RXE_DIALECT, "repetição sem átomo");
    }
    if (c == '(' || c == '[' || c == '.' || c == '^' || c == '$' || c == '\\') {
        p->pos++;
    }
    switch (c) {
    case '(': return rxp_group(p);
    case '[': return rxp_class(p);
    case '.': return rxp_node(p, RXN_ANY, 0, 0);
    case '^': return rxp_node(p, RXN_ASSERT, (p->flags & RXF_MULTI) ? RXA_BOL : RXA_BEGIN, 0);
    case '$': return rxp_node(p, RXN_ASSERT, (p->flags & RXF_MULTI) ? RXA_EOL : RXA_END_LINE, 0);
    case '\\': return rxp_escape_atom(p);
    default: break;
    }
    int n;
    uint32_t cp = rxp_peek_cp(p, &n);
    p->pos += (size_t)n;
    return rxp_node(p, RXN_CHAR, (int32_t)cp, 0);
}

/* Reads a decimal bound up to RX_MAX_REPEAT, or -1 without digits; -2 above it. */
static int32_t rxp_bound(RxParser *p) {
    int32_t value = -1;
    while (p->pos < p->len && rx_digit(p->src[p->pos])) {
        value = (value < 0 ? 0 : value) * 10 + (p->src[p->pos++] - '0');
        if (value > RX_MAX_REPEAT) {
            return -2;
        }
    }
    return value;
}

/* Parses `{n}`, `{n,}` or `{n,m}` after `{` into `*min`/`*max` (-1: none). */
static int rxp_bounds(RxParser *p, int32_t *min, int32_t *max) {
    *min = rxp_bound(p);
    *max = *min;
    if (*min >= 0 && p->pos < p->len && p->src[p->pos] == ',') {
        p->pos++;
        *max = rxp_bound(p);
    }
    if (*min == -2 || *max == -2) {
        return rxp_fail(p, RXE_INVALID, "limite de repetição acima de 1000");
    }
    if (*min < 0 || p->pos >= p->len || p->src[p->pos] != '}') {
        return rxp_fail(p, RXE_INVALID, "repetição inválida");
    }
    p->pos++;
    if (*max >= 0 && *max < *min) {
        return rxp_fail(p, RXE_INVALID, "intervalo de repetição inválido");
    }
    return 0;
}

/* Parses the quantifier after an atom into `*min`/`*max`; returns 0 when there is
 * none, 1 when there is one, -1 with an error. */
static int rxp_quantifier(RxParser *p, int32_t *min, int32_t *max) {
    int c = rxp_peek(p);
    if (c != '*' && c != '+' && c != '?' && c != '{') {
        return 0;
    }
    p->pos++;
    if (c == '{') {
        return rxp_bounds(p, min, max) < 0 ? -1 : 1;
    }
    *min = c == '+' ? 1 : 0;
    *max = c == '?' ? 1 : -1;
    return 1;
}

/* Whether the atom at the current position is a `\Q...\E` quote. */
static int rxp_at_quote(RxParser *p) {
    return rxp_peek(p) == '\\' && p->pos + 1 < p->len && p->src[p->pos + 1] == 'Q';
}

/* The node a quantifier applies to: the atom, or the last character of a quote
 * (the right child of its CAT), as Java applies it; -1 for an empty quote. */
static int32_t rxp_repeat_target(RxParser *p, int32_t atom, int quoted) {
    if (!quoted) {
        return atom;
    }
    if (p->nodes[atom].kind != RXN_CAT) {
        return rxp_fail(p, RXE_INVALID, "metacaractere solto");
    }
    return p->nodes[atom].right;
}

/* An atom with an optional greedy, lazy (`?`) or possessive (`+`) quantifier. */
static int32_t rxp_repeat(RxParser *p) {
    int quoted = rxp_at_quote(p);
    int32_t atom = rxp_atom(p);
    int32_t min = 0;
    int32_t max = 0;
    int found = atom < 0 ? -1 : rxp_quantifier(p, &min, &max);
    if (found <= 0) {
        return found < 0 ? -1 : atom;
    }
    int greedy = 1;
    if (p->pos < p->len && p->src[p->pos] == '?') {
        p->pos++;
        greedy = 0;
    } else if (p->pos < p->len && p->src[p->pos] == '+') {
        return rxp_fail(p, RXE_DIALECT, "quantificador possessivo");
    }
    int next = rxp_peek(p);
    if (next == '*' || next == '+' || next == '?' || next == '{') {
        return rxp_fail(p, RXE_INVALID, "metacaractere solto");
    }
    int32_t target = rxp_repeat_target(p, atom, quoted);
    int32_t node = target < 0 ? -1 : rxp_node(p, RXN_REPEAT, min, max);
    if (node < 0) {
        return -1;
    }
    p->nodes[node].left = target;
    p->nodes[node].greedy = (uint8_t)greedy;
    if (!quoted) {
        return node;
    }
    p->nodes[atom].right = node;
    return atom;
}

/* A concatenation up to `|`, `)` or the end. */
static int32_t rxp_cat(RxParser *p) {
    int32_t acc = rxp_node(p, RXN_EMPTY, 0, 0);
    for (;;) {
        int c = rxp_peek(p);
        if (acc < 0 || c < 0 || c == '|' || c == ')') {
            return acc;
        }
        acc = rxp_join(p, RXN_CAT, acc, rxp_repeat(p));
    }
}

/* Alternatives separated by `|`. */
static int32_t rxp_alt(RxParser *p) {
    int32_t acc = rxp_cat(p);
    while (acc >= 0 && rxp_peek(p) == '|') {
        p->pos++;
        acc = rxp_join(p, RXN_ALT, acc, rxp_cat(p));
    }
    return acc;
}

/* Parses the whole pattern; returns its root node or -1 with an error. */
static int32_t rxp_parse(RxParser *p) {
    int32_t root = rxp_alt(p);
    if (root >= 0 && p->pos < p->len) {
        return rxp_fail(p, RXE_INVALID, "')' sem grupo aberto");
    }
    return root;
}
