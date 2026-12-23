/*
 * Hash sets: flat sets of at most MAP_ARRAY_MAX members and HAMT sets.
 *
 * A flat set is a Vec of distinct members; conj promotes it past
 * MAP_ARRAY_MAX members to a T_HSET whose HAMT (40_hash_collections.c)
 * stores each member as key and value. Construction fills flat storage and
 * finishes it with cljn_set_unique.
 *
 * GC: callers root input Values; promotion builds its nodes in a bounded
 * no-GC region.
 */
/* Allocate flat set storage with raw capacity `n`; construction-only. */
Value cljn_set_alloc(Value n) {
    int64_t k = (int64_t)n;
    Vec *s = (Vec *)obj_alloc(sizeof(Vec) + (size_t)k * sizeof(Value), T_SET);
    s->len = 0;
    for (int64_t i = 0; i < k; i++) s->items[i] = NIL;
    return (Value)s;
}
/* Whether flat set `s` holds an element equal to `x`. O(n); does not allocate. */
static int set_member(Vec *s, Value x) {
    for (int64_t i = 0; i < s->len; i++) if (cljn_equal_raw(s->items[i], x)) return 1;
    return 0;
}
/* Add `x` to construction-time flat set storage; does not allocate. */
void cljn_set_add(Value set, Value x) { /* construção */
    Vec *s = (Vec *)set;
    if (!set_member(s, x)) s->items[s->len++] = x;
}
/* Add `x` to the HAMT `root` of a hash set of `count` elements, stored as both
 * key and value; returns the new root and sets `*out_count`. */
static Value hset_node_assoc(Value root, int64_t count, Value x, int64_t *out_count) {
    int added;
    Value nr = node_assoc(root, 0, cljn_hash(x), x, x, &added);
    *out_count = count + added;
    return nr;
}
/*
 * A hash set with the members of flat set `set` and no metadata: the promotion
 * that conj applies past MAP_ARRAY_MAX members, and with-meta on a flat set,
 * which has no metadata slot (#1101). GC: the caller roots `set`; the nodes are
 * built in a no-GC region, so the partial tree needs no roots. O(n).
 */
static Value set_promote(Value set) {
    maybe_gc();
    gc_disabled++;
    const Vec *o = (const Vec *)set;
    MNode *root = mnode_alloc(0);
    root->bitmap = 0;
    Value tree = (Value)root;
    int64_t count = 0;
    for (int64_t i = 0; i < o->len; i++) {
        tree = hset_node_assoc(tree, count, o->items[i], &count);
    }
    HMap *hs = hmap_obj(T_HSET);
    hs->count = count;
    hs->root = tree;
    gc_disabled--;
    return (Value)hs;
}
/* Return a persistent set containing `x`, promoting to HAMT as needed. A hash
 * set keeps its metadata (#1101); a flat set has none. */
Value cljn_set_conj(Value set, Value x) {
    maybe_gc();
    gc_disabled++;
    Value result;
    if (obj_type(set) == T_HSET) {
        HMap *o = (HMap *)set;
        int64_t c;
        Value nr = hset_node_assoc(o->root, o->count, x, &c);
        HMap *ns = hmap_obj(T_HSET);
        ns->count = c; ns->root = nr; ns->meta = o->meta;
        result = (Value)ns;
    } else {
        Vec *o = (Vec *)set;
        if (set_member(o, x)) {
            result = set;
        } else if (o->len + 1 > MAP_ARRAY_MAX) {
            /* Promote flat set to HAMT set, storing value == key. */
            HMap *cur = (HMap *)set_promote(set);
            int64_t c;
            Value nr = hset_node_assoc(cur->root, cur->count, x, &c);
            cur->count = c;
            cur->root = nr;
            result = (Value)cur;
        } else {
            int64_t n = o->len;
            Vec *ns = (Vec *)obj_alloc(sizeof(Vec) + (size_t)(n + 1) * sizeof(Value), T_SET);
            ns->len = n + 1;
            for (int64_t i = 0; i < n; i++) ns->items[i] = o->items[i];
            ns->items[n] = x;
            result = (Value)ns;
        }
    }
    gc_disabled--;
    return result;
}
/* Return tagged boolean membership. Expected O(1), worst-case O(n) collisions. */
Value cljn_set_contains(Value set, Value x) {
    if (obj_type(set) == T_HSET) return b2v(node_get(((HMap *)set)->root, 0, cljn_hash(x), x) != MNOTFOUND);
    return b2v(set_member((Vec *)set, x));
}

/* Whether one of the `n` leading members of flat set `s` equals `x`.
 * GC: equality may realize lazy members; the caller roots `s`. O(n). */
static int set_prefix_member(Vec *s, int64_t n, Value x) {
    for (int64_t i = 0; i < n; i++) {
        if (cljn_equal_raw(s->items[i], x)) {
            return 1;
        }
    }
    return 0;
}

/* Append `x` to construction-time flat set storage without checking
 * membership; cljn_set_unique then removes or rejects repeats. Does not
 * allocate. ABI: counterpart `set_push` in clojure-codegen/src/runtime_abi.rs. */
void cljn_set_push(Value set, Value x) {
    Vec *s = (Vec *)set;
    s->items[s->len++] = x;
}

/*
 * Make the members of flat set `set`, filled by cljn_set_push, distinct
 * (#1082). A nonzero raw `literal` throws `Duplicate key: x` at the first
 * repeated member, as a JVM set literal does; zero keeps the first of equal
 * members, as `hash-set` does. Compacts in place and returns `set`.
 * GC: roots `set` while equality realizes lazy members. ABI: counterpart
 * `set_unique` in clojure-codegen/src/runtime_abi.rs. O(n^2) in the members.
 */
Value cljn_set_unique(Value set, Value literal) {
    Vec *s = (Vec *)set; /* the collector does not move objects */
    cljn_gc_push(set);
    int64_t kept = 0;
    /* INVARIANT: s->len stays n during the scan, so the collector marks the
     * members not yet compared. */
    for (int64_t i = 0; i < s->len; i++) {
        Value x = s->items[i];
        if (!set_prefix_member(s, kept, x)) {
            s->items[kept++] = x;
            continue;
        }
        if (literal != 0) {
            cljn_gc_push(x);
            throw_duplicate_key(x);
        }
    }
    for (int64_t i = kept; i < s->len; i++) {
        s->items[i] = NIL;
    }
    s->len = kept;
    cljn_gc_popn(1);
    return set;
}
