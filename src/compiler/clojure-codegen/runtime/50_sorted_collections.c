/*
 * Persistent sorted maps and sets implemented as LLRB trees.
 *
 * Natural order follows clojure.lang.Util.compare. Nil sorts first.
 * Rationals and BigDecimals compare exactly and a pair with a double compares
 * as doubles, with NaN equal to every number. Strings compare UTF-16 units,
 * keywords and symbols compare by namespace and then name, and vectors
 * compare by length and then by element. Incompatible operands throw the
 * JVM's ClassCastException (#1333). A collection built by `sorted-map-by` or
 * `sorted-set-by` (#1103) orders, finds and removes keys through its own
 * comparator instead, and every copy keeps it. Updates path-copy and
 * rebalance O(log n) nodes.
 */
/* UTF-16 units of the UTF-8 bytes `s[0..n)`: one per code point and one more
 * for each supplementary code point (a 4-byte sequence). Pure; O(n). */
static size_t cmp_utf16_units(const char *s, size_t n) {
    size_t units = 0;
    for (size_t i = 0; i < n; i++) {
        uint8_t c = (uint8_t)s[i];
        units += (size_t)((c & 0xC0) != 0x80) + (size_t)((c & 0xF8) == 0xF0);
    }
    return units;
}
/* The UTF-16 units of the code point that starts at `s` (`avail` bytes):
 * `*first`, and `*second` for a surrogate pair, else 0. Pure. */
static void cmp_utf16_pair(const char *s, size_t avail, int32_t *first, int32_t *second) {
    int n;
    uint32_t cp = utf8_decode(s, (int64_t)avail, &n);
    *second = 0;
    if (cp < 0x10000) {
        *first = (int32_t)cp;
        return;
    }
    cp -= 0x10000;
    *first = (int32_t)(0xD800 + (cp >> 10));
    *second = (int32_t)(0xDC00 + (cp & 0x3FF));
}
/*
 * `String.compareTo` of UTF-8 texts `a` and `b` (#1243): the difference of
 * the first unequal UTF-16 units, else the difference of the lengths in units.
 *
 * Equal leading bytes are equal leading units, so only the code points at the
 * first unequal byte are decoded; the order is the JVM's also where UTF-8
 * byte order differs (U+FFFF sorts after U+1F600). Pure; O(la + lb).
 */
static int cmp_text(const char *a, size_t la, const char *b, size_t lb) {
    size_t n = la < lb ? la : lb;
    size_t p = 0;
    while (p < n && a[p] == b[p]) {
        p++;
    }
    if (p == n) {
        return (int)cmp_utf16_units(a + p, la - p) - (int)cmp_utf16_units(b + p, lb - p);
    }
    while (p > 0 && ((uint8_t)a[p] & 0xC0) == 0x80) {
        p--; /* back to the lead byte of the code point both texts differ in */
    }
    int32_t a1, a2, b1, b2;
    cmp_utf16_pair(a + p, la - p, &a1, &a2);
    cmp_utf16_pair(b + p, lb - p, &b1, &b2);
    return a1 != b1 ? a1 - b1 : a2 - b2;
}
/* `Symbol.compareTo`, which `Keyword.compareTo` uses (#1243): a name without
 * a namespace first, then the namespaces and the names as texts. Pure. */
static int cmp_named(const Str *a, const Str *b) {
    size_t sa = named_slash(a);
    size_t sb = named_slash(b);
    int has_a = sa < a->len;
    int has_b = sb < b->len;
    if (has_a != has_b) {
        return has_a ? 1 : -1;
    }
    int c = has_a ? cmp_text(a->data, sa, b->data, sb) : 0;
    if (c != 0) {
        return c;
    }
    size_t na = has_a ? sa + 1 : 0;
    size_t nb = has_b ? sb + 1 : 0;
    return cmp_text(a->data + na, a->len - na, b->data + nb, b->len - nb);
}
typedef enum {
    CMP_NUMBER, CMP_STRING, CMP_KEYWORD, CMP_SYMBOL, CMP_VECTOR, CMP_CHAR,
    CMP_BOOL, CMP_JAVA, CMP_OTHER
} CompareClass;

/* Natural comparison category. Does not allocate. */
static CompareClass compare_class(Value v) {
    if (num_is_exact(v) || obj_type(v) == T_FLOAT) {
        return CMP_NUMBER;
    }
    if (IS_CHAR(v)) return CMP_CHAR;
    if (v == TRUEV || v == FALSEV) return CMP_BOOL;
    switch (obj_type(v)) {
        case T_STR: return CMP_STRING;
        case T_KW: return CMP_KEYWORD;
        case T_SYM: return CMP_SYMBOL;
        case T_VEC: return CMP_VECTOR;
        case T_JAVA: return CMP_JAVA;
        default: return CMP_OTHER;
    }
}
static int compare_raw(Value a, Value b); /* fwd: vectors compare element-wise */
/* The double value of number `v`, an exact number or a boxed double. Pure. */
static double compare_double_of(Value v) {
    return obj_type(v) == T_FLOAT ? ((Float *)v)->d : exact_to_double(v);
}
/* -1, 0 or 1 for numbers `a` and `b` compared as doubles; a NaN compares equal,
 * as clojure.lang.Numbers.compare (#911). Pure. */
static int compare_doubles(Value a, Value b) {
    double x = compare_double_of(a);
    double y = compare_double_of(b);
    return (x > y) - (x < y);
}
/*
 * Order two persistent vectors as the JVM `APersistentVector.compareTo` does.
 *
 * The shorter vector precedes; equal lengths compare element by element. Does
 * not allocate. O(n) element comparisons, recursive for nested vectors.
 */
static int compare_vectors(PVec *a, PVec *b) {
    if (a->count != b->count) {
        return a->count < b->count ? -1 : 1;
    }
    for (int64_t i = 0; i < a->count; i++) {
        int c = compare_raw(pv_nth(a, i), pv_nth(b, i));
        if (c != 0) {
            return c;
        }
    }
    return 0;
}
/* Throw the cast used by the left operand's JVM compareTo implementation.
 * GC: die_cast roots the rejected operand. Does not return. */
static __attribute__((cold)) _Noreturn void compare_type_error(CompareClass class, Value a, Value b) {
    const char *fatal = "compare: valores incompatíveis";
    switch (class) {
        case CMP_NUMBER: die_cast("java.lang.Number", NULL, b, fatal);
        case CMP_STRING: die_cast("java.lang.String", NULL, b, fatal);
        case CMP_KEYWORD: die_cast("clojure.lang.Keyword", NULL, b, fatal);
        case CMP_SYMBOL: die_cast("clojure.lang.Symbol", NULL, b, fatal);
        case CMP_VECTOR: die_cast("clojure.lang.IPersistentVector", NULL, b, fatal);
        case CMP_CHAR: die_cast("java.lang.Character", NULL, b, fatal);
        case CMP_BOOL: die_cast("java.lang.Boolean", NULL, b, fatal);
        default: die_cast("java.lang.Comparable", NULL, a, fatal);
    }
}

/* Three-way natural comparison shared by compare and sorted collections.
 * Compatible native operands need no allocation except for exact arithmetic.
 * GC: callers keep both values reachable across calls and exceptions. */
static int compare_raw(Value a, Value b) {
    if (a == b) return 0;
    if (a == NIL || b == NIL) return (b == NIL) - (a == NIL);
    Value x = num_unbyte(a);
    Value y = num_unbyte(b);
    if (num_is_exact(x) && num_is_exact(y)) return exact_compare(x, y);
    CompareClass ca = compare_class(x);
    CompareClass cb = compare_class(y);
    if (ca == CMP_JAVA || cb == CMP_JAVA) {
        return (int)jvm_hooks.relate(JAVA_COMPARE, x, y);
    }
    if (ca != cb) compare_type_error(ca, a, b);
    switch (ca) {
        case CMP_NUMBER: return compare_doubles(x, y);
        case CMP_STRING: return cmp_text(((Str *)a)->data, ((Str *)a)->len,
                                         ((Str *)b)->data, ((Str *)b)->len);
        case CMP_KEYWORD: case CMP_SYMBOL: return cmp_named((Str *)a, (Str *)b);
        case CMP_VECTOR: return compare_vectors((PVec *)a, (PVec *)b);
        case CMP_CHAR: return (int)CHAR_CP(a) - (int)CHAR_CP(b);
        case CMP_BOOL: return a == TRUEV ? 1 : -1;
        default: compare_type_error(ca, a, b);
    }
}

/* Return the tagged comparison result. Throws ClassCastException for
 * incomparable values. GC: caller roots both operands. */
Value cljn_compare(Value a, Value b) { return MK_FIX(compare_raw(a, b)); }

/* The plain vector `[a b]`, built in a no-GC region so `a` and `b` need no
 * roots while it is allocated. */
static Value vec_two(Value a, Value b) {
    gc_disabled++;
    Value e = cljn_vec_empty();
    e = cljn_vec_conj(e, a);
    e = cljn_vec_conj(e, b);
    gc_disabled--;
    return e;
}
/* The map entry `[k v]` that maps produce, a vector marked with
 * VEC_ENTRY_FLAG (#1116). GC: as vec_two; `k` and `v` need no roots. */
static Value map_entry_new(Value k, Value v) {
    Value e = vec_two(k, v);
    ((Obj *)e)->hash = VEC_ENTRY_FLAG;
    return e;
}
/* Build a two-element map-entry vector inside an existing no-GC context. */
static Value cljn_vec_pair(Value k, Value v) {
    return map_entry_new(k, v);
}
/*
 * `(__cljn-map-entry k v)`: the map entry `[k v]`, a clojure.lang.MapEntry
 * for `class`, `map-entry?`, `instance?` and protocol dispatch (#1116), as
 * `find` and `(MapEntry. k v)` return. Allocates the vector; may collect
 * first. GC: the caller roots `k` and `v`.
 * ABI: counterpart `map_entry` in clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_map_entry(Value k, Value v) {
    maybe_gc();
    return map_entry_new(k, v);
}
/* Whether `v` is a map entry, a vector marked by map_entry_new. Pure. */
static int map_entry_p(Value v) {
    return obj_type(v) == T_VEC && ((const Obj *)v)->hash == VEC_ENTRY_FLAG;
}

/* Whether `n` is a red node; NIL leaves are black. */
static int tn_red(Value n) { return n != NIL && ((TNode *)n)->red; }
/* Allocate a tree node. GC: a safepoint unless the caller's no-GC region is
 * active. */
static TNode *tn_alloc(Value key, Value val, Value left, Value right, int red) {
    TNode *n = (TNode *)obj_alloc(sizeof(TNode), T_TNODE);
    n->key = key; n->val = val; n->left = left; n->right = right; n->red = red;
    return n;
}
/* Copy node `o` with new children, keeping its key, value and color. */
static TNode *tn_copy(TNode *o, Value left, Value right) {
    return tn_alloc(o->key, o->val, left, right, o->red);
}
/* LLRB rotations and color flip require the caller's no-GC region. */
static Value tn_rot_left(TNode *h) {
    TNode *x = (TNode *)h->right;
    TNode *nh = tn_alloc(h->key, h->val, h->left, x->left, 1);
    return (Value)tn_alloc(x->key, x->val, (Value)nh, x->right, h->red);
}
/* Right rotation of `h` as a new subtree; the mirror of tn_rot_left. */
static Value tn_rot_right(TNode *h) {
    TNode *x = (TNode *)h->left;
    TNode *nh = tn_alloc(h->key, h->val, x->right, h->right, 1);
    return (Value)tn_alloc(x->key, x->val, x->left, (Value)nh, h->red);
}
/* Color flip: new copies of `h` and both children with inverted colors. */
static Value tn_flip(TNode *h) {
    TNode *l = (TNode *)h->left, *r = (TNode *)h->right;
    TNode *nl = tn_alloc(l->key, l->val, l->left, l->right, !l->red);
    TNode *nr = tn_alloc(r->key, r->val, r->left, r->right, !r->red);
    return (Value)tn_alloc(h->key, h->val, (Value)nl, (Value)nr, !h->red);
}
/* Restore the left-leaning red-black invariants at `hv` after an insertion:
 * rotate a right-leaning red link left, rotate two consecutive left reds right,
 * then flip a node whose children are both red. */
static Value tn_fixup(Value hv) {
    TNode *h = (TNode *)hv;
    if (tn_red(h->right) && !tn_red(h->left)) { hv = tn_rot_left(h); h = (TNode *)hv; }
    if (tn_red(h->left) && tn_red(((TNode *)h->left)->left)) { hv = tn_rot_right(h); h = (TNode *)hv; }
    if (tn_red(h->left) && tn_red(h->right)) { hv = tn_flip(h); }
    return hv;
}
CLJN_INTERNAL Value call_fn2(Value f, Value a, Value b); /* fwd (100_exceptions.c) */
/*
 * Order of `a` and `b` under comparator `cmp` (#1103): compare_raw when `cmp` is
 * NIL; otherwise its result, as clojure.lang.AFunction.compare reads it. A true
 * result means a < b; false or nil asks `(cmp b a)`, true meaning a > b and
 * anything else equality; a number gives its sign. GC: the caller keeps `cmp`,
 * `a` and `b` reachable; a comparator runs Clojure code, which may allocate,
 * collect and throw.
 */
static int sorted_cmp(Value cmp, Value a, Value b) {
    if (cmp == NIL) {
        return compare_raw(a, b);
    }
    Value r = call_fn2(cmp, a, b);
    if (r == TRUEV) {
        return -1;
    }
    if (r == FALSEV || r == NIL) {
        return cljn_truthy(call_fn2(cmp, b, a)) ? 1 : 0;
    }
    if (IS_FIX(r)) {
        return FIX(r) < 0 ? -1 : (FIX(r) > 0 ? 1 : 0);
    }
    return compare_raw(r, MK_FIX(0));
}
/* Insert or update (key, value) under comparator `cmp`, returning a rebalanced
 * copied subtree. GC: runs in the caller's no-GC region. */
static Value tn_insert(Value hv, Value cmp, Value key, Value val, int *added) {
    if (hv == NIL) { *added = 1; return (Value)tn_alloc(key, val, NIL, NIL, 1); }
    TNode *h = (TNode *)hv;
    int c = sorted_cmp(cmp, key, h->key);
    if (c == 0) hv = (Value)tn_copy(h, h->left, h->right), ((TNode *)hv)->val = val;
    else if (c < 0) hv = (Value)tn_copy(h, tn_insert(h->left, cmp, key, val, added), h->right);
    else hv = (Value)tn_copy(h, h->left, tn_insert(h->right, cmp, key, val, added));
    return tn_fixup(hv);
}
/* Value stored under `key` in the tree `hv` ordered by `cmp`, or MNOTFOUND.
 * O(log n) comparisons; allocates only through a comparator. GC: the caller
 * roots the collection that holds `hv`; the collector does not move nodes.
 * Keep one traversal for get and contains instead of duplicating it at each call. */
static __attribute__((noinline)) Value tn_get(Value hv, Value cmp, Value key) {
    while (hv != NIL) {
        TNode *h = (TNode *)hv;
        int c = sorted_cmp(cmp, key, h->key);
        if (c == 0) return h->val;
        hv = c < 0 ? h->left : h->right;
    }
    return MNOTFOUND;
}
/*
 * Traverse descending while prepending onto the rooted accumulator at gc_sp - 1,
 * yielding an ascending final list of keys (mode 0), values (1) or entries (2).
 * GC: a fresh `[k v]` entry is rooted while its cell is allocated (#316).
 */
static void tn_walk_desc(Value hv, int mode) {
    if (hv == NIL) return;
    TNode *h = (TNode *)hv;
    tn_walk_desc(h->right, mode);
    Value item;
    if (mode == 0) item = h->key;
    else if (mode == 1) item = h->val;
    else item = cljn_vec_pair(h->key, h->val);
    cljn_gc_push(item);
    Value acc = cljn_cons(item, gc_stack[gc_sp - 2]);
    cljn_gc_popn(1);
    gc_stack[gc_sp - 1] = acc;
    tn_walk_desc(h->left, mode);
}

/* Allocate a sorted collection of type T_SMAP or T_SSET without metadata
 * (#962); the caller fills `count` and `root`. May collect. */
static Sorted *sorted_obj(int type) {
    Sorted *s = (Sorted *)obj_alloc(sizeof(Sorted), type);
    s->meta = NIL;
    s->cmp = NIL;
    return s;
}
/* Allocate an empty sorted collection of type T_SMAP or T_SSET. */
static Value sorted_alloc(int type) {
    Sorted *s = sorted_obj(type);
    s->count = 0; s->root = NIL;
    return (Value)s;
}
/* Allocate an empty persistent sorted map. O(1). */
Value cljn_sorted_map_empty(void) { return sorted_alloc(T_SMAP); }
/* Allocate an empty persistent sorted set. O(1). */
Value cljn_sorted_set_empty(void) { return sorted_alloc(T_SSET); }
/*
 * `sorted-map-by` / `sorted-set-by` (#1103): an empty sorted map (`kind` the
 * fixnum 0) or set (1) ordered by comparator `cmp`, a function of two
 * arguments, or naturally when `cmp` is NIL. When `kind` is a sorted map or
 * set, the result is an empty collection of its type and comparator, for
 * `empty`, and `cmp` is ignored. GC: the caller roots `kind` and `cmp`.
 * Allocates one object. Fatal for another `kind`. O(1). ABI: sorted_empty_by.
 */
Value cljn_sorted_empty_by(Value kind, Value cmp) {
    int type = obj_type(kind);
    if (type == T_SMAP || type == T_SSET) {
        cmp = ((Sorted *)kind)->cmp;
    } else if (kind == MK_FIX(0) || kind == MK_FIX(1)) {
        type = kind == MK_FIX(0) ? T_SMAP : T_SSET;
    } else {
        die("sorted-by: tipo de coleção ordenada inválido");
    }
    Sorted *s = (Sorted *)sorted_alloc(type);
    s->cmp = cmp;
    return (Value)s;
}

/*
 * `__cljn-sorted-comparator` (#1132): the comparator function of sorted map or
 * set `coll`, or NIL for one in natural order and for any other Value, which
 * `.comparator` reports as an unsupported receiver. Accepts any Value; does
 * not allocate or throw. O(1). ABI: sorted_comparator.
 */
Value cljn_sorted_comparator(Value coll) {
    int type = obj_type(coll);
    if (type != T_SMAP && type != T_SSET) {
        return NIL;
    }
    return ((Sorted *)coll)->cmp;
}

/* Associate a key/value pair and return a persistent sorted collection. O(log n). */
Value cljn_sorted_assoc(Value m, Value k, Value v) {
    maybe_gc();
    gc_disabled++;
    Sorted *o = (Sorted *)m;
    int added = 0;
    Value nr = tn_insert(o->root, o->cmp, k, v, &added);
    /* INVARIANT: an LLRB root is black. */
    if (nr != NIL) ((TNode *)nr)->red = 0;
    Sorted *ns = sorted_obj(obj_type(m));
    ns->count = o->count + added; ns->root = nr; ns->cmp = o->cmp;
    gc_disabled--;
    return map_keep_meta(m, (Value)ns);
}
/* Add `x` to a sorted set by storing x as both key and value. O(log n). */
Value cljn_sorted_set_conj(Value s, Value x) { return cljn_sorted_assoc(s, x, x); }
/* Return the value for `k`, or NIL when absent. O(log n), no allocation. */
Value cljn_sorted_get(Value m, Value k) {
    Value r = tn_get(((Sorted *)m)->root, ((Sorted *)m)->cmp, k);
    return r == MNOTFOUND ? NIL : r;
}
/* Return tagged boolean key membership. O(log n), no allocation. */
Value cljn_sorted_contains(Value m, Value k) {
    return b2v(tn_get(((Sorted *)m)->root, ((Sorted *)m)->cmp, k) != MNOTFOUND);
}
/* Return the least set item or [key value] map entry. O(log n). */
Value cljn_sorted_first(Value m) {
    Value hv = ((Sorted *)m)->root;
    if (hv == NIL) return NIL;
    TNode *h = (TNode *)hv;
    while (h->left != NIL) h = (TNode *)h->left;
    if (obj_type(m) == T_SSET) return h->key;
    return cljn_vec_pair(h->key, h->val);
}
/* Materialize ascending keys, values, or entries into a rooted list. */
static Value sorted_seq(Value m, int mode) {
    cljn_gc_push(EMPTY);
    tn_walk_desc(((Sorted *)m)->root, mode);
    Value r = gc_stack[gc_sp - 1];
    cljn_gc_popn(1);
    return r;
}
/* ABI: const flags of __cljn-sorted-range, as passed by compiled core. */
enum SortedRangeFlags {
    RANGE_LOW = 1,
    RANGE_HIGH = 2,
    RANGE_LOW_OPEN = 4,
    RANGE_HIGH_OPEN = 8,
    RANGE_DESCENDING = 16,
    RANGE_REQUIRE_START = 32
};

typedef struct {
    Value cmp;
    Value low;
    Value high;
    int entries;
} SortedRange;

/* Prepend the item of a rooted tree node onto the rooted accumulator.
 * GC: root a freshly allocated map entry while allocating its cons cell. */
static void sorted_range_prepend(const TNode *node, int entries) {
    Value item = entries ? cljn_vec_pair(node->key, node->val) : node->key;
    cljn_gc_push(item);
    Value acc = cljn_cons(item, gc_stack[gc_sp - 2]);
    cljn_gc_popn(1);
    gc_stack[gc_sp - 1] = acc;
}

/* Collect a subtree in reverse traversal order because the accumulator is
 * built by prepending. Each bound is checked only on its search frontier.
 * GC: the caller roots the original tree and bounds, including across Lisp
 * comparator calls. The accumulator is the top root at each entry. */
static void sorted_range_collect(Value root, const SortedRange *range, unsigned flags) {
    if (root == NIL) return;
    const TNode *node = (const TNode *)root;
    int low = flags & RANGE_LOW ? sorted_cmp(range->cmp, node->key, range->low) : 1;
    if (low < 0) {
        sorted_range_collect(node->right, range, flags);
        return;
    }
    int high = flags & RANGE_HIGH ? sorted_cmp(range->cmp, node->key, range->high) : -1;
    if (high > 0) {
        sorted_range_collect(node->left, range, flags);
        return;
    }
    int descending = flags & RANGE_DESCENDING;
    Value left = low != 0 ? node->left : NIL;
    Value right = high != 0 ? node->right : NIL;
    sorted_range_collect(descending ? left : right, range,
                         flags & ~(descending ? RANGE_HIGH : RANGE_LOW));
    if ((low != 0 || !(flags & RANGE_LOW_OPEN)) &&
        (high != 0 || !(flags & RANGE_HIGH_OPEN))) {
        sorted_range_prepend(node, range->entries);
    }
    sorted_range_collect(descending ? right : left, range,
                         flags & ~(descending ? RANGE_LOW : RANGE_HIGH));
}

/* Whether the inclusive starting bound has any candidate in the tree.
 * Comparing the opposite extreme avoids enumerating a suffix just to
 * distinguish nil from the empty result of a subsequent range filter.
 * GC: the input tree and the bounds remain rooted across the comparator. */
static int sorted_range_has_start(Value root, const SortedRange *range, unsigned flags) {
    if (root == NIL) return 0;
    int descending = flags & RANGE_DESCENDING;
    const TNode *node = (const TNode *)root;
    Value next = descending ? node->left : node->right;
    while (next != NIL) {
        node = (const TNode *)next;
        next = descending ? node->left : node->right;
    }
    if (descending) return sorted_cmp(range->cmp, node->key, range->high) <= 0;
    return sorted_cmp(range->cmp, node->key, range->low) >= 0;
}

/* Materialize sorted keys or entries between the selected bounds, in the
 * requested order, returning an empty list for an empty range. REQUIRE_START
 * returns nil if no candidate reaches the inclusive start in that direction.
 * The flags distinguish absent bounds from nil keys. O(log n + k) visited nodes.
 * GC: may allocate or invoke the comparator, which can throw. The caller
 * roots `coll`, `low` and `high`. ABI: sorted_range. */
Value cljn_sorted_range(Value coll, Value low, Value high, Value flags) {
    int type = obj_type(coll);
    if (type != T_SMAP && type != T_SSET) {
        die("sorted-range: coleção ordenada inválida");
    }
    const Sorted *sorted = (const Sorted *)coll;
    SortedRange range = {sorted->cmp, low, high, type == T_SMAP};
    cljn_gc_push(EMPTY);
    unsigned bounds = (unsigned)FIX(flags);
    sorted_range_collect(sorted->root, &range, bounds);
    Value result = gc_stack[gc_sp - 1];
    cljn_gc_popn(1);
    if (result == EMPTY && (bounds & RANGE_REQUIRE_START) &&
        !sorted_range_has_start(sorted->root, &range, bounds)) {
        return NIL;
    }
    return result;
}

/* Test whether every tree key belongs to another set representation. */
static int tn_all_in(Value node, Value other) {
    if (node == NIL) return 1;
    TNode *h = (TNode *)node;
    if (!tn_all_in(h->left, other)) return 0;
    if (!cljn_truthy(cljn_contains(other, h->key))) return 0;
    return tn_all_in(h->right, other);
}
/* Test whether every tree entry is present and equal in another map. */
static int tn_map_subset(Value node, Value other) {
    if (node == NIL) return 1;
    TNode *h = (TNode *)node;
    if (!tn_map_subset(h->left, other)) return 0;
    if (!cljn_truthy(cljn_map_contains(other, h->key)) ||
        !cljn_equal_raw(h->val, cljn_map_get(other, h->key))) return 0;
    return tn_map_subset(h->right, other);
}
/* Push ascending set items or map-entry vectors for apply/spread. */
static int64_t tn_push_spread(Value node, int entries) {
    if (node == NIL) return 0;
    TNode *h = (TNode *)node;
    int64_t n = tn_push_spread(h->left, entries);
    Value item = entries ? cljn_vec_pair(h->key, h->val) : h->key;
    cljn_gc_push(item);
    n++;
    n += tn_push_spread(h->right, entries);
    return n;
}
/* Rebuild by reinserting every entry except `skip`, avoiding LLRB deletion;
 * `cmp` decides which key is `skip`, as it decided where keys went. */
static void tn_reassoc_walk(Value node, Value cmp, Value skip) {
    if (node == NIL) return;
    TNode *h = (TNode *)node;
    tn_reassoc_walk(h->left, cmp, skip);
    if (sorted_cmp(cmp, h->key, skip) != 0) {
        Value a = cljn_sorted_assoc(gc_stack[gc_sp - 1], h->key, h->val);
        gc_stack[gc_sp - 1] = a;
    }
    tn_reassoc_walk(h->right, cmp, skip);
}
/* Remove key `k` by rebuilding the map; missing keys return `m`. O(n log n). */
Value cljn_sorted_dissoc(Value m, Value k) {
    Sorted *o = (Sorted *)m;
    if (tn_get(o->root, o->cmp, k) == MNOTFOUND) return m;
    maybe_gc();
    Value acc = cljn_sorted_empty_by(m, NIL);
    cljn_gc_push(acc);
    tn_reassoc_walk(o->root, o->cmp, k);
    Value r = gc_stack[gc_sp - 1];
    cljn_gc_popn(1);
    return map_keep_meta(m, r);
}
