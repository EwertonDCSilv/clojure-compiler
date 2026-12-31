/*
 * Hash maps: insertion-ordered array maps and HAMT maps.
 *
 * An array map holds at most MAP_ARRAY_MAX pairs in insertion order and
 * promotes past it to a T_HMAP over the HAMT of 40_hash_collections.c; a
 * hash map stays one when keys are removed, as on the JVM (#1112).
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
 * order `keys` uses, or EMPTY (issue #316); a record lists its fields first
 * (ADR-0036).
 * GC: `coll` must be rooted by the caller. Allocates n vectors and n cells. O(n).
 */
static Value record_part_seq(Value rec, int part); /* fwd (60_records_and_dispatch.c) */
static Value record_dissoc(Value rec, Value key);   /* fwd (60_records_and_dispatch.c) */
static Value map_entry_seq(Value coll) {
    if (obj_type(coll) == T_RECORD) {
        return record_part_seq(coll, 2);
    }
    Value map = coll;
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
/* Set construction-time pair `i`; does not allocate or validate bounds.
 * GC: a caller may allocate the key or value after cljn_map_alloc, so the map
 * may already be old; the stores keep the write barrier. */
void cljn_map_set(Value map, Value i, Value k, Value v) {
    Map *m = (Map *)map;
    int64_t idx = (int64_t)i;
    GC_WRITE(m, m->kv[2 * idx], k);
    GC_WRITE(m, m->kv[2 * idx + 1], v);
}

/* cljn_map_set for a map that is still young: no safepoint may separate this
 * call from the cljn_map_alloc that returned `map`. Does not allocate or
 * validate bounds. ABI: counterpart `map_init` in
 * clojure-codegen/src/runtime_abi.rs, called only by generated map literals
 * (collection_literals.rs gen_map), which compute every pair before the
 * allocation; GC: the stores need no write barrier (GC_INIT, ADR-0035), and
 * CLJN_GC_VERIFY reports a caller that breaks the contract. */
void cljn_map_init(Value map, Value i, Value k, Value v) {
    Map *m = (Map *)map;
    int64_t idx = (int64_t)i;
    GC_INIT(m->kv[2 * idx], k);
    GC_INIT(m->kv[2 * idx + 1], v);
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
/* A hash map of the pairs of flat map `o`, inserted in their order, which
 * orders keys of equal hash. GC: the caller roots `o`; the nodes are built in
 * a no-GC region, so the partial tree needs no roots. O(n log n). */
static Value hmap_of_pairs(const Map *o) {
    maybe_gc();
    gc_disabled++;
    MNode *root = mnode_alloc(0);
    root->bitmap = 0;
    Value tree = (Value)root;
    int64_t count = 0;
    for (int64_t i = 0; i < o->n; i++) {
        int added;
        Value k = o->kv[2 * i];
        tree = node_assoc(tree, 0, cljn_hash(k), k, o->kv[2 * i + 1], &added);
        count += added;
    }
    HMap *m = hmap_obj(T_HMAP);
    m->count = count;
    GC_INIT(m->root, tree);
    gc_disabled--;
    return (Value)m;
}
/* Compact the pairs of flat map `m` to one per key, keeping the first position
 * of each key with its last value, or throwing `Duplicate key: k` under
 * `throw_repeats`. GC: the caller roots `m`, as equality may realize lazy
 * keys. O(n^2) in the pairs. */
static void map_compact(Map *m, int throw_repeats) {
    int64_t kept = 0;
    /* INVARIANT: m->n stays the pair count during the scan, so the collector
     * marks the pairs not yet compared. */
    for (int64_t i = 0; i < m->n; i++) {
        int64_t j = map_prefix_index(m, kept, m->kv[2 * i]);
        if (j < 0) {
            GC_WRITE(m, m->kv[2 * kept], m->kv[2 * i]);
            GC_WRITE(m, m->kv[2 * kept + 1], m->kv[2 * i + 1]);
            kept++;
            continue;
        }
        if (throw_repeats) {
            throw_duplicate_key(m->kv[2 * i]);
        }
        GC_WRITE(m, m->kv[2 * j + 1], m->kv[2 * i + 1]);
    }
    for (int64_t i = kept; i < m->n; i++) {
        m->kv[2 * i] = NIL;
        m->kv[2 * i + 1] = NIL;
    }
    m->n = kept;
}
/*
 * Finish flat map `map`, freshly filled by cljn_map_set, under the UNIQUE_*
 * raw `flags`. Unless UNIQUE_DISTINCT, repeated keys keep the first position
 * of the key with its last value, as `hash-map` does, or throw `Duplicate
 * key: k` under UNIQUE_THROW, as a JVM map literal does (#1082). Returns
 * `map`, compacted in place, or under UNIQUE_HASH a new hash map, as the
 * JVM's `hash-map` and its reader past MAP_ARRAY_MAX pairs build (#1112).
 * GC: roots `map` while key equality realizes lazy keys. ABI: counterpart
 * `map_unique` in clojure-codegen/src/runtime_abi.rs. O(n^2) in the pairs.
 */
Value cljn_map_unique(Value map, Value flags) {
    Map *m = (Map *)map; /* the collector does not move objects */
    cljn_gc_push(map);
    if (!(flags & UNIQUE_DISTINCT)) {
        map_compact(m, (flags & UNIQUE_THROW) != 0);
    }
    Value result = map;
    if (flags & UNIQUE_HASH) {
        result = hmap_of_pairs(m);
    }
    cljn_gc_popn(1);
    return result;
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
    m->count = 0; GC_INIT(m->root, (Value)root);
    Value hm = (Value)m;
    cljn_gc_push(hm);
    int added;
    for (int64_t i = 0; i < o->n; i++) {
        HMap *cur = (HMap *)gc_stack[gc_sp - 1];
        Value nr = node_assoc(cur->root, 0, cljn_hash(o->kv[2 * i]), o->kv[2 * i], o->kv[2 * i + 1], &added);
        HMap *nm = hmap_obj(T_HMAP);
        nm->count = cur->count + added; GC_INIT(nm->root, nr);
        gc_stack[gc_sp - 1] = (Value)nm;
    }
    HMap *cur = (HMap *)gc_stack[gc_sp - 1];
    Value nr = node_assoc(cur->root, 0, cljn_hash(k), k, v, &added);
    HMap *nm = hmap_obj(T_HMAP);
    nm->count = cur->count + added; GC_INIT(nm->root, nr);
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
    if (from != NULL && to != NULL && result != source && *to != *from) {
        *to = *from;
        GC_DIRTY(result); /* a store through the meta slot alias */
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
        nm->count = o->count + added; GC_INIT(nm->root, nr);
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
            for (int64_t i = 0; i < n; i++) { GC_INIT(nm->kv[2 * i], o->kv[2 * i]); GC_INIT(nm->kv[2 * i + 1], o->kv[2 * i + 1]); }
            if (at >= 0) GC_INIT(nm->kv[2 * at + 1], v);
            else { GC_INIT(nm->kv[2 * n], k); GC_INIT(nm->kv[2 * n + 1], v); }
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
/* Hash map `map` without key `k`, still a hash map when it empties, as the
 * JVM's PersistentHashMap.without is (#1112); `map` itself when `k` is
 * absent. Keeps the metadata. GC: the caller roots `map`; the path copy runs
 * in a no-GC region. O(log n). */
static Value hmap_without(Value map, Value k) {
    maybe_gc();
    gc_disabled++;
    const HMap *m = (const HMap *)map;
    Value root = node_dissoc(m->root, 0, cljn_hash(k), k);
    Value result = map;
    if (root != m->root) {
        if (root == NIL) {
            MNode *empty = mnode_alloc(0);
            empty->bitmap = 0;
            root = (Value)empty;
        }
        HMap *nm = hmap_obj(T_HMAP);
        nm->count = m->count - 1;
        GC_INIT(nm->root, root);
        result = (Value)nm;
    }
    gc_disabled--;
    return map_keep_meta(map, result);
}
/* Flat map `map` without key `k`, the other pairs in order; `map` itself
 * when `k` is absent. Keeps the metadata. GC: the caller roots `map`. O(n). */
static Value arraymap_without(Value map, Value k) {
    Map *o = (Map *)map;
    int64_t at = map_index(o, k);
    if (at < 0) {
        return map;
    }
    int64_t n = o->n;
    Map *nm = map_obj(n - 1);
    o = (Map *)map;
    int64_t j = 0;
    for (int64_t i = 0; i < n; i++) {
        if (i == at) {
            continue;
        }
        GC_INIT(nm->kv[2 * j], o->kv[2 * i]);
        GC_INIT(nm->kv[2 * j + 1], o->kv[2 * i + 1]);
        j++;
    }
    return map_keep_meta(map, (Value)nm);
}
/*
 * Return a persistent map without key `k`.
 *
 * A hash map path-copies the removal and stays a hash map, as on the JVM
 * (#1112); an array map keeps its other pairs in order. Missing keys return
 * the original map. A record follows record_dissoc (ADR-0036). A receiver
 * that is not a map throws the JVM's ClassCastException (#1063). GC: the
 * caller roots `map` and `k`.
 */
Value cljn_map_dissoc(Value map, Value k) {
    if (map == NIL) {
        return NIL;
    }
    if (obj_type(map) == T_RECORD) {
        return record_dissoc(map, k);
    }
    if (!is_map(map)) {
        die_cast("clojure.lang.IPersistentMap", NULL, map, "dissoc: esperava mapa");
    }
    switch (obj_type(map)) {
        case T_SMAP: return cljn_sorted_dissoc(map, k);
        case T_HMAP: return hmap_without(map, k);
        default: return arraymap_without(map, k);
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
    if (obj_type(map) == T_RECORD) return empty_as_nil(record_part_seq(map, 0));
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
    if (obj_type(map) == T_RECORD) return empty_as_nil(record_part_seq(map, 1));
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
