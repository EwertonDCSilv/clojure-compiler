/*
 * Regular expressions, part 4 of 4: matching (ADR-0022, #371).
 *
 * A Pike VM over the program of 99_regex_program.c. Positions are byte offsets
 * into the WTF-8 input, decoded into code points as Java does (a supplementary
 * character is one `.`). Each thread list holds at most one thread per
 * consuming instruction, in preference order, with its own capture and
 * loop-register slots; `rxm_add` follows SPLIT/JMP/SAVE/ASSERT/MARK/CHECK with
 * an explicit stack, so deep programs do not recurse. A MATCH cuts every less
 * preferred thread, which gives Java's leftmost-first result without
 * backtracking.
 *
 * The closure visits a non-consuming instruction once per step and per number
 * of loop iterations begun at the current position (`active`): two threads
 * that agree on both have the same future, since a CHECK only asks whether its
 * iteration began here, so the first (preferred) arrival wins. Counting matters
 * for Java's zero-length iteration rule: `(a*)*b` on "aaab" re-enters the inner
 * loop in an empty outer iteration and captures "". An empty iteration's CHECK
 * clears its register, so `active` counts enclosing loops only and stays within
 * the header's `depth`.
 *
 * Ownership: the thread lists and stack are malloc'd per call and freed before
 * return. GC: the exported entry points root the program and input while they
 * allocate the result vector and substrings inside a bounded no-GC region.
 * ABI: `cljn_regex_find`, `cljn_regex_matches`, `cljn_regex_slice`,
 * `cljn_regex_next` (runtime_abi.rs `regex_find`, `regex_matches`,
 * `regex_slice`, `regex_next`). Byte offsets are opaque cursors of the compiled
 * core: they only travel between these functions and are never user-visible. Complexity: O(input x instructions x depth x slots) time
 * and O(instructions x (depth + slots)) memory per call, with depth at most
 * RX_MAX_NULLABLE_DEPTH.
 */

/* A decoded program and its input. */
typedef struct {
    const RxHeader *h;
    const RxInst *code;
    const RxRange *ranges;
    const uint8_t *in;
    size_t len;
    size_t nslots; /* 2 x groups, then loop registers */
} RxVm;

/* A thread list: consuming `pcs[0..n)` in preference order, `index` for
 * membership, the slots of each thread at `caps[k * nslots]`, and the `stamp`
 * that marks the closure states visited while filling it. */
typedef struct {
    size_t n;
    int32_t *pcs;
    uint32_t *index;
    int64_t *caps;
    uint32_t stamp;
} RxList;

/* A pending exploration of `pc`, or the restoring of slot `slot` to `old`. */
typedef struct { int32_t pc; int32_t slot; int64_t old; } RxJob;

/* Scratch memory of one match: two lists, the job stack, working slots, the
 * visited closure states `seen[pc * (depth + 1) + active]` (list stamps), the
 * stamp `clock`, and `active`, the loop iterations begun at the current
 * position on the explored path. */
typedef struct {
    RxList lists[2];
    RxJob *stack;
    int64_t *work;
    int64_t *best;
    uint32_t *seen;
    size_t nseen;
    uint32_t clock;
    size_t active;
} RxScratch;

/* The code point at byte `pos`, its byte length in `*n`, or -1 at the end. */
static int64_t rxm_cp_at(const RxVm *vm, size_t pos, int *n) {
    if (pos >= vm->len) {
        *n = 0;
        return -1;
    }
    return utf8_decode((const char *)vm->in + pos, (int64_t)(vm->len - pos), n);
}

/* The code point ending at byte `pos`, or -1 at the start. */
static int64_t rxm_cp_before(const RxVm *vm, size_t pos) {
    if (pos == 0) {
        return -1;
    }
    size_t start = pos - 1;
    while (start > 0 && (vm->in[start] & 0xC0) == 0x80 && pos - start < 4) {
        start--;
    }
    int n;
    return utf8_decode((const char *)vm->in + start, (int64_t)(pos - start), &n);
}

/* Whether the input from `pos` is exactly one line terminator (or `\r\n`). */
static int rxm_final_terminator(const RxVm *vm, size_t pos) {
    int n;
    int64_t cp = rxm_cp_at(vm, pos, &n);
    if (!rx_line_terminator(cp)) {
        return 0;
    }
    if (cp == '\r' && pos + 2 == vm->len && vm->in[pos + 1] == '\n') {
        return 1;
    }
    return pos + (size_t)n == vm->len;
}

/* Whether `pos` lies between the `\r` and `\n` of a `\r\n` pair. */
static int rxm_inside_crlf(const RxVm *vm, size_t pos) {
    return pos > 0 && pos < vm->len && vm->in[pos - 1] == '\r' && vm->in[pos] == '\n';
}

/* Evaluates assertion `kind` at byte `pos`, with Java's line rules. */
static int rxm_assert(const RxVm *vm, int kind, size_t pos) {
    int n;
    int64_t next = rxm_cp_at(vm, pos, &n);
    int64_t prev = rxm_cp_before(vm, pos);
    switch (kind) {
    case RXA_BEGIN: return pos == 0;
    case RXA_END: return pos == vm->len;
    case RXA_END_LINE:
        return pos == vm->len || (!rxm_inside_crlf(vm, pos) && rxm_final_terminator(vm, pos));
    case RXA_BOL:
        return pos == 0 || (pos < vm->len && rx_line_terminator(prev) && !rxm_inside_crlf(vm, pos));
    case RXA_EOL: return pos == vm->len || (rx_line_terminator(next) && !rxm_inside_crlf(vm, pos));
    case RXA_WORD: return rx_word(prev) != rx_word(next);
    default: return rx_word(prev) == rx_word(next);
    }
}

/* Whether class instruction `inst` contains `cp`, folding ASCII case under `i`. */
static int rxm_class(const RxVm *vm, const RxInst *inst, int64_t cp) {
    int64_t other = cp;
    if (inst->flags & RXF_ICASE) {
        other = (cp >= 'a' && cp <= 'z') ? cp - ('a' - 'A') : rx_fold(cp);
    }
    int found = 0;
    for (int32_t i = 0; i < inst->y && !found; i++) {
        const RxRange *r = &vm->ranges[inst->x + i];
        found = (cp >= r->lo && cp <= r->hi) || (other >= r->lo && other <= r->hi);
    }
    return (inst->flags & RXF_NEGATE) ? !found : found;
}

/* Whether consuming instruction `inst` accepts code point `cp` (-1: the end). */
static int rxm_accepts(const RxVm *vm, const RxInst *inst, int64_t cp) {
    if (cp < 0) {
        return 0;
    }
    switch (inst->op) {
    case RXO_CHAR:
        return (inst->flags & RXF_ICASE) ? rx_fold(cp) == rx_fold(inst->x) : cp == inst->x;
    case RXO_ANY: return (inst->flags & RXF_DOTALL) || !rx_line_terminator(cp);
    case RXO_CLASS: return rxm_class(vm, inst, cp);
    default: return 0;
    }
}

/* Whether `op` consumes input or ends the match, i.e. is kept in a list. */
static int rxm_consumes(uint8_t op) {
    return op == RXO_CHAR || op == RXO_ANY || op == RXO_CLASS || op == RXO_MATCH;
}

/* Appends the consuming thread at `pc` with slots `s->work` to `l`, unless a
 * preferred thread already holds `pc`. */
static void rxm_push_thread(const RxVm *vm, const RxScratch *s, RxList *l, int32_t pc) {
    uint32_t k = l->index[pc];
    if (k < l->n && l->pcs[k] == pc) {
        return;
    }
    l->index[pc] = (uint32_t)l->n;
    l->pcs[l->n] = pc;
    memcpy(&l->caps[l->n * vm->nslots], s->work, vm->nslots * sizeof(int64_t));
    l->n++;
}

/* Whether closure state (`pc`, `s->active`) was already visited while filling
 * `l`; marks it otherwise. INVARIANT: `active` never exceeds the header's
 * depth (only enclosing MARK/CHECK loops can have begun here). */
static int rxm_seen(const RxVm *vm, RxScratch *s, const RxList *l, int32_t pc) {
    if (s->active > vm->h->depth) {
        die("regex: estado de laço inválido");
    }
    uint32_t *mark = &s->seen[(size_t)pc * (vm->h->depth + 1) + s->active];
    if (*mark == l->stamp) {
        return 1;
    }
    *mark = l->stamp;
    return 0;
}

/* Whether `slot` is a loop register, whose value at `pos` counts in `active`. */
static int rxm_is_register(const RxVm *vm, int32_t slot) {
    return slot >= (int32_t)(2 * vm->h->ngroups);
}

/* Writes `value` to `slot`, keeping `s->active` in step, without a restore. */
static void rxm_write(const RxVm *vm, RxScratch *s, int32_t slot, int64_t value, size_t pos) {
    if (rxm_is_register(vm, slot)) {
        s->active -= (size_t)(s->work[slot] == (int64_t)pos);
        s->active += (size_t)(value == (int64_t)pos);
    }
    s->work[slot] = value;
}

/* Writes `value` to `slot` and pushes the job that restores the old value. */
static void rxm_set(const RxVm *vm, RxScratch *s, size_t *top, int32_t slot, int64_t value,
                    size_t pos) {
    s->stack[(*top)++] = (RxJob){-1, slot, s->work[slot]};
    rxm_write(vm, s, slot, value, pos);
}

/* Follows one non-consuming instruction at `pc` for the thread in `s->work`;
 * returns the next pc to explore in the same thread, or -1 when it stops. An
 * empty iteration's CHECK clears its register as it leaves the loop. */
static int32_t rxm_follow(const RxVm *vm, RxScratch *s, size_t *top, int32_t pc, size_t pos) {
    const RxInst *inst = &vm->code[pc];
    int32_t slot = inst->op == RXO_SAVE ? inst->x : (int32_t)(2 * vm->h->ngroups) + inst->x;
    switch (inst->op) {
    case RXO_JMP: return inst->x;
    case RXO_SPLIT:
        s->stack[(*top)++] = (RxJob){inst->y, -1, 0};
        return inst->x;
    case RXO_SAVE:
    case RXO_MARK:
        rxm_set(vm, s, top, slot, (int64_t)pos, pos);
        return pc + 1;
    case RXO_CHECK:
        if (s->work[slot] != (int64_t)pos) {
            return pc + 1;
        }
        rxm_set(vm, s, top, slot, -1, pos);
        return inst->y;
    case RXO_ASSERT: return rxm_assert(vm, inst->x, pos) ? pc + 1 : -1;
    default: return -1;
    }
}

/* Adds the thread at `pc0` with slots `s->work` and every thread its epsilon
 * moves reach to list `l`, in preference order. `s->work` is restored on return.
 * INVARIANT: every job but the first is pushed by a newly visited closure state,
 * so the stack holds at most `nseen + 1` jobs. */
static void rxm_add(const RxVm *vm, RxScratch *s, RxList *l, int32_t pc0, size_t pos) {
    size_t top = 0;
    s->active = 0; /* every register is below `pos` after a consumed code point */
    s->stack[top++] = (RxJob){pc0, -1, 0};
    while (top > 0) {
        RxJob job = s->stack[--top];
        if (job.pc < 0) {
            rxm_write(vm, s, job.slot, job.old, pos);
            continue;
        }
        for (int32_t pc = job.pc; pc >= 0;) {
            if (rxm_consumes(vm->code[pc].op)) {
                rxm_push_thread(vm, s, l, pc);
                break;
            }
            if (rxm_seen(vm, s, l, pc)) {
                break;
            }
            pc = rxm_follow(vm, s, &top, pc, pos);
        }
    }
}

/* Empties `l` for a new step with a fresh stamp; on wraparound of the clock,
 * clears every visited mark first. */
static void rxm_reset_list(RxScratch *s, RxList *l) {
    l->n = 0;
    if (++s->clock == 0) {
        memset(s->seen, 0, s->nseen * sizeof(uint32_t));
        s->clock = 1;
    }
    l->stamp = s->clock;
}

/* Allocates the scratch memory of a program; returns 0 on failure. */
static int rxm_scratch_init(const RxVm *vm, RxScratch *s) {
    size_t ninst = vm->h->ninst;
    int ok = 1;
    for (int i = 0; i < 2; i++) {
        s->lists[i].n = 0;
        s->lists[i].pcs = malloc(ninst * sizeof(int32_t));
        s->lists[i].index = calloc(ninst, sizeof(uint32_t));
        s->lists[i].caps = malloc(ninst * vm->nslots * sizeof(int64_t));
        ok = ok && s->lists[i].pcs && s->lists[i].index && s->lists[i].caps;
    }
    /* Bounded by RX_MAX_INSTS x (RX_MAX_NULLABLE_DEPTH + 1): no overflow. */
    s->nseen = ninst * ((size_t)vm->h->depth + 1);
    s->seen = calloc(s->nseen, sizeof(uint32_t));
    s->clock = 0;
    s->stack = malloc((s->nseen + 1) * sizeof(RxJob));
    s->work = malloc(vm->nslots * sizeof(int64_t));
    s->best = malloc(vm->nslots * sizeof(int64_t));
    return ok && s->seen && s->stack && s->work && s->best;
}

/* Frees the scratch memory of `rxm_scratch_init`, also after a failure. */
static void rxm_scratch_free(RxScratch *s) {
    for (int i = 0; i < 2; i++) {
        free(s->lists[i].pcs);
        free(s->lists[i].index);
        free(s->lists[i].caps);
    }
    free(s->seen);
    free(s->stack);
    free(s->work);
    free(s->best);
}

/* Advances every thread of `from` over the code point at `pos` into `to`.
 * Returns 1 when a MATCH was taken (its slots in `s->best`); less preferred
 * threads are then dropped. With `whole`, a MATCH counts only at the end. */
static int rxm_step(const RxVm *vm, RxScratch *s, RxList *from, RxList *to, size_t pos, int whole) {
    int n;
    int64_t cp = rxm_cp_at(vm, pos, &n);
    rxm_reset_list(s, to);
    for (size_t k = 0; k < from->n; k++) {
        const RxInst *inst = &vm->code[from->pcs[k]];
        int64_t *caps = &from->caps[k * vm->nslots];
        if (inst->op == RXO_MATCH && (!whole || pos == vm->len)) {
            memcpy(s->best, caps, vm->nslots * sizeof(int64_t));
            return 1;
        }
        if (inst->op != RXO_MATCH && rxm_accepts(vm, inst, cp)) {
            memcpy(s->work, caps, vm->nslots * sizeof(int64_t));
            rxm_add(vm, s, to, from->pcs[k] + 1, pos + (size_t)n);
        }
    }
    return 0;
}

/* Runs the program from byte `start`: a search when `whole` is 0, else a match
 * of the whole input. Returns 1 with the slots in `s->best`, else 0. */
static int rxm_run(const RxVm *vm, RxScratch *s, size_t start, int whole) {
    int matched = 0;
    RxList *clist = &s->lists[0];
    RxList *nlist = &s->lists[1];
    rxm_reset_list(s, clist);
    for (size_t pos = start;;) {
        if (!matched && (!whole || pos == start)) {
            for (size_t i = 0; i < vm->nslots; i++) {
                s->work[i] = -1;
            }
            rxm_add(vm, s, clist, 0, pos);
        }
        if (clist->n == 0 && (matched || whole || pos >= vm->len)) {
            return matched; /* no thread left and no later start to try */
        }
        matched |= rxm_step(vm, s, clist, nlist, pos, whole);
        RxList *swap = clist;
        clist = nlist;
        nlist = swap;
        if (pos >= vm->len) {
            return matched; /* nothing is consumed at the end */
        }
        int n;
        rxm_cp_at(vm, pos, &n);
        pos += (size_t)n;
    }
}

/* Decodes program `prog` (fatal unless a program of cljn_regex_compile) over
 * string `input` into `vm`. */
static void rxm_vm(RxVm *vm, Value prog, Value input) {
    if (obj_type(prog) != T_BYTES || obj_type(input) != T_STR) {
        die("regex: esperava programa e string");
    }
    Bytes *b = (Bytes *)prog;
    vm->h = (const RxHeader *)b->data;
    if ((size_t)b->len < sizeof(RxHeader) || vm->h->magic != RX_MAGIC ||
        vm->h->depth > RX_MAX_NULLABLE_DEPTH) {
        die("regex: programa inválido");
    }
    /* SAFETY: cljn_regex_compile laid out the header, instructions and ranges
     * contiguously in this buffer, and Bytes data is malloc-aligned. */
    vm->code = (const RxInst *)(b->data + sizeof(RxHeader));
    vm->ranges = (const RxRange *)(b->data + sizeof(RxHeader) + vm->h->ninst * sizeof(RxInst));
    vm->in = (const uint8_t *)((Str *)input)->data;
    vm->len = ((Str *)input)->len;
    vm->nslots = 2 * vm->h->ngroups + vm->h->nregs;
}

/* The result vector `[start end g0 g1 ...]` of a match: `start` and `end` are
 * the byte offsets of group 0, each group a new substring or nil. GC: caller
 * roots `input`. */
static Value rxm_result(const RxVm *vm, const int64_t *slots, Value input) {
    gc_disabled++;
    Value v = cljn_conj(cljn_vec_empty(), MK_FIX(slots[0]));
    v = cljn_conj(v, MK_FIX(slots[1]));
    const char *data = ((Str *)input)->data;
    for (uint32_t g = 0; g < vm->h->ngroups; g++) {
        int64_t a = slots[2 * g];
        int64_t b = slots[2 * g + 1];
        Value item = (a < 0 || b < a) ? NIL : cljn_str_from(data + a, (long)(b - a));
        v = cljn_conj(v, item);
    }
    gc_disabled--;
    return v;
}

/* Shared body of the two entry points. */
static Value rxm_exec(Value prog, Value input, size_t start, int whole) {
    RxVm vm;
    RxScratch s = {0};
    rxm_vm(&vm, prog, input);
    if (start > vm.len) {
        return NIL;
    }
    int ok = rxm_scratch_init(&vm, &s);
    int found = ok && rxm_run(&vm, &s, start, whole);
    Value result = NIL;
    if (found) {
        cljn_gc_push(input);
        result = rxm_result(&vm, s.best, input);
        cljn_gc_popn(1);
    }
    rxm_scratch_free(&s);
    if (!ok) {
        die("regex: memória insuficiente");
    }
    return result;
}

/*
 * Search string `input` for the leftmost-first match of program `prog`,
 * starting at byte offset `start` (a fixnum at a code-point boundary).
 *
 * Accepts: a T_BYTES program of cljn_regex_compile and a T_STR; other types and
 * a negative start are fatal (the compiled core checks first).
 * Returns: nil, or a new vector `[start end g0 g1 ...]` (see rxm_result).
 * GC: inputs need not be rooted by the caller. Never throws.
 */
Value cljn_regex_find(Value prog, Value input, Value start) {
    if (!IS_FIX(start) || FIX(start) < 0) {
        die("regex: posição inicial inválida");
    }
    return rxm_exec(prog, input, (size_t)FIX(start), 0);
}

/*
 * Match program `prog` against the whole of string `input`, as
 * java.util.regex.Matcher.matches.
 *
 * Accepts and returns as cljn_regex_find, with `end` equal to the input length.
 */
Value cljn_regex_matches(Value prog, Value input) {
    return rxm_exec(prog, input, 0, 1);
}

/* Whether `v` is a fixnum byte offset within [0, len] of `s`. */
static int rxm_offset_ok(const Str *s, Value v) {
    return IS_FIX(v) && FIX(v) >= 0 && FIX(v) <= (int64_t)s->len;
}

/*
 * The substring of string `input` between byte offsets `from` and `to` (nil:
 * the end), both cursors from cljn_regex_find or cljn_regex_next, so they lie
 * on code-point boundaries.
 *
 * Accepts: a T_STR and fixnum offsets with from <= to <= length; anything else
 * is fatal (the compiled core only passes engine cursors).
 * Returns: a new string. GC: `input` need not be rooted; it is read before the
 * single allocation. Never throws. Complexity: O(to - from).
 */
Value cljn_regex_slice(Value input, Value from, Value to) {
    if (obj_type(input) != T_STR) {
        die("regex: esperava string");
    }
    Str *s = (Str *)input;
    Value end = to == NIL ? MK_FIX((int64_t)s->len) : to;
    if (!rxm_offset_ok(s, from) || !rxm_offset_ok(s, end) || FIX(from) > FIX(end)) {
        die("regex: cursor inválido");
    }
    return cljn_str_from(s->data + FIX(from), (long)(FIX(end) - FIX(from)));
}

/*
 * The byte offset after the code point at cursor `pos` of string `input`, or nil
 * at the end: where a search resumes after an empty match, as Matcher.find
 * moves one character past it.
 *
 * Accepts: a T_STR and a fixnum cursor within the string; anything else is
 * fatal. Returns a fixnum or nil without allocating. Never throws.
 */
Value cljn_regex_next(Value input, Value pos) {
    if (obj_type(input) != T_STR || !rxm_offset_ok((Str *)input, pos)) {
        die("regex: cursor inválido");
    }
    Str *s = (Str *)input;
    if (FIX(pos) >= (int64_t)s->len) {
        return NIL;
    }
    int n;
    utf8_decode(s->data + FIX(pos), (int64_t)s->len - FIX(pos), &n);
    return MK_FIX(FIX(pos) + n);
}
