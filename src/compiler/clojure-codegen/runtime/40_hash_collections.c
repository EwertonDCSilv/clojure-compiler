/*
 * Hash sets and maps.
 *
 * Small collections use insertion-ordered flat arrays. Maps and sets promote
 * after MAP_ARRAY_MAX entries to a persistent bitmap-indexed HAMT with explicit
 * collision nodes. Updates path-copy affected nodes.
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
/* Allocate an array map of `n` pairs without metadata (#962); the caller fills
 * `kv` before the next allocation. May collect. */
static Map *map_obj(int64_t n) {
    Map *m = (Map *)obj_alloc(sizeof(Map) + (size_t)(2 * n) * sizeof(Value), T_MAP);
    m->n = n;
    m->meta = NIL;
    return m;
}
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
