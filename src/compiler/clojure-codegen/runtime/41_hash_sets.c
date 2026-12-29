/*
 * Hash sets: flat sets of at most MAP_ARRAY_MAX members and HAMT sets.
 *
 * A flat set is a Vec of distinct members in the JVM's iteration order
 * (#1112), so every set iterates as a PersistentHashSet; conj promotes it past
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
    if (!set_member(s, x)) GC_WRITE(s, s->items[s->len++], x);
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
    GC_INIT(hs->root, tree);
    gc_disabled--;
    return (Value)hs;
}
/* The index at which `x` joins the `n` leading members of flat set `s` in
 * iteration order: after the members it does not precede. Pure; hashes each
 * member, O(n) with n <= MAP_ARRAY_MAX. */
static int64_t flat_set_position(const Vec *s, int64_t n, Value x) {
    uint32_t kx = hamt_order_key(cljn_hash(x));
    for (int64_t i = 0; i < n; i++) {
        if (hamt_before(kx, x, hamt_order_key(cljn_hash(s->items[i])))) {
            return i;
        }
    }
    return n;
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
        ns->count = c; GC_INIT(ns->root, nr); GC_INIT(ns->meta, o->meta);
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
            GC_WRITE(cur, cur->root, nr);
            result = (Value)cur;
        } else {
            int64_t n = o->len;
            int64_t at = flat_set_position(o, n, x);
            Vec *ns = (Vec *)obj_alloc(sizeof(Vec) + (size_t)(n + 1) * sizeof(Value), T_SET);
            ns->len = n + 1;
            for (int64_t i = 0; i < at; i++) {
                GC_INIT(ns->items[i], o->items[i]);
            }
            GC_INIT(ns->items[at], x);
            for (int64_t i = at; i < n; i++) {
                GC_INIT(ns->items[i + 1], o->items[i]);
            }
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
 * allocate. ABI: counterpart `set_push` in clojure-codegen/src/runtime_abi.rs;
 * generated code fills only the set the preceding cljn_set_alloc returned, with
 * no safepoint between (collection_literals.rs gen_set), so the set is young
 * and the store needs no write barrier (GC_INIT, ADR-0035). */
void cljn_set_push(Value set, Value x) {
    Vec *s = (Vec *)set;
    GC_INIT(s->items[s->len++], x);
}

/* Compact the members of flat set `s` to the first of equal members, or
 * throw `Duplicate key: x` under `throw_repeats`. GC: the caller roots `s`,
 * as equality may realize lazy members. O(n^2) in the members. */
static void set_compact(Vec *s, int throw_repeats) {
    int64_t kept = 0;
    /* INVARIANT: s->len stays n during the scan, so the collector marks the
     * members not yet compared. */
    for (int64_t i = 0; i < s->len; i++) {
        Value x = s->items[i];
        if (!set_prefix_member(s, kept, x)) {
            GC_INIT(s->items[kept++], x); /* a member of `s` already: no barrier (flat_set_sort) */
            continue;
        }
        if (throw_repeats) {
            cljn_gc_push(x);
            throw_duplicate_key(x);
        }
    }
    for (int64_t i = kept; i < s->len; i++) {
        s->items[i] = NIL;
    }
    s->len = kept;
}
/* Sort the at most MAP_ARRAY_MAX members of flat set `s` into iteration order
 * (#1112), stably, so members of equal hash keep their order. Does not
 * allocate. O(n^2) with n <= MAP_ARRAY_MAX.
 * GC: it only permutes the members of `s`, so no store adds a reference `s`
 * lacked, and the write barrier, which records new old-to-young references,
 * has nothing to record (GC_INIT, ADR-0035). */
static void flat_set_sort(Vec *s) {
    uint32_t keys[MAP_ARRAY_MAX];
    for (int64_t i = 0; i < s->len; i++) {
        Value x = s->items[i];
        uint32_t kx = hamt_order_key(cljn_hash(x));
        int64_t j = i;
        while (j > 0 && hamt_before(kx, x, keys[j - 1])) {
            GC_INIT(s->items[j], s->items[j - 1]);
            keys[j] = keys[j - 1];
            j--;
        }
        GC_INIT(s->items[j], x);
        keys[j] = kx;
    }
}
/*
 * Finish flat set `set`, filled by cljn_set_push, under the UNIQUE_* raw
 * `flags`. Unless UNIQUE_DISTINCT, equal members keep the first, as
 * `hash-set` does, or throw `Duplicate key: x` under UNIQUE_THROW, as a JVM
 * set literal does (#1082). Returns `set`, compacted and sorted in place into
 * the JVM's iteration order, or a new hash set past MAP_ARRAY_MAX members
 * (#1112).
 * GC: roots `set` while equality realizes lazy members. ABI: counterpart
 * `set_unique` in clojure-codegen/src/runtime_abi.rs. O(n^2) in the members.
 */
Value cljn_set_unique(Value set, Value flags) {
    Vec *s = (Vec *)set; /* the collector does not move objects */
    cljn_gc_push(set);
    if (!(flags & UNIQUE_DISTINCT)) {
        set_compact(s, (flags & UNIQUE_THROW) != 0);
    }
    Value result = set;
    if (s->len > MAP_ARRAY_MAX) {
        result = set_promote(set);
    } else {
        flat_set_sort(s);
    }
    cljn_gc_popn(1);
    return result;
}
