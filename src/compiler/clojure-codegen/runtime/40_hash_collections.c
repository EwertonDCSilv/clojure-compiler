/*
 * Hashing and the HAMT shared by hash sets and hash maps.
 *
 * `cljn_hash` gives the structural hash of every Value; the bitmap-indexed
 * HAMT descends five hash bits per level, ends in explicit collision nodes and
 * path-copies every update. The cons, membership and spread walkers serve
 * both collections, as does the `Duplicate key` error of their literals.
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

/* Shared hash of composite and host values that have no structural hash yet;
 * equality resolves the collisions. INVARIANT: every sequential collection,
 * the empty list included, hashes to it, as they may be equal (#1058). */
#define COMPOSITE_HASH 7u

/* Hash one Value consistently with cljn_equal_raw; does not allocate. */
static uint32_t hash_bytes(const char *p, size_t n) {
    uint32_t h = 2166136261u;
    for (size_t i = 0; i < n; i++) { h ^= (unsigned char)p[i]; h *= 16777619u; }
    return h;
}
/*
 * Return the 32-bit structural hash used by HAMT navigation.
 *
 * Composite keys and host objects other than UUIDs and instants share a fallback
 * hash; equality resolves collisions.
 * A Java handle hashes through the JVM, consistently with its `=` (#601).
 */
uint32_t cljn_hash(Value v) {
    v = num_unbyte(v); /* a Byte hashes as the equal Long (#461) */
    int64_t n;
    if (int_as_int64(v, &n)) { /* a fixnum, boxed Long or BigInt in the Long range (ADR-0027) */
        uint64_t x = (uint64_t)n;
        x = (x ^ (x >> 30)) * 0xbf58476d1ce4e5b9ull;
        x = (x ^ (x >> 27)) * 0x94d049bb133111ebull;
        return (uint32_t)(x ^ (x >> 31));
    }
    if (obj_type(v) == T_BIGINT) return big_hash_wide((const BigInt *)v);
    if (v == NIL) return 0;
    if (v == TRUEV) return 1;
    if (v == FALSEV) return 2;
    /* The empty list shares the fallback hash of the sequential collections it
     * equals, such as [] and an empty lazy seq (#1058). */
    if (v == EMPTY) return COMPOSITE_HASH;
    switch (obj_type(v)) {
        case T_STR: { Str *s = (Str *)v; return hash_bytes(s->data, s->len); }
        case T_KW:  return ((Obj *)v)->hash ^ 0x9e3779b9u; /* cached at interning (#478) */
        case T_SYM: { Str *s = (Str *)v; return hash_bytes(s->data, s->len) ^ 0x7f4a7c15u; }
        case T_HOST: {
            /* Host value classes hash their first two slots. A nil slot 1
             * contributes nothing. */
            if (!host_value_class_p(v)) {
                return COMPOSITE_HASH;
            }
            const HostObject *o = (const HostObject *)v;
            uint32_t h = cljn_hash(o->slots[0]) ^ 0x5bd1e995u;
            return o->slots[1] == NIL ? h : h * 31u + cljn_hash(o->slots[1]);
        }
        case T_JAVA: return (uint32_t)jvm_hooks.relate(JAVA_HASH, v, NIL); /* hashCode (#601) */
        case T_RATIO: return cljn_hash(((Ratio *)v)->num) * 31u + cljn_hash(((Ratio *)v)->den); /* #912 */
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
 * bits are equal. */
static Value merge_two(uint32_t shift, uint32_t h1, Value k1, Value v1, uint32_t h2, Value k2, Value v2) {
    if (shift >= 32) {
        MColl *c = (MColl *)obj_alloc(sizeof(MColl) + 4 * sizeof(Value), T_MCOLL);
        c->hash = h1; c->n = 2;
        c->pairs[0] = k1; c->pairs[1] = v1; c->pairs[2] = k2; c->pairs[3] = v2;
        return (Value)c;
    }
    int b1 = (h1 >> shift) & 31, b2 = (h2 >> shift) & 31;
    if (b1 == b2) {
        Value sub = merge_two(shift + 5, h1, k1, v1, h2, k2, v2);
        MNode *nn = mnode_alloc(2);
        nn->bitmap = 1u << b1; nn->arr[0] = MNODEKEY; nn->arr[1] = sub;
        return (Value)nn;
    }
    MNode *nn = mnode_alloc(4);
    nn->bitmap = (1u << b1) | (1u << b2);
    if (b1 < b2) { nn->arr[0]=k1; nn->arr[1]=v1; nn->arr[2]=k2; nn->arr[3]=v2; }
    else         { nn->arr[0]=k2; nn->arr[1]=v2; nn->arr[2]=k1; nn->arr[3]=v1; }
    return (Value)nn;
}
/* Path-copy the HAMT subtree `node` at hash level `shift` with `key` mapped to
 * `val`. Sets `*added` to 1 for a new key and 0 when a value was replaced; a
 * collision node is copied with the pair replaced or appended. */
static Value node_assoc(Value node, uint32_t shift, uint32_t hash, Value key, Value val, int *added) {
    if (obj_type(node) == T_MCOLL) {
        MColl *c = (MColl *)node;
        for (int64_t i = 0; i < c->n; i++) if (cljn_equal_raw(c->pairs[2 * i], key)) {
            *added = 0;
            MColl *nc = (MColl *)obj_alloc(sizeof(MColl) + (size_t)(2 * c->n) * sizeof(Value), T_MCOLL);
            nc->hash = c->hash; nc->n = c->n;
            for (int64_t j = 0; j < 2 * c->n; j++) nc->pairs[j] = c->pairs[j];
            nc->pairs[2 * i + 1] = val;
            return (Value)nc;
        }
        *added = 1;
        MColl *nc = (MColl *)obj_alloc(sizeof(MColl) + (size_t)(2 * (c->n + 1)) * sizeof(Value), T_MCOLL);
        nc->hash = c->hash; nc->n = c->n + 1;
        for (int64_t j = 0; j < 2 * c->n; j++) nc->pairs[j] = c->pairs[j];
        nc->pairs[2 * c->n] = key; nc->pairs[2 * c->n + 1] = val;
        return (Value)nc;
    }
    MNode *nd = (MNode *)node;
    uint32_t bit = 1u << ((hash >> shift) & 31);
    int idx = __builtin_popcount(nd->bitmap & (bit - 1));
    int cnt = __builtin_popcount(nd->bitmap);
    if (nd->bitmap & bit) {
        Value k = nd->arr[2 * idx];
        MNode *nn = mnode_alloc(2 * cnt);
        nn->bitmap = nd->bitmap;
        for (int i = 0; i < 2 * cnt; i++) nn->arr[i] = nd->arr[i];
        if (k == MNODEKEY) {
            nn->arr[2 * idx + 1] = node_assoc(nd->arr[2 * idx + 1], shift + 5, hash, key, val, added);
        } else if (cljn_equal_raw(k, key)) {
            *added = 0; nn->arr[2 * idx + 1] = val;
        } else {
            *added = 1;
            Value sub = merge_two(shift + 5, cljn_hash(k), k, nd->arr[2 * idx + 1], hash, key, val);
            nn->arr[2 * idx] = MNODEKEY; nn->arr[2 * idx + 1] = sub;
        }
        return (Value)nn;
    }
    *added = 1;
    MNode *nn = mnode_alloc(2 * (cnt + 1));
    nn->bitmap = nd->bitmap | bit;
    for (int i = 0; i < 2 * idx; i++) nn->arr[i] = nd->arr[i];
    nn->arr[2 * idx] = key; nn->arr[2 * idx + 1] = val;
    for (int i = 2 * idx; i < 2 * cnt; i++) nn->arr[i + 2] = nd->arr[i];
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
/* Cons every HAMT key, value or entry (see hmap_cons_item) into the rooted
 * accumulator at gc_sp - 1. */
static void hmap_cons_walk(Value node, int mode) {
    if (obj_type(node) == T_MCOLL) {
        MColl *c = (MColl *)node;
        for (int64_t i = 0; i < c->n; i++) {
            hmap_cons_item(c->pairs[2 * i], c->pairs[2 * i + 1], mode);
        }
        return;
    }
    MNode *nd = (MNode *)node;
    int cnt = __builtin_popcount(nd->bitmap);
    for (int idx = 0; idx < cnt; idx++) {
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
