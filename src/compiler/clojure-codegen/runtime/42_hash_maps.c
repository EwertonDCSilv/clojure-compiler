/*
 * Hash maps: insertion-ordered array maps and HAMT maps.
 *
 * An array map holds at most MAP_ARRAY_MAX pairs in insertion order and
 * promotes past it to a T_HMAP over the HAMT of 40_hash_collections.c.
 * Lookup, association, removal, `keys`, `vals` and entry seqs serve both
 * representations and keep a map's metadata (#962).
 *
 * GC: callers root input Values; multi-allocation updates use bounded no-GC
 * regions or keep the current accumulator at the shadow-stack top.
 */
/* Allocate an array map of `n` pairs without metadata (#962); the caller fills
 * `kv` before the next allocation. May collect. */
static Map *map_obj(int64_t n) {
    Map *m = (Map *)obj_alloc(sizeof(Map) + (size_t)(2 * n) * sizeof(Value), T_MAP);
    m->n = n;
    m->meta = NIL;
    return m;
}
/*
 * The entries of map or record `coll` as a fresh list of `[k v]` vectors, in the
 * order `keys` uses, or EMPTY (issue #316).
 * GC: `coll` must be rooted by the caller. Allocates n vectors and n cells. O(n).
 */
static Value map_entry_seq(Value coll) {
    Value map = obj_type(coll) == T_RECORD ? ((Record *)coll)->map : coll;
    if (obj_type(map) == T_SMAP) {
        return sorted_seq(map, 2);
    }
    cljn_gc_push(EMPTY);
    if (obj_type(map) == T_HMAP) {
        hmap_cons_walk(((HMap *)map)->root, 2);
    } else {
        Map *m = (Map *)map;
        for (int64_t i = m->n - 1; i >= 0; i--) {
            hmap_cons_item(m->kv[2 * i], m->kv[2 * i + 1], 2);
        }
    }
    Value seq = gc_stack[gc_sp - 1];
    cljn_gc_popn(1);
    return seq;
}

/* Allocate a flat map with raw pair count `n`; fields are filled separately. */
Value cljn_map_alloc(Value n) {
    int64_t k = (int64_t)n;
    Map *m = map_obj(k);
    for (int64_t i = 0; i < 2 * k; i++) m->kv[i] = NIL;
    return (Value)m;
}
/* Set construction-time pair `i`; does not allocate or validate bounds. */
void cljn_map_set(Value map, Value i, Value k, Value v) {
    Map *m = (Map *)map;
    int64_t idx = (int64_t)i;
    m->kv[2 * idx] = k;
    m->kv[2 * idx + 1] = v;
}

/* Index of the first of the `n` leading pairs of flat map `m` whose key
 * equals `k`, or -1. GC: equality may realize lazy keys; the caller roots
 * `m`. O(n). */
static int64_t map_prefix_index(Map *m, int64_t n, Value k) {
    for (int64_t i = 0; i < n; i++) {
        if (cljn_equal_raw(m->kv[2 * i], k)) {
            return i;
        }
    }
    return -1;
}

/*
 * Make the keys of flat map `map`, freshly filled by cljn_map_set, distinct
 * (#1082). A nonzero raw `literal` throws `Duplicate key: k` at the first
 * repeated key, as a JVM map literal does; zero keeps the first position of
 * each key with its last value, as `hash-map` does. Compacts in place and
 * returns `map`.
 * GC: roots `map` while key equality realizes lazy keys. ABI: counterpart
 * `map_unique` in clojure-codegen/src/runtime_abi.rs. O(n^2) in the pairs.
 */
Value cljn_map_unique(Value map, Value literal) {
    Map *m = (Map *)map; /* the collector does not move objects */
    cljn_gc_push(map);
    int64_t kept = 0;
    /* INVARIANT: m->n stays the pair count during the scan, so the collector
     * marks the pairs not yet compared. */
    for (int64_t i = 0; i < m->n; i++) {
        int64_t j = map_prefix_index(m, kept, m->kv[2 * i]);
        if (j < 0) {
            m->kv[2 * kept] = m->kv[2 * i];
            m->kv[2 * kept + 1] = m->kv[2 * i + 1];
            kept++;
            continue;
        }
        if (literal != 0) {
            throw_duplicate_key(m->kv[2 * i]);
        }
        m->kv[2 * j + 1] = m->kv[2 * i + 1];
    }
    for (int64_t i = kept; i < m->n; i++) {
        m->kv[2 * i] = NIL;
        m->kv[2 * i + 1] = NIL;
    }
    m->n = kept;
    cljn_gc_popn(1);
    return map;
}

/* Index of the pair whose key equals `k` in array-map `m`, or -1. An interned
 * keyword (#478) is found by pointer alone. Pure; O(n). */
static int64_t map_index(Map *m, Value k) {
    if (obj_type(k) == T_KW) {
        for (int64_t i = 0; i < m->n; i++) if (m->kv[2 * i] == k) return i;
        return -1;
    }
    for (int64_t i = 0; i < m->n; i++) if (cljn_equal_raw(m->kv[2 * i], k)) return i;
    return -1;
}
/* Promote flat map `o` plus the new pair (`k`, `v`) to a T_HMAP, inserting the
 * existing pairs in order and the new one last. GC: the inputs are rooted by
 * the caller; the map under construction stays at the shadow-stack top. */
static Value hmap_from_arraymap(Map *o, Value k, Value v) {
    /* Promote array-map plus (k,v) to HAMT; inputs are caller-rooted. */
    MNode *root = mnode_alloc(0); root->bitmap = 0;
    HMap *m = hmap_obj(T_HMAP);
    m->count = 0; m->root = (Value)root;
    Value hm = (Value)m;
    cljn_gc_push(hm);
    int added;
    for (int64_t i = 0; i < o->n; i++) {
        HMap *cur = (HMap *)gc_stack[gc_sp - 1];
        Value nr = node_assoc(cur->root, 0, cljn_hash(o->kv[2 * i]), o->kv[2 * i], o->kv[2 * i + 1], &added);
        HMap *nm = hmap_obj(T_HMAP);
        nm->count = cur->count + added; nm->root = nr;
        gc_stack[gc_sp - 1] = (Value)nm;
    }
    HMap *cur = (HMap *)gc_stack[gc_sp - 1];
    Value nr = node_assoc(cur->root, 0, cljn_hash(k), k, v, &added);
    HMap *nm = hmap_obj(T_HMAP);
    nm->count = cur->count + added; nm->root = nr;
    gc_stack[gc_sp - 1] = (Value)nm;
    Value r = gc_stack[gc_sp - 1];
    cljn_gc_popn(1);
    return r;
}
/* Look up key `k`, returning NIL when absent; does not allocate. */
Value cljn_map_get(Value map, Value k) {
    switch (obj_type(map)) {
        case T_MAP: {
            Map *m = (Map *)map;
            int64_t i = map_index(m, k);
            return i >= 0 ? m->kv[2 * i + 1] : NIL;
        }
        case T_HMAP: {
            Value r = node_get(((HMap *)map)->root, 0, cljn_hash(k), k);
            return r == MNOTFOUND ? NIL : r;
        }
        case T_SMAP: return cljn_sorted_get(map, k);
        default: return NIL;
    }
}
/* Return a tagged boolean indicating whether key `k` is present. */
Value cljn_map_contains(Value map, Value k) {
    if (obj_type(map) == T_HMAP) return b2v(node_get(((HMap *)map)->root, 0, cljn_hash(k), k) != MNOTFOUND);
    if (obj_type(map) == T_SMAP) return cljn_sorted_contains(map, k);
    return b2v(obj_type(map) == T_MAP && map_index((Map *)map, k) >= 0);
}
/* The metadata slot of array, hash or sorted map `m` (#962), or of hash or
 * sorted set `m` (#1101); NULL for any other Value, including a flat set.
 * Does not allocate. */
static Value *map_meta_slot(Value m) {
    switch (obj_type(m)) {
        case T_MAP: return &((Map *)m)->meta;
        case T_HMAP: case T_HSET: return &((HMap *)m)->meta;
        case T_SMAP: case T_SSET: return &((Sorted *)m)->meta;
    }
    return NULL;
}
/* Return `result`, a map that an update of map `source` just allocated, carrying
 * the metadata of `source`, as the JVM's assoc and without do (#962). A result
 * that is `source` itself is unchanged. Does not allocate. */
static Value map_keep_meta(Value source, Value result) {
    Value *from = map_meta_slot(source);
    Value *to = map_meta_slot(result);
    if (from != NULL && to != NULL && result != source) {
        *to = *from;
    }
    return result;
}
/*
 * Return a persistent map associating `k` with `v`.
 *
 * Promotes a flat map to HAMT past MAP_ARRAY_MAX. Expected O(1); flat-map and
 * collision paths are O(n). GC: all inputs are rooted by the caller.
 */
Value cljn_map_assoc(Value map, Value k, Value v) {
    maybe_gc();
    gc_disabled++;
    Value result;
    if (obj_type(map) == T_HMAP) {
        HMap *o = (HMap *)map;
        int added;
        Value nr = node_assoc(o->root, 0, cljn_hash(k), k, v, &added);
        HMap *nm = hmap_obj(T_HMAP);
        nm->count = o->count + added; nm->root = nr;
        result = (Value)nm;
    } else {
        Map *o = (Map *)map;
        int64_t at = map_index(o, k);
        int64_t n = o->n;
        if (at < 0 && n + 1 > MAP_ARRAY_MAX) {
            result = hmap_from_arraymap(o, k, v);
        } else {
            int64_t nn = (at >= 0) ? n : n + 1;
            Map *nm = map_obj(nn);
            for (int64_t i = 0; i < n; i++) { nm->kv[2 * i] = o->kv[2 * i]; nm->kv[2 * i + 1] = o->kv[2 * i + 1]; }
            if (at >= 0) nm->kv[2 * at + 1] = v;
            else { nm->kv[2 * n] = k; nm->kv[2 * n + 1] = v; }
            result = (Value)nm;
        }
    }
    gc_disabled--;
    return map_keep_meta(map, result);
}
/* Whether `map` is an array, hash or sorted map. Pure. */
static int is_map(Value map) {
    int t = obj_type(map);
    return t == T_MAP || t == T_HMAP || t == T_SMAP;
}
/* Require the receiver of `keys` or `vals` to be a map: a value that is not
 * seqable throws the JVM's IllegalArgumentException through `cljn_first`
 * (#1063); a seqable non-map keeps the fatal `message`. */
static void require_entry_source(Value map, const char *message) {
    if (!is_map(map)) {
        cljn_first(map);
        die(message);
    }
}
/* The empty list becomes nil, as `keys`/`vals` return on the JVM. */
static Value empty_as_nil(Value seq) {
    return seq == EMPTY ? NIL : seq;
}
/*
 * Return a persistent map without key `k`.
 *
 * HAMT removal currently rebuilds through association. Missing keys return the
 * original map. A receiver that is not a map throws the JVM's
 * ClassCastException (#1063). GC: rebuild keeps its accumulator rooted.
 */
Value cljn_map_dissoc(Value map, Value k) {
    if (map == NIL) {
        return NIL;
    }
    if (!is_map(map)) {
        die_cast("clojure.lang.IPersistentMap", NULL, map, "dissoc: esperava mapa");
    }
    if (obj_type(map) == T_SMAP) return cljn_sorted_dissoc(map, k);
    if (obj_type(map) == T_HMAP) {
        HMap *m = (HMap *)map;
        if (node_get(m->root, 0, cljn_hash(k), k) == MNOTFOUND) return map;
        /* Rebuild every entry except k, allowing representation selection. */
        maybe_gc();
        Value acc = cljn_map_alloc(0);
        cljn_gc_push(acc);
        /* The recursive walk updates the rooted accumulator at gc_sp - 1. */
        extern void hmap_dissoc_walk(Value node, Value skip);
        hmap_dissoc_walk(m->root, k);
        Value r = gc_stack[gc_sp - 1];
        cljn_gc_popn(1);
        return map_keep_meta(map, r);
    }
    Map *o = (Map *)map;
    int64_t at = map_index(o, k);
    if (at < 0) return map;
    int64_t n = o->n;
    Map *nm = map_obj(n - 1);
    o = (Map *)map;
    int64_t j = 0;
    for (int64_t i = 0; i < n; i++) {
        if (i == at) continue;
        nm->kv[2 * j] = o->kv[2 * i];
        nm->kv[2 * j + 1] = o->kv[2 * i + 1];
        j++;
    }
    return map_keep_meta(map, (Value)nm);
}
/* Reassociate all HAMT entries except `skip` into the rooted accumulator. */
void hmap_dissoc_walk(Value node, Value skip) {
    if (obj_type(node) == T_MCOLL) {
        MColl *c = (MColl *)node;
        for (int64_t i = 0; i < c->n; i++) if (!cljn_equal_raw(c->pairs[2 * i], skip)) {
            Value a = cljn_map_assoc(gc_stack[gc_sp - 1], c->pairs[2 * i], c->pairs[2 * i + 1]);
            gc_stack[gc_sp - 1] = a;
        }
        return;
    }
    MNode *nd = (MNode *)node;
    int cnt = __builtin_popcount(nd->bitmap);
    for (int idx = 0; idx < cnt; idx++) {
        Value k = nd->arr[2 * idx];
        if (k == MNODEKEY) hmap_dissoc_walk(nd->arr[2 * idx + 1], skip);
        else if (!cljn_equal_raw(k, skip)) {
            Value a = cljn_map_assoc(gc_stack[gc_sp - 1], k, nd->arr[2 * idx + 1]);
            gc_stack[gc_sp - 1] = a;
        }
    }
}
/*
 * Materialize map or record keys as a list, or nil for nil and empty maps.
 *
 * A receiver that is not seqable throws the JVM's IllegalArgumentException
 * (#1063); another non-map is fatal. O(n), allocates n cons cells; `map` must
 * be rooted.
 */
Value cljn_map_keys(Value map) {
    if (map == NIL) {
        return NIL;
    }
    if (obj_type(map) == T_RECORD) map = ((Record *)map)->map;
    require_entry_source(map, "keys: esperava mapa");
    if (obj_type(map) == T_SMAP) return empty_as_nil(sorted_seq(map, 0));
    Value acc = EMPTY;
    cljn_gc_push(acc);
    if (obj_type(map) == T_HMAP) {
        hmap_cons_walk(((HMap *)map)->root, 0);
    } else {
        Map *m = (Map *)map;
        for (int64_t i = m->n - 1; i >= 0; i--) { acc = cljn_cons(m->kv[2 * i], gc_stack[gc_sp - 1]); gc_stack[gc_sp - 1] = acc; }
    }
    Value r = gc_stack[gc_sp - 1];
    cljn_gc_popn(1);
    return empty_as_nil(r);
}
/* Test whether every HAMT entry is present and equal in `other`. */
static int hmap_node_subset(Value node, Value other) {
    if (obj_type(node) == T_MCOLL) {
        MColl *c = (MColl *)node;
        for (int64_t i = 0; i < c->n; i++)
            if (!cljn_truthy(cljn_map_contains(other, c->pairs[2 * i])) ||
                !cljn_equal_raw(c->pairs[2 * i + 1], cljn_map_get(other, c->pairs[2 * i]))) return 0;
        return 1;
    }
    MNode *nd = (MNode *)node;
    int cnt = __builtin_popcount(nd->bitmap);
    for (int idx = 0; idx < cnt; idx++) {
        Value k = nd->arr[2 * idx];
        if (k == MNODEKEY) { if (!hmap_node_subset(nd->arr[2 * idx + 1], other)) return 0; }
        else if (!cljn_truthy(cljn_map_contains(other, k)) ||
                 !cljn_equal_raw(nd->arr[2 * idx + 1], cljn_map_get(other, k))) return 0;
    }
    return 1;
}
/*
 * Materialize map or record values as a list, or nil for nil and empty maps.
 *
 * A receiver that is not seqable throws the JVM's IllegalArgumentException
 * (#1063); another non-map is fatal. O(n), allocates n cons cells; `map` must
 * be rooted.
 */
Value cljn_map_vals(Value map) {
    if (map == NIL) {
        return NIL;
    }
    if (obj_type(map) == T_RECORD) map = ((Record *)map)->map;
    require_entry_source(map, "vals: esperava mapa");
    if (obj_type(map) == T_SMAP) return empty_as_nil(sorted_seq(map, 1));
    Value acc = EMPTY;
    cljn_gc_push(acc);
    if (obj_type(map) == T_HMAP) {
        hmap_cons_walk(((HMap *)map)->root, 1);
    } else {
        Map *m = (Map *)map;
        for (int64_t i = m->n - 1; i >= 0; i--) { acc = cljn_cons(m->kv[2 * i + 1], gc_stack[gc_sp - 1]); gc_stack[gc_sp - 1] = acc; }
    }
    Value r = gc_stack[gc_sp - 1];
    cljn_gc_popn(1);
    return empty_as_nil(r);
}
