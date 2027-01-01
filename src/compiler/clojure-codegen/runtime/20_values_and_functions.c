/*
 * Scalar constructors, boxed Longs, cons cells, first-class functions, and
 * call ABI.
 *
 * ABI: callable entries receive `(self, argc, argv)` and return a tagged Value.
 * Counts and indices passed to helpers are raw machine integers unless stated.
 * GC: generated callers root heap-capable arguments before allocating helpers.
 */
static size_t str_join_surrogates(char *data, size_t len); /* fwd (95_strings.c, #322) */
static size_t str_join_seam(char *data, size_t seam, size_t len); /* fwd (95_strings.c, #653) */
/* Allocate and copy `len` raw UTF-8 bytes into a runtime string. O(len). */
Value cljn_str_from(const char *p, long len) {
    Str *s = str_obj_alloc(T_STR, (size_t)len);
    if (len > 0) memcpy(s->data, p, (size_t)len);
    /* INVARIANT: no adjacent surrogate halves survive (WTF-8 join, #322). */
    if (len > 0) s->len = str_join_surrogates(s->data, s->len);
    return (Value)s;
}
/*
 * Boxed 64-bit Longs (ADR-0026, #887).
 *
 * An integer outside the fixnum range `[-2^62, 2^62 - 1]` is a T_LONG heap
 * object holding its `int64_t` value; an integer inside that range is always a
 * fixnum. Generated fast paths test only the fixnum bit, so a box reaches the
 * runtime slow paths, which read it through `num_int64`.
 * INVARIANT: only `num_long` creates boxes, so a box never holds a fixnum-range
 * value and a fixnum never equals a box.
 * GC: a box is a leaf without owned buffers; `num_long` allocates, so callers
 * root heap Values live across it.
 */
/* Whether `v` is a boxed Long. Pure. */
static int num_is_long(Value v) {
    return obj_type(v) == T_LONG;
}
/* Whether `v` is a Long in either representation, a fixnum or a box. Pure. */
CLJN_INTERNAL int num_is_int64(Value v) {
    return IS_FIX(v) || num_is_long(v);
}
/* The 64-bit value of fixnum or boxed Long `v`; the caller checks
 * `num_is_int64` first. Pure. */
CLJN_INTERNAL int64_t num_int64(Value v) {
    if (IS_FIX(v)) {
        return FIX(v);
    }
    return ((Long *)v)->v;
}
/* The Long `n`: a fixnum when it fits, otherwise a new box. GC: allocates
 * only outside the fixnum range. */
CLJN_INTERNAL Value num_long(int64_t n) {
    if (n >= FIXNUM_MIN && n <= FIXNUM_MAX) {
        return MK_FIX(n);
    }
    Long *box = (Long *)obj_alloc(sizeof(Long), T_LONG);
    box->v = n;
    return (Value)box;
}
/*
 * The Long whose high and low 32-bit halves are fixnums `high` (signed) and
 * `low` (unsigned, 0..2^32-1), the form in which compiled code materializes an
 * integer literal outside the fixnum range (ADR-0026 §5). Returns a fixnum when
 * the value fits, otherwise a new box. GC: may allocate; the arguments are
 * immediates. Fatal "argumento não-numérico" when a half is not a fixnum.
 * ABI: counterpart `long_from_halves` in clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_long_from_halves(Value high, Value low) {
    if (!IS_FIX(high) || !IS_FIX(low)) {
        die("argumento não-numérico em long-from-halves");
    }
    uint64_t bits = ((uint64_t)FIX(high) << 32) | ((uint64_t)FIX(low) & 0xFFFFFFFFu);
    return num_long((int64_t)bits);
}
/* Return the immediate empty-list sentinel; does not allocate. */
Value cljn_empty(void) { return EMPTY; }
Value cljn_first(Value v);
Value cljn_rest(Value v);
Value cljn_count(Value v);
Value cljn_cons(Value h, Value t);

/* Whether `t` is a seqable collection that `cons` must turn into a seq (#287). */
static int cons_tail_needs_seq(Value t) {
    int type = obj_type(t);
    return type == T_VEC || type == T_SET || type == T_HSET || type == T_SMAP || type == T_SSET
        || type == T_STR || type == T_MAP || type == T_HMAP || type == T_RECORD
        || host_object_array_p(t);
}

/*
 * The seq of a vector, set, sorted collection, string (#216) or map or record
 * (#316) `coll` as cons cells, or EMPTY.
 *
 * GC: `coll` must be rooted by the caller; the head is rooted while the rest is
 * materialized. Allocates O(n) cells (#287).
 */
static Value cons_seq_of(Value coll) {
    if (FIX(cljn_count(coll)) == 0) {
        return EMPTY;
    }
    Value head = cljn_first(coll);
    cljn_gc_push(head);
    Value tail = cljn_rest(coll);
    cljn_gc_push(tail);
    Value seq = cljn_cons(head, tail);
    cljn_gc_popn(2);
    return seq;
}

/*
 * Allocate a cons cell from already-rooted head and tail Values. O(1) for list,
 * nil or empty tails; a vector, set or sorted-collection tail is first turned
 * into its seq, as on the JVM, so traversal never stops at it (#287); so is a
 * string (its characters, #216) and a map or record (its entries, #316).
 */
Value cljn_cons(Value h, Value t) {
    if (cons_tail_needs_seq(t)) {
        t = cons_seq_of(t);
    }
    /* GC: `h` is rooted by the caller; a converted tail is fresh and rooted here. */
    cljn_gc_push(t);
    Cons *c = (Cons *)obj_alloc(sizeof(Cons), T_CONS);
    cljn_gc_popn(1);
    GC_INIT(c->head, h);
    GC_INIT(c->tail, t);
    return (Value)c;
}

/* Allocate a function object with raw code/arity/count and NIL capture slots. */
Value cljn_make_fn(Value code, Value arity, Value nfree) {
    /* GC: capture values remain rooted until generated code fills freev. */
    Fn *f = (Fn *)obj_alloc(sizeof(Fn) + (size_t)nfree * sizeof(Value), T_FN);
    f->code = (void *)code;
    f->arity = (int64_t)arity;
    f->nfree = (int64_t)nfree;
    for (int64_t i = 0; i < f->nfree; i++) f->freev[i] = NIL;
    return (Value)f;
}
/* Store captured Value `v` at raw index `i`; does not allocate.
 * ABI: generated code calls it only to fill the closure the preceding
 * cljn_make_fn returned, with no safepoint between (lib.rs gen_make_fn,
 * ir_backend/calls.rs closure), so the closure is young and the store needs
 * no write barrier (GC_INIT, ADR-0035); CLJN_GC_VERIFY checks this. */
void cljn_fn_set_free(Value fn, Value i, Value v) { GC_INIT(((Fn *)fn)->freev[(size_t)i], v); }
/* Return a captured Value from raw index `i`; does not allocate. */
Value cljn_fn_free(Value fn, Value i) { return ((Fn *)fn)->freev[(size_t)i]; }
/* Return the raw native entry address carried by a function object. */
Value cljn_fn_code(Value fn) { return (Value)((Fn *)fn)->code; }
Value cljn_get(Value coll, Value key);              /* fwd (60_records_and_dispatch.c) */
Value cljn_get_or(Value coll, Value key, Value nf); /* fwd */
Value cljn_nth(Value coll, Value idx);              /* fwd */

static void throw_arity(int64_t argc, Value target); /* fwd (100_exceptions.c) */

/* Throw the ArityException of calling `target` unless a key or collection call
 * passes 1 to `max` arguments, as the JVM's IFn implementations accept (#1064).
 * Fatal before the core installs its arity hook. */
static void lookup_check_arity(int64_t argc, int64_t max, Value target) {
    if (argc < 1 || argc > max) {
        throw_arity(argc, target);
    }
}

/*
 * Entry of a callable wrapper (#317), with the uniform (self, argc, argv)
 * convention: calls the target in freev[0] as Clojure's IFn does. A keyword or
 * symbol looks itself up in its argument and a map looks its argument up, both
 * with an optional not-found; a set returns the member or nil; a vector indexes
 * with `nth`, whose bounds error is fatal. Does not allocate, except that a wrong
 * arity throws the core's ArityException.
 */
static Value lookup_invoke(Value self, int64_t argc, Value *argv) {
    Value target = ((Fn *)self)->freev[0];
    int type = obj_type(target);
    if (type == T_KW || type == T_SYM) {
        lookup_check_arity(argc, 2, target);
        return argc == 1 ? cljn_get(argv[0], target) : cljn_get_or(argv[0], target, argv[1]);
    }
    if (type == T_SET || type == T_HSET || type == T_SSET) {
        lookup_check_arity(argc, 1, target);
        return cljn_get(target, argv[0]);
    }
    if (type == T_VEC) {
        lookup_check_arity(argc, 1, target);
        return cljn_nth(target, argv[0]);
    }
    lookup_check_arity(argc, 2, target);
    return argc == 1 ? cljn_get(target, argv[0]) : cljn_get_or(target, argv[0], argv[1]);
}

static Value host_capability(Value v, Value capability); /* fwd: 60_records_and_dispatch.c */
static Value call_fn1(Value f, Value a); /* fwd: 100_exceptions.c */
/*
 * Entry of the callable wrapper of a reified IFn (#1366): calls its `invoke`
 * method with the object and the `argc` arguments, or, when it has none, its
 * `applyTo` with the arguments as a list. GC: the arguments are copied above
 * the shadow-stack top, which roots them and the object during the call.
 */
static Value reified_invoke(Value self, int64_t argc, Value *argv) {
    Value target = ((Fn *)self)->freev[0];
    Value invoke = host_capability(target, CORE_INVOKE);
    if (invoke == NIL) {
        Value apply_to = host_capability(target, CORE_APPLY_TO);
        cljn_gc_push(target);
        Value args = EMPTY;
        for (int64_t i = argc; i-- > 0;) {
            cljn_gc_push(args);
            args = cljn_cons(argv[i], args);
            cljn_gc_popn(1);
        }
        cljn_gc_popn(1);
        return call_fn2(apply_to, target, args);
    }
    Value *with_self = &gc_stack[gc_sp];
    with_self[0] = target;
    for (int64_t i = 0; i < argc; i++) with_self[i + 1] = argv[i];
    gc_sp += argc + 1;
    Value (*code)(Value, int64_t, Value *) = (Value (*)(Value, int64_t, Value *))((Fn *)invoke)->code;
    Value result = code(invoke, argc + 1, with_self);
    gc_sp -= argc + 1;
    return result;
}

/* Whether `f` is a keyword, symbol, map, set or vector, the non-function values
 * the JVM can call (records are not callable there either). Pure. */
static int lookup_callable(Value f) {
    switch (obj_type(f)) {
        case T_KW: case T_SYM: case T_MAP: case T_HMAP: case T_SMAP:
        case T_SET: case T_HSET: case T_SSET: case T_VEC:
            return 1;
    }
    return 0;
}

static int host_var_p(Value v);       /* fwd (98_host_objects.c) */
static void throw_not_fn(Value f);    /* fwd (100_exceptions.c) */
static Value host_var_value(Value v); /* fwd */

/*
 * Return the function object that calls `f`: `f` itself when it is one, or a
 * fresh wrapper whose entry is lookup_invoke for a keyword, symbol, map, set or
 * vector (#317). A Var resolves to its current value, binding included (#956).
 * Other values throw the JVM's exception through the core's hook (#963).
 * GC: `f` must be rooted by the caller. The wrapper is not rooted: generated code
 * calls it before any further allocation, and lookup_invoke allocates only to
 * throw a wrong-arity error.
 * ABI: counterpart `as_fn` in clojure-codegen/src/runtime_abi.rs; replaces the
 * former void check `cljn_check_fn`. O(1); allocates only for non-functions.
 */
Value cljn_as_fn(Value f) {
    if (obj_type(f) == T_FN) {
        return f;
    }
    if (host_var_p(f)) {
        return cljn_as_fn(host_var_value(f)); /* Var.invoke calls its value (#956) */
    }
    if (host_capability(f, CORE_INVOKE) != NIL || host_capability(f, CORE_APPLY_TO) != NIL) {
        Value reified = cljn_make_fn((Value)(intptr_t)&reified_invoke, 1, 1);
        GC_INIT(((Fn *)reified)->freev[0], f);
        return reified;
    }
    if (!lookup_callable(f)) {
        throw_not_fn(f);
    }
    Value wrapper = cljn_make_fn((Value)(intptr_t)&lookup_invoke, 1, 1);
    GC_INIT(((Fn *)wrapper)->freev[0], f);
    return wrapper;
}

/* Return a raw pointer to `argc` arguments at the shadow-stack top. */
Value cljn_argv(Value argc) {
    return (Value)&gc_stack[gc_sp - (size_t)argc];
}
/* Validate exact raw argument count; emits a Portuguese fatal diagnostic. */
void cljn_check_arity(Value argc, Value expected) {
    if ((int64_t)argc != (int64_t)expected) {
        fprintf(stderr, "erro: aridade errada (esperava %ld, recebeu %ld)\n",
                (long)expected, (long)argc);
        exit(1);
    }
}
/* Validate minimum raw argument count; emits a Portuguese fatal diagnostic. */
void cljn_check_arity_min(Value argc, Value minv) {
    if ((int64_t)argc < (int64_t)minv) {
        fprintf(stderr, "erro: aridade errada (esperava ao menos %ld, recebeu %ld)\n",
                (long)minv, (long)argc);
        exit(1);
    }
}
/* Materialize argv[nfixed..argc) as a list for a rest parameter, or nil when
 * there are no rest arguments, as on the JVM (#275). O(argc). */
Value cljn_collect_rest(Value argc, Value argv, Value nfixed) {
    Value *a = (Value *)argv;
    int64_t n = (int64_t)argc, nf = (int64_t)nfixed;
    if (n <= nf) {
        return NIL; /* no rest arguments: the JVM binds nil, not () */
    }
    Value acc = EMPTY;
    cljn_gc_push(acc);
    for (int64_t i = n - 1; i >= nf; i--) {
        acc = cljn_cons(a[i], acc);
        gc_stack[gc_sp - 1] = acc;
    }
    cljn_gc_popn(1);
    return acc;
}
static int64_t hnode_push_keys(Value node); /* fwd (spread sobre T_HSET) */
static int64_t tn_push_spread(Value node, int entries); /* fwd (spread sobre sorted) */
Value cljn_seq(Value v); /* fwd (80_core_operations.c) */
/* Push the items of `rest`, the part of an apply collection that is not a
 * chain of cons cells, and return how many were pushed. Nil and the empty
 * list push nothing; an infinite sequence throws its usual error; another
 * value is converted by `seq`, so a string, map, byte array or queue spreads
 * its items and a value that is not seqable throws the JVM's catchable
 * IllegalArgumentException (#1061). Allocates the seq.
 * GC: `rest` is held in the first pushed slot while `seq` allocates; the
 * items are then moved down over it, so only argument roots remain. */
static int64_t spread_seq_items(Value rest) {
    if (rest == NIL || rest == EMPTY) {
        return 0;
    }
    if (host_iterate_p(rest) || host_repeat_p(rest)) {
        host_infinite_sequence("apply");
    }
    int64_t base = gc_sp;
    cljn_gc_push(rest);
    Value s = cljn_seq(rest);
    gc_stack[base] = s;
    int64_t n = 0;
    for (Value c = s; obj_type(c) == T_CONS; c = ((Cons *)c)->tail) {
        cljn_gc_push(((Cons *)c)->head);
        n++;
    }
    memmove(&gc_stack[base], &gc_stack[base + 1], (size_t)n * sizeof(Value));
    gc_sp--;
    return n;
}
/* Push `coll` elements after fixed arguments and return total raw argc.
 * Vectors, object arrays, sets and cons chains spread without allocating;
 * another value spreads through `spread_seq_items`.
 * GC: the caller need not root `coll` (generated code pops its temporary
 * before the call): only the `seq` fallback allocates, and it roots what it
 * reads. Pushed elements become argument roots. */
Value cljn_spread_args(Value fixed_argc, Value coll) {
    int64_t extra = 0;
    int t = obj_type(coll);
    if (t == T_VEC || host_object_array_p(coll)) {
        PVec *v = (PVec *)(t == T_VEC ? coll : host_object_array_items(coll));
        for (int64_t i = 0; i < v->count; i++) { cljn_gc_push(pv_nth(v, i)); extra++; }
    } else if (t == T_SET) {
        Vec *v = (Vec *)coll;
        for (int64_t i = 0; i < v->len; i++) { cljn_gc_push(v->items[i]); extra++; }
    } else if (t == T_HSET) {
        extra = hnode_push_keys(((HMap *)coll)->root);
    } else if (t == T_SSET || t == T_SMAP) {
        extra = tn_push_spread(((Sorted *)coll)->root, t == T_SMAP);
    } else {
        Value c = coll;
        for (c = host_lazy_force(c); obj_type(c) == T_CONS;
             c = host_lazy_force(((Cons *)c)->tail)) {
            cljn_gc_push(((Cons *)c)->head);
            extra++;
        }
        extra += spread_seq_items(c);
    }
    return (Value)((int64_t)fixed_argc + extra);
}

CLJN_INTERNAL Value b2v(int b); /* fwd */
int cljn_equal_raw(Value a, Value b); /* fwd */
int cljn_truthy(Value v); /* fwd */
static MNode *mnode_alloc(int slots); /* fwd (HAMT) */
static Value node_get(Value node, uint32_t shift, uint32_t hash, Value key); /* fwd */
static Value node_assoc(Value node, uint32_t shift, uint32_t hash, Value key, Value val, int *added); /* fwd */
uint32_t cljn_hash(Value v); /* fwd */
static void hmap_cons_walk(Value node, int mode); /* fwd */
static Value map_entry_seq(Value coll); /* fwd (map/record entries, #316) */
static Value cljn_vec_pair(Value k, Value v); /* fwd (50_sorted_collections.c) */
static int64_t str_units_before(const Str *s, size_t end); /* fwd (95_strings.c, #322) */
static Value str_unit_at(const Str *s, int64_t index); /* fwd */
static Value str_unit_seq(Value s, int64_t skip); /* fwd */
Value cljn_sorted_dissoc(Value m, Value k); /* fwd (sorted-map) */
Value cljn_sorted_get(Value m, Value k); /* fwd */
Value cljn_sorted_contains(Value m, Value k); /* fwd */
Value cljn_contains(Value coll, Value key); /* fwd */
static Value sorted_seq(Value m, int mode); /* fwd (sorted keys/vals/entries) */
static int tn_all_in(Value node, Value other); /* fwd (igualdade de sorted-set) */
static int tn_map_subset(Value node, Value other); /* fwd (igualdade de sorted-map) */
Value cljn_vec_conj(Value vec, Value x); /* fwd */
Value cljn_vec_empty(void); /* fwd */

/*
 * Allocate a symbol whose text is `ns` + "/" + `name`, or `name` when `ns_len` is 0.
 *
 * Inputs are raw byte ranges, not Values, so they need no rooting; the caller
 * keeps their owners alive. May allocate; allocation failure is fatal.
 * ABI: counterpart of cljn_sym for qualified construction. O(ns_len + name_len).
 */
static Value sym_from_parts(const char *ns, size_t ns_len, const char *name, size_t name_len) {
    size_t len = ns_len + (ns_len > 0 ? 1 : 0) + name_len;
    Str *s = str_obj_alloc(T_SYM, len);
    if (ns_len > 0) {
        memcpy(s->data, ns, ns_len);
        s->data[ns_len] = '/';
    }
    if (name_len > 0) {
        memcpy(s->data + len - name_len, name, name_len);
    }
    return (Value)s;
}
/*
 * Allocate a symbol from `len` raw UTF-8 bytes of its `ns/name` text. O(len).
 *
 * ABI: counterpart `sym` in clojure-codegen/src/runtime_abi.rs (ptr, len).
 * GC: `p` points to static object data, so no Value input needs rooting.
 */
Value cljn_sym(const char *p, long len) { return sym_from_parts(NULL, 0, p, (size_t)len); }
/*
 * Weak keyword intern table (#478): open addressing with linear probing over the
 * live keyword objects, one per text, like the JVM's interned keywords.
 *
 * INVARIANT: every live T_KW object is in the table and no two share a text, so
 * two keywords are equal exactly when they are the same object. At least half
 * of the slots are NULL, so every probe terminates.
 * GC: entries are not roots. gc_collect calls kw_intern_sweep between mark and
 * sweep, which turns unmarked entries into tombstones before their objects die.
 */
#define KW_TOMBSTONE ((Str *)1)
#define KW_TABLE_MIN 256
/* Open-addressing keyword table with linear probing. A slot is NULL (empty),
 * KW_TOMBSTONE (removed) or a live keyword object. */
typedef struct {
    Str **slots;
    size_t cap;  /* power of two, or 0 before the first keyword */
    size_t live; /* keyword entries */
    size_t used; /* keyword entries plus tombstones */
} KwTable;
static KwTable kw_table;
static uint32_t keyword_text_hasheq(const char *p, size_t n); /* fwd (86_hasheq.c, #1112) */

/* The live keyword whose text is `p[0..len)`, or 0 when none exists. Does not
 * allocate, so it serves lookups that must not create keywords. O(len) expected. */
CLJN_INTERNAL Value kw_intern_find(const char *p, size_t len) {
    if (kw_table.cap == 0) return 0;
    uint32_t h = keyword_text_hasheq(p, len);
    size_t mask = kw_table.cap - 1;
    for (size_t i = h & mask;; i = (i + 1) & mask) {
        Str *k = kw_table.slots[i];
        if (k == NULL) return 0;
        if (k != KW_TOMBSTONE && k->h.hash == h && k->len == len && memcmp(k->data, p, len) == 0) {
            return (Value)k;
        }
    }
}
/* Put `k`, whose text is absent, in the first NULL or tombstone slot of its probe. */
static void kw_table_place(Str **slots, size_t cap, Str *k) {
    size_t mask = cap - 1;
    size_t i = k->h.hash & mask;
    while (slots[i] != NULL && slots[i] != KW_TOMBSTONE) i = (i + 1) & mask;
    slots[i] = k;
}
/* Rebuild the table at a capacity sized for the live keywords plus room to grow,
 * dropping tombstones. The capacity can shrink after keywords die. Fatal on OOM. */
static void kw_table_rebuild(void) {
    size_t cap = KW_TABLE_MIN;
    while (cap < (kw_table.live + 1) * 4) cap <<= 1;
    Str **slots = calloc(cap, sizeof(Str *));
    if (!slots) die("sem memória");
    for (size_t i = 0; i < kw_table.cap; i++) {
        Str *k = kw_table.slots[i];
        if (k != NULL && k != KW_TOMBSTONE) kw_table_place(slots, cap, k);
    }
    free(kw_table.slots);
    kw_table.slots = slots;
    kw_table.cap = cap;
    kw_table.used = kw_table.live;
}
/* Add the new keyword `k`, whose text is absent from the table. Does not collect. */
static void kw_intern_insert(Str *k) {
    if ((kw_table.used + 1) * 2 > kw_table.cap) kw_table_rebuild();
    size_t mask = kw_table.cap - 1;
    size_t i = k->h.hash & mask;
    while (kw_table.slots[i] != NULL && kw_table.slots[i] != KW_TOMBSTONE) i = (i + 1) & mask;
    if (kw_table.slots[i] == NULL) kw_table.used++;
    kw_table.slots[i] = k;
    kw_table.live++;
}
/* Tombstone the entries of keywords left unmarked by the current collection.
 * GC: called by gc_collect after marking and before gc_sweep frees them. O(cap). */
static void kw_intern_sweep(void) {
    for (size_t i = 0; i < kw_table.cap; i++) {
        Str *k = kw_table.slots[i];
        if (k != NULL && k != KW_TOMBSTONE && !heap_is_marked(&k->h)) {
            kw_table.slots[i] = KW_TOMBSTONE;
            kw_table.live--;
        }
    }
}
/*
 * Return the keyword whose text is the `len` raw UTF-8 bytes at `p`, creating
 * and interning it on first use (#478). Expected O(len).
 *
 * ABI: counterpart `kw` in clojure-codegen/src/runtime_abi.rs (ptr, len).
 * GC: may collect before copying, so `p` must be static data or text of a rooted
 * object. Ownership: text up to STR_INLINE_MAX bytes lives in the keyword, longer
 * text in a buffer that gc_sweep frees with it (#223, #479).
 */
Value cljn_kw(const char *p, long len) {
    size_t n = (size_t)len;
    Value found = kw_intern_find(p, n);
    if (found) return found;
    Str *s = str_obj_alloc(T_KW, n);
    if (n > 0) memcpy(s->data, p, n);
    s->h.hash = keyword_text_hasheq(s->data, n);
    kw_intern_insert(s);
    return (Value)s;
}

/*
 * Checked 64-bit Long arithmetic (ADR-0026 §4, #889).
 *
 * The runtime slow paths of `+ - * inc dec quot mod` compute on int64_t and
 * normalize the result through `num_long`, so a value past the fixnum range
 * becomes a box. A result past the 64-bit range throws the catchable
 * java.lang.ArithmeticException "long overflow", as the JVM does.
 */
/* Throw a catchable instance of the Throwable class named `cls`, a fully
 * qualified registered name, with the NUL-terminated JVM message `msg`, or no
 * message (nil) when `msg` is NULL.
 * GC: builds the host exception with collection disabled. Does not return. */
static void host_exception(const char *cls, const char *msg) {
    maybe_gc();
    gc_disabled++;
    HostObject *e = (HostObject *)obj_alloc(HOST_OBJECT_BYTES(HOST_SLOTS), T_HOST);
    e->cls = NIL;
    for (int i = 0; i < HOST_SLOTS; i++) {
        e->slots[i] = NIL;
    }
    GC_INIT(e->cls, cljn_sym(cls, (long)strlen(cls)));
    GC_INIT(e->slots[0], msg ? cljn_str_from(msg, (long)strlen(msg)) : NIL);
    gc_disabled--;
    cljn_throw((Value)e);
}
/* Throw the catchable java.lang.ArithmeticException with message `msg`.
 * Does not return. */
static void arith_exception(const char *msg) {
    host_exception("java.lang.ArithmeticException", msg);
}
/* Throw ArithmeticException "long overflow", the message of the JVM's
 * `Math.addExact` family. Does not return. */
static void long_overflow(void) {
    arith_exception("long overflow");
}
/* The Long `a + b`; throws "long overflow" past 64 bits. GC: may allocate. */
static Value long_add(int64_t a, int64_t b) {
    int64_t r;
    if (__builtin_add_overflow(a, b, &r)) {
        long_overflow();
    }
    return num_long(r);
}
/* The Long `a - b`; throws "long overflow" past 64 bits. GC: may allocate. */
static Value long_sub(int64_t a, int64_t b) {
    int64_t r;
    if (__builtin_sub_overflow(a, b, &r)) {
        long_overflow();
    }
    return num_long(r);
}
/* The Long `a * b`; throws "long overflow" past 64 bits. GC: may allocate. */
static Value long_mul(int64_t a, int64_t b) {
    int64_t r;
    if (__builtin_mul_overflow(a, b, &r)) {
        long_overflow();
    }
    return num_long(r);
}
/* The 64-bit value of integer `v`, a fixnum, boxed Long or Byte, for operation
 * `op`. Any other Value throws through throw_not_number: the JVM's
 * ClassCastException, NullPointerException for nil (#1062), or the catchable
 * error of a Java handle (#602). Does not allocate on success. */
static int64_t num_need_int64(Value v, const char *op) {
    v = num_unbyte(v);
    if (num_is_int64(v)) {
        return num_int64(v);
    }
    throw_not_number(v, op);
    return 0;
}
