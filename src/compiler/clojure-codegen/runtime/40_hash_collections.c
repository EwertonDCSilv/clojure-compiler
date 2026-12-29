/*
 * Hashing and the HAMT shared by hash sets and hash maps.
 *
 * `cljn_hash` gives the structural hash of every Value; the bitmap-indexed
 * HAMT descends five hash bits per level, ends in explicit collision nodes and
 * path-copies every update. Scalars hash as the JVM's hasheq does and the
 * walkers visit the trie in its order (#1112): by the 5-bit hash chunks from
 * the lowest, equal hashes in insertion order with nil first. The cons,
 * membership and spread walkers serve both collections, as do the
 * construction flags and the `Duplicate key` error of their literals.
 * 41_hash_sets.c and 42_hash_maps.c build the collections on these nodes.
 *
 * GC: callers root input Values; multi-allocation updates use bounded no-GC
 * regions or keep the current accumulator at the shadow-stack top.
 */
/* Allocate a T_HMAP or T_HSET without metadata (#962); the caller fills
 * `count` and `root` before the next allocation. May collect. */
static HMap *hmap_obj(int type) {
    HMap *m = (HMap *)obj_alloc(sizeof(HMap), type);
    m->meta = NIL;
    return m;
}
/*
 * The rank of hash `h` in the JVM's trie iteration (#1112): its 5-bit chunks
 * from the lowest, the first chunk most significant, then the two top bits.
 * Pure. O(1).
 */
static uint32_t hamt_order_key(uint32_t h) {
    uint32_t key = 0;
    for (uint32_t shift = 0; shift < 30; shift += 5) {
        key = (key << 5) | ((h >> shift) & 31u);
    }
    return (key << 2) | (h >> 30);
}
/* Whether `x`, of order key `kx`, iterates before a member of order key
 * `ka`: a smaller key first, and nil before the other members of its hash,
 * as the JVM's hash map keeps its nil key apart. Pure. */
static int hamt_before(uint32_t kx, Value x, uint32_t ka) {
    return kx < ka || (kx == ka && x == NIL);
}

/* Shared hash of composite and host values that have no structural hash yet;
 * equality resolves the collisions. INVARIANT: every sequential collection,
 * the empty list included, hashes to it, as they may be equal (#1058). */
#define COMPOSITE_HASH 7u

static int jvm_scalar_hash(Value v, uint32_t *out); /* fwd (86_hasheq.c, #1112) */
static Value host_capability(Value v, Value capability); /* fwd: 60_records_and_dispatch.c */
static Value call_fn1(Value f, Value a); /* fwd: 100_exceptions.c */
/* Whether reified host object `v` implements IHashEq.hasheq or, without it,
 * Object.hashCode (#1366), as Util.hasheq calls them: stores the method's
 * result, as an int, in `out`. GC: the method runs in a no-GC region, which
 * the exception handlers restore, so callers of cljn_hash may keep unrooted
 * values across it; it may allocate but never collects. A non-integer result
 * is fatal. */
static int reified_hash(Value v, uint32_t *out) {
    Value method = host_capability(v, CORE_HASHEQ);
    if (method == NIL) {
        method = host_capability(v, CORE_HASH_CODE);
    }
    if (method == NIL) {
        return 0;
    }
    gc_disabled++;
    Value h = call_fn1(method, v);
    gc_disabled--;
    if (!IS_FIX(h)) {
        die("hash: hasheq/hashCode deve devolver um inteiro");
    }
    *out = (uint32_t)FIX(h);
    return 1;
}

/*
 * Return the 32-bit structural hash used by HAMT navigation, consistent with
 * cljn_equal_raw; never collects. It allocates only through the hasheq or
 * hashCode method of a reified object (#1366), which runs without GC.
 *
 * Numbers, characters, text, keywords, symbols, booleans, nil and functions
 * hash as the JVM's hasheq (#1112), so hash collections iterate in its order.
 * Composite keys and host objects other than UUIDs and instants share a fallback
 * hash; equality resolves collisions.
 * A Java handle hashes through the JVM, consistently with its `=` (#601).
 */
uint32_t cljn_hash(Value v) {
    uint32_t h;
    if (jvm_scalar_hash(v, &h)) {
        return h;
    }
    switch (obj_type(v)) {
        case T_HOST: {
            uint32_t reified;
            if (reified_hash(v, &reified)) return reified;
            /* Host value classes hash their first two slots. A nil slot 1
             * contributes nothing. */
            if (!host_value_class_p(v)) {
                return COMPOSITE_HASH;
            }
            const HostObject *o = (const HostObject *)v;
            uint32_t seed = cljn_hash(o->slots[0]) ^ 0x5bd1e995u;
            return o->slots[1] == NIL ? seed : seed * 31u + cljn_hash(o->slots[1]);
        }
        case T_JAVA: return (uint32_t)jvm_hooks.relate(JAVA_HASH, v, NIL); /* hashCode (#601) */
        case T_BIGDEC: return dec_hash((const BigDec *)v); /* #914 */
        default: return COMPOSITE_HASH;
    }
}

/* HAMT node lookup descends five hash bits per level. */
static MNode *mnode_alloc(int slots) { return (MNode *)obj_alloc(sizeof(MNode) + (size_t)slots * sizeof(Value), T_MNODE); }
/* Value of `key` in the HAMT subtree `node` at hash level `shift`, or MNOTFOUND.
 * Descends through MNODEKEY slots and scans collision nodes linearly. Does not
 * allocate. */
static Value node_get(Value node, uint32_t shift, uint32_t hash, Value key) {
    if (obj_type(node) == T_MCOLL) {
        MColl *c = (MColl *)node;
        for (int64_t i = 0; i < c->n; i++) if (cljn_equal_raw(c->pairs[2 * i], key)) return c->pairs[2 * i + 1];
        return MNOTFOUND;
    }
    MNode *nd = (MNode *)node;
    uint32_t bit = 1u << ((hash >> shift) & 31);
    if (!(nd->bitmap & bit)) return MNOTFOUND;
    int idx = __builtin_popcount(nd->bitmap & (bit - 1));
    Value k = nd->arr[2 * idx];
    if (k == MNODEKEY) return node_get(nd->arr[2 * idx + 1], shift + 5, hash, key);
    if (cljn_equal_raw(k, key)) return nd->arr[2 * idx + 1];
    return MNOTFOUND;
}
/* Smallest subtree holding two distinct keys: bitmap nodes while their hash
 * fragments at `shift` coincide, and a two-pair collision node once all 32 hash
 * bits are equal, existing key `k1` first unless new key `k2` is nil. */
static Value merge_two(uint32_t shift, uint32_t h1, Value k1, Value v1, uint32_t h2, Value k2, Value v2) {
    if (shift >= 32) {
        MColl *c = (MColl *)obj_alloc(sizeof(MColl) + 4 * sizeof(Value), T_MCOLL);
        c->hash = h1;
        c->n = 2;
        int nil_first = k2 == NIL; /* INVARIANT: nil leads its collision node */
        GC_INIT(c->pairs[0], nil_first ? k2 : k1);
        GC_INIT(c->pairs[1], nil_first ? v2 : v1);
        GC_INIT(c->pairs[2], nil_first ? k1 : k2);
        GC_INIT(c->pairs[3], nil_first ? v1 : v2);
        return (Value)c;
    }
    int b1 = (h1 >> shift) & 31, b2 = (h2 >> shift) & 31;
    if (b1 == b2) {
        Value sub = merge_two(shift + 5, h1, k1, v1, h2, k2, v2);
        MNode *nn = mnode_alloc(2);
        nn->bitmap = 1u << b1; nn->arr[0] = MNODEKEY; GC_INIT(nn->arr[1], sub);
        return (Value)nn;
    }
    MNode *nn = mnode_alloc(4);
    nn->bitmap = (1u << b1) | (1u << b2);
    if (b1 < b2) { GC_INIT(nn->arr[0], k1); GC_INIT(nn->arr[1], v1); GC_INIT(nn->arr[2], k2); GC_INIT(nn->arr[3], v2); }
    else         { GC_INIT(nn->arr[0], k2); GC_INIT(nn->arr[1], v2); GC_INIT(nn->arr[2], k1); GC_INIT(nn->arr[3], v1); }
    return (Value)nn;
}
/* A copy of collision node `c` with the new pair (`key`, `val`) last, or
 * first when `key` is nil, as the JVM iterates a nil key first. Allocates the
 * node; the caller keeps `c` reachable. O(n). */
static Value mcoll_add(const MColl *c, Value key, Value val) {
    MColl *nc = (MColl *)obj_alloc(sizeof(MColl) + (size_t)(2 * (c->n + 1)) * sizeof(Value), T_MCOLL);
    nc->hash = c->hash;
    nc->n = c->n + 1;
    int64_t skip = key == NIL ? 2 : 0;
    for (int64_t j = 0; j < 2 * c->n; j++) {
        GC_INIT(nc->pairs[j + skip], c->pairs[j]);
    }
    int64_t at = key == NIL ? 0 : 2 * c->n;
    GC_INIT(nc->pairs[at], key);
    GC_INIT(nc->pairs[at + 1], val);
    return (Value)nc;
}
/* Path-copy the HAMT subtree `node` at hash level `shift` with `key` mapped to
 * `val`. Sets `*added` to 1 for a new key and 0 when a value was replaced; a
 * collision node is copied with the pair replaced or appended.
 * GC: every caller runs it in a no-GC region (cljn_map_assoc, hmap_of_pairs,
 * cljn_set_conj, set_promote), so the nodes it copies stay young and its
 * stores into them need no write barrier (GC_INIT, ADR-0035), even where
 * cljn_equal_raw allocates. */
static Value node_assoc(Value node, uint32_t shift, uint32_t hash, Value key, Value val, int *added) {
    if (obj_type(node) == T_MCOLL) {
        MColl *c = (MColl *)node;
        for (int64_t i = 0; i < c->n; i++) if (cljn_equal_raw(c->pairs[2 * i], key)) {
            *added = 0;
            MColl *nc = (MColl *)obj_alloc(sizeof(MColl) + (size_t)(2 * c->n) * sizeof(Value), T_MCOLL);
            nc->hash = c->hash; nc->n = c->n;
            for (int64_t j = 0; j < 2 * c->n; j++) GC_INIT(nc->pairs[j], c->pairs[j]);
            GC_INIT(nc->pairs[2 * i + 1], val);
            return (Value)nc;
        }
        *added = 1;
        return mcoll_add(c, key, val);
    }
    MNode *nd = (MNode *)node;
    uint32_t bit = 1u << ((hash >> shift) & 31);
    int idx = __builtin_popcount(nd->bitmap & (bit - 1));
    int cnt = __builtin_popcount(nd->bitmap);
    if (nd->bitmap & bit) {
        Value k = nd->arr[2 * idx];
        MNode *nn = mnode_alloc(2 * cnt);
        nn->bitmap = nd->bitmap;
        for (int i = 0; i < 2 * cnt; i++) GC_INIT(nn->arr[i], nd->arr[i]);
        if (k == MNODEKEY) {
            GC_INIT(nn->arr[2 * idx + 1], node_assoc(nd->arr[2 * idx + 1], shift + 5, hash, key, val, added));
        } else if (cljn_equal_raw(k, key)) {
            *added = 0; GC_INIT(nn->arr[2 * idx + 1], val);
        } else {
            *added = 1;
            Value sub = merge_two(shift + 5, cljn_hash(k), k, nd->arr[2 * idx + 1], hash, key, val);
            nn->arr[2 * idx] = MNODEKEY; GC_INIT(nn->arr[2 * idx + 1], sub);
        }
        return (Value)nn;
    }
    *added = 1;
    MNode *nn = mnode_alloc(2 * (cnt + 1));
    nn->bitmap = nd->bitmap | bit;
    for (int i = 0; i < 2 * idx; i++) GC_INIT(nn->arr[i], nd->arr[i]);
    GC_INIT(nn->arr[2 * idx], key); GC_INIT(nn->arr[2 * idx + 1], val);
    for (int i = 2 * idx; i < 2 * cnt; i++) GC_INIT(nn->arr[i + 2], nd->arr[i]);
    return (Value)nn;
}
/*
 * Cons the key (mode 0), the value (1) or a fresh `[k v]` vector (2, #316) of one
 * pair onto the rooted accumulator at gc_sp - 1.
 * GC: `k` and `v` are reachable from a map rooted by the caller; a fresh entry is
 * rooted while its cell is allocated.
 */
static void hmap_cons_item(Value k, Value v, int mode) {
    Value item = mode == 2 ? cljn_vec_pair(k, v) : (mode == 0 ? k : v);
    cljn_gc_push(item);
    Value acc = cljn_cons(item, gc_stack[gc_sp - 2]);
    cljn_gc_popn(1);
    gc_stack[gc_sp - 1] = acc;
}
/* Cons every HAMT key, value or entry (see hmap_cons_item) onto the rooted
 * accumulator at gc_sp - 1, the last in iteration order first, so the list
 * reads in the order print and spread visit (#1112). */
static void hmap_cons_walk(Value node, int mode) {
    if (obj_type(node) == T_MCOLL) {
        MColl *c = (MColl *)node;
        for (int64_t i = c->n - 1; i >= 0; i--) {
            hmap_cons_item(c->pairs[2 * i], c->pairs[2 * i + 1], mode);
        }
        return;
    }
    MNode *nd = (MNode *)node;
    int cnt = __builtin_popcount(nd->bitmap);
    for (int idx = cnt - 1; idx >= 0; idx--) {
        Value k = nd->arr[2 * idx];
        if (k == MNODEKEY) {
            hmap_cons_walk(nd->arr[2 * idx + 1], mode);
        } else {
            hmap_cons_item(k, nd->arr[2 * idx + 1], mode);
        }
    }
}

/* Test whether every HAMT key belongs to `other`. */
static int hnode_all_in(Value node, Value other) {
    if (obj_type(node) == T_MCOLL) {
        MColl *c = (MColl *)node;
        for (int64_t i = 0; i < c->n; i++)
            if (!cljn_truthy(cljn_contains(other, c->pairs[2 * i]))) return 0;
        return 1;
    }
    MNode *nd = (MNode *)node;
    int cnt = __builtin_popcount(nd->bitmap);
    for (int idx = 0; idx < cnt; idx++) {
        Value k = nd->arr[2 * idx];
        if (k == MNODEKEY) { if (!hnode_all_in(nd->arr[2 * idx + 1], other)) return 0; }
        else if (!cljn_truthy(cljn_contains(other, k))) return 0;
    }
    return 1;
}

/* Push every HAMT key for apply/spread and return the number pushed. */
static int64_t hnode_push_keys(Value node) {
    int64_t extra = 0;
    if (obj_type(node) == T_MCOLL) {
        MColl *c = (MColl *)node;
        for (int64_t i = 0; i < c->n; i++) { cljn_gc_push(c->pairs[2 * i]); extra++; }
        return extra;
    }
    MNode *nd = (MNode *)node;
    int cnt = __builtin_popcount(nd->bitmap);
    for (int idx = 0; idx < cnt; idx++) {
        Value k = nd->arr[2 * idx];
        if (k == MNODEKEY) extra += hnode_push_keys(nd->arr[2 * idx + 1]);
        else { cljn_gc_push(k); extra++; }
    }
    return extra;
}
Value cljn_to_str(Value v); /* fwd (90_print.c) */

/* The message buffer of throw_duplicate_key, grown on demand and reused.
 * INVARIANT: NULL or a malloc-owned NUL-terminated string of the last message;
 * it lives until process exit. */
static char *duplicate_key_text = NULL;

/* Throw the JVM's IllegalArgumentException `Duplicate key: k` of a map or
 * set literal whose run-time keys repeat (#1082); a nil key prints as
 * `null`, as Java's string concatenation does. The message goes through
 * host_exception, which copies it, so this cold path adds no allocation call
 * site to the hot allocator. GC: `k` is rooted by the caller. Fatal when the
 * buffer cannot grow. Does not return. */
static void throw_duplicate_key(Value k) {
    static const char prefix[] = "Duplicate key: ";
    Str *text = k == NIL ? NULL : (Str *)cljn_to_str(k);
    size_t len = text == NULL ? 4 : text->len;
    char *buf = realloc(duplicate_key_text, sizeof prefix + len);
    if (buf == NULL) {
        die("sem memória para a mensagem de chave duplicada");
    }
    duplicate_key_text = buf;
    memcpy(buf, prefix, sizeof prefix - 1);
    memcpy(buf + sizeof prefix - 1, text == NULL ? "null" : text->data, len);
    buf[sizeof prefix - 1 + len] = '\0';
    host_exception("java.lang.IllegalArgumentException", buf);
}

/* Raw flags of cljn_map_unique and cljn_set_unique (#1082, #1112).
 * ABI: counterpart `UNIQUE_*` in clojure-codegen/src/collection_literals.rs. */
enum {
    UNIQUE_THROW = 1,    /* a repeated key throws `Duplicate key: k` */
    UNIQUE_DISTINCT = 2, /* the keys are known distinct: skip the scan */
    UNIQUE_HASH = 4      /* the map is a hash map, as past MAP_ARRAY_MAX pairs */
};
/* A copy of collision node `c` without pair `at`, the others in order, or
 * NIL when it held only that pair. Allocates; the caller keeps `c` reachable.
 * O(n). */
static Value mcoll_without(const MColl *c, int64_t at) {
    if (c->n == 1) {
        return NIL;
    }
    MColl *nc = (MColl *)obj_alloc(sizeof(MColl) + (size_t)(2 * (c->n - 1)) * sizeof(Value), T_MCOLL);
    nc->hash = c->hash;
    nc->n = c->n - 1;
    for (int64_t i = 0, j = 0; i < c->n; i++) {
        if (i != at) {
            GC_INIT(nc->pairs[2 * j], c->pairs[2 * i]);
            GC_INIT(nc->pairs[2 * j + 1], c->pairs[2 * i + 1]);
            j++;
        }
    }
    return (Value)nc;
}
/* A copy of bitmap node `nd` without the slot of `bit` at index `idx`, or NIL
 * when that was its only slot. Allocates; the caller keeps `nd` reachable. */
static Value mnode_without(const MNode *nd, uint32_t bit, int idx) {
    int cnt = __builtin_popcount(nd->bitmap);
    if (cnt == 1) {
        return NIL;
    }
    MNode *nn = mnode_alloc(2 * (cnt - 1));
    nn->bitmap = nd->bitmap & ~bit;
    for (int i = 0, j = 0; i < cnt; i++) {
        if (i != idx) {
            GC_INIT(nn->arr[2 * j], nd->arr[2 * i]);
            GC_INIT(nn->arr[2 * j + 1], nd->arr[2 * i + 1]);
            j++;
        }
    }
    return (Value)nn;
}
/* A copy of bitmap node `nd` with slot `idx` holding subtree `sub`.
 * Allocates; the caller keeps `nd` and `sub` reachable. */
static Value mnode_with_child(const MNode *nd, int idx, Value sub) {
    int cnt = __builtin_popcount(nd->bitmap);
    MNode *nn = mnode_alloc(2 * cnt);
    nn->bitmap = nd->bitmap;
    for (int i = 0; i < 2 * cnt; i++) {
        GC_INIT(nn->arr[i], nd->arr[i]);
    }
    GC_INIT(nn->arr[2 * idx + 1], sub);
    return (Value)nn;
}
/*
 * Path-copy the HAMT subtree `node` at hash level `shift` without `key` of
 * hash `hash` (#1112). Returns `node` itself when `key` is absent and NIL when
 * the subtree becomes empty; the other entries keep their order. GC: runs in
 * the caller's no-GC region, so the fresh nodes need no roots. O(log n), or
 * O(n) in a collision node.
 */
static Value node_dissoc(Value node, uint32_t shift, uint32_t hash, Value key) {
    if (obj_type(node) == T_MCOLL) {
        const MColl *c = (const MColl *)node;
        for (int64_t i = 0; i < c->n; i++) {
            if (cljn_equal_raw(c->pairs[2 * i], key)) {
                return mcoll_without(c, i);
            }
        }
        return node;
    }
    const MNode *nd = (const MNode *)node;
    uint32_t bit = 1u << ((hash >> shift) & 31);
    if (!(nd->bitmap & bit)) {
        return node;
    }
    int idx = __builtin_popcount(nd->bitmap & (bit - 1));
    Value k = nd->arr[2 * idx];
    if (k != MNODEKEY) {
        return cljn_equal_raw(k, key) ? mnode_without(nd, bit, idx) : node;
    }
    Value child = nd->arr[2 * idx + 1];
    Value sub = node_dissoc(child, shift + 5, hash, key);
    if (sub == child) {
        return node;
    }
    return sub == NIL ? mnode_without(nd, bit, idx) : mnode_with_child(nd, idx, sub);
}
