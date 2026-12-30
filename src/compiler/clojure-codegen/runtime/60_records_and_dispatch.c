
/*
 * Records, protocol/capability dispatch, and generic collection operations.
 *
 * Protocol entries are process-lifetime allocations keyed by raw method ID and
 * structural type key. The GC treats keys and implementations as permanent
 * roots. A direct-mapped cache in front of the table holds protocol lookup
 * results until the next registration (#1106). Generic collection functions select built-in tags before consulting
 * registered capabilities.
 */
/* Whether a program registered an interface capability (#1366). */
static int host_capabilities_registered = 0;
static Value call_fn3(Value f, Value a, Value b, Value c); /* fwd */

/* A record of `type_name` with the `n` declared fields `keys`, every field nil,
 * no extension entries and no metadata (ADR-0036). GC: the caller roots both;
 * the caller fills the fields before its next allocation, or through
 * cljn_record_set_field. Allocates one object. */
static Record *record_obj(Value type_name, Value keys, int64_t n) {
    Record *r = (Record *)obj_alloc(sizeof(Record) + (size_t)n * sizeof(Value), T_RECORD);
    GC_INIT(r->type_name, type_name);
    GC_INIT(r->keys, keys);
    r->map = NIL;
    r->meta = NIL;
    r->n = n;
    for (int64_t i = 0; i < n; i++) r->vals[i] = NIL;
    return r;
}
/* A record of `type_name` whose declared fields are the keywords of vector
 * `keys`, every field nil until cljn_record_set_field fills it (ADR-0036).
 * ABI: RuntimeAbi::record_alloc. GC: the caller roots both. Allocates one
 * object. O(fields). */
Value cljn_record_alloc(Value type_name, Value keys) {
    return (Value)record_obj(type_name, keys, ((PVec *)keys)->count);
}
/* Set field `i`, a raw index below the field count, of the record that
 * cljn_record_alloc returned. ABI: RuntimeAbi::record_set_field. GC: does not
 * allocate; the store keeps the write barrier, since a field value allocated
 * after the record may leave the record old. */
void cljn_record_set_field(Value record, Value i, Value v) {
    Record *r = (Record *)record;
    GC_WRITE(r, r->vals[(int64_t)i], v);
}
/* A record of `type_name` without declared fields whose entries are all in
 * map `map` (or NIL). The runtime tests build records with it; generated code
 * uses cljn_record_alloc. GC: the caller roots both. Allocates one object. */
Value cljn_make_record(Value type_name, Value map) {
    Record *r = record_obj(type_name, NIL, 0);
    GC_INIT(r->map, map);
    return (Value)r;
}
/* Declared field key `i` of `r`. Precondition: 0 <= i < r->n. Does not
 * allocate. */
static Value record_key(const Record *r, int64_t i) {
    return pv_nth((PVec *)r->keys, i);
}
/* Index of declared field `key` in `r`, or -1 (ADR-0036). The fields are
 * interned keywords, so the comparison is identity, and no other key is a
 * field. Does not allocate. O(fields). */
static int64_t record_field_index(const Record *r, Value key) {
    if (r->n == 0) return -1;
    const PVec *keys = (const PVec *)r->keys;
    if (keys->tail_len == r->n) { /* every key is in the tail node */
        const Value *slots = ((const VNode *)keys->tail)->slots;
        for (int64_t i = 0; i < r->n; i++) {
            if (slots[i] == key) return i;
        }
        return -1;
    }
    for (int64_t i = 0; i < r->n; i++) {
        if (record_key(r, i) == key) return i;
    }
    return -1;
}
/* A copy of record `rec` that shares its fields, extension map and metadata.
 * GC: the caller roots `rec`. Allocates one object. */
static Record *record_copy(Value rec) {
    const Record *src = (const Record *)rec;
    Record *r = record_obj(src->type_name, src->keys, src->n);
    GC_INIT(r->map, src->map);
    GC_INIT(r->meta, src->meta);
    GC_INIT_COPY(r->vals, src->vals, (size_t)src->n * sizeof(Value));
    return r;
}
/* `rec` with extension map `map`, a fresh copy. GC: the caller roots both.
 * Allocates one object. */
static Value record_with_map(Value rec, Value map) {
    cljn_gc_push(map);
    Record *r = record_copy(rec);
    GC_INIT(r->map, gc_stack[gc_sp - 1]);
    cljn_gc_popn(1);
    return (Value)r;
}
/* The number of entries of record `rec`: its fields and extension entries.
 * Does not allocate. */
static int64_t record_count(Value rec) {
    const Record *r = (const Record *)rec;
    return r->n + (r->map == NIL ? 0 : FIX(cljn_count(r->map)));
}
/* The value of `key` in record `rec`, or `nf` when absent. GC: the caller roots
 * `rec`, `key` and `nf`. Does not allocate itself. */
static Value record_get(Value rec, Value key, Value nf) {
    const Record *r = (const Record *)rec;
    int64_t i = record_field_index(r, key);
    if (i >= 0) return r->vals[i];
    if (r->map == NIL) return nf;
    if (nf != NIL && cljn_map_contains(r->map, key) == FALSEV) return nf;
    return cljn_map_get(r->map, key);
}
/* Tagged membership of `key` in record `rec`. Does not allocate. */
static Value record_contains(Value rec, Value key) {
    const Record *r = (const Record *)rec;
    if (record_field_index(r, key) >= 0) return TRUEV;
    return r->map == NIL ? FALSEV : cljn_map_contains(r->map, key);
}
/* `rec` with `key` mapped to `v`: a copy with the field replaced, or with
 * the entry in its extension map (ADR-0036). GC: the caller roots all three.
 * Allocates. */
static Value record_assoc(Value rec, Value key, Value v) {
    int64_t i = record_field_index((const Record *)rec, key);
    if (i < 0) {
        return record_with_map(rec, cljn_assoc(((Record *)rec)->map, key, v));
    }
    Record *r = record_copy(rec);
    GC_INIT(r->vals[i], v);
    return (Value)r;
}
static Value map_conj(Value coll, Value x); /* fwd */
/* A fresh map of every entry of record `rec`, the fields in declaration order
 * and then the extension entries, with the record's metadata (ADR-0036). An
 * array map holds the fields whatever their count, as the field map of a
 * record did before #1177. GC: the caller roots `rec`. Allocates. O(n). */
static Value record_full_map(Value rec) {
    const Record *r = (const Record *)rec;
    Map *m = map_obj(r->n);
    for (int64_t i = 0; i < r->n; i++) {
        GC_INIT(m->kv[2 * i], record_key(r, i));
        GC_INIT(m->kv[2 * i + 1], r->vals[i]);
    }
    Value full = (Value)m;
    if (r->map != NIL) {
        cljn_gc_push(full);
        full = map_conj(full, r->map);
        cljn_gc_popn(1);
    }
    Value *slot = map_meta_slot(full);
    if (slot != NULL && r->meta != NIL) {
        *slot = r->meta;
        GC_DIRTY(full); /* a store through the meta slot alias */
    }
    return full;
}
/* `dissoc` of `key` on record `rec` (ADR-0036): a declared field gives a plain
 * map of the other entries, keeping the metadata, as on the JVM; an extension
 * key gives the record without it; an absent key gives `rec` itself. GC: the
 * caller roots `rec` and `key`. Allocates. */
static Value record_dissoc(Value rec, Value key) {
    const Record *r = (const Record *)rec;
    if (record_field_index(r, key) >= 0) {
        cljn_gc_push(record_full_map(rec));
        Value map = cljn_map_dissoc(gc_stack[gc_sp - 1], key);
        cljn_gc_popn(1);
        return map;
    }
    if (r->map == NIL || cljn_map_contains(r->map, key) == FALSEV) return rec;
    return record_with_map(rec, cljn_map_dissoc(r->map, key));
}
/* The entries (`part` 2), keys (0) or values (1) of record `rec` as a fresh
 * list, or EMPTY: the fields in declaration order, then the extension map's in
 * its own order, as the JVM's record seq (ADR-0036). GC: the caller roots `rec`;
 * the list under construction stays at the shadow-stack top. Allocates n cells,
 * and n vectors for entries. O(n). */
static Value record_part_seq(Value rec, int part) {
    Value map = ((const Record *)rec)->map;
    Value tail = EMPTY;
    if (map != NIL) {
        tail = part == 2 ? map_entry_seq(map) : part == 0 ? cljn_map_keys(map) : cljn_map_vals(map);
    }
    cljn_gc_push(tail == NIL ? EMPTY : tail);
    const Record *r = (const Record *)rec;
    for (int64_t i = r->n - 1; i >= 0; i--) {
        hmap_cons_item(record_key(r, i), r->vals[i], part);
    }
    Value seq = gc_stack[gc_sp - 1];
    cljn_gc_popn(1);
    return seq;
}
/* Whether records `a` and `b` have the same declared fields in the same order.
 * Does not allocate. */
static int record_same_fields(const Record *a, const Record *b) {
    if (a->n != b->n) return 0;
    if (a->keys == b->keys) return 1;
    for (int64_t i = 0; i < a->n; i++) {
        if (record_key(a, i) != record_key(b, i)) return 0;
    }
    return 1;
}
/* Whether extension maps `a` and `b`, each a map or NIL, hold equal entries. */
static int record_extras_equal(Value a, Value b) {
    int64_t na = a == NIL ? 0 : FIX(cljn_count(a));
    int64_t nb = b == NIL ? 0 : FIX(cljn_count(b));
    return na == nb && (na == 0 || cljn_equal_raw(a, b));
}
/* Record equality (ADR-0036): the same type and equal entries. Records with the
 * same fields compare slot by slot without allocating; others compare fresh
 * maps of their entries. GC: the caller roots `a` and `b`. */
static int record_equal(Value a, Value b) {
    const Record *x = (const Record *)a, *y = (const Record *)b;
    if (!cljn_equal_raw(x->type_name, y->type_name)) return 0;
    if (!record_same_fields(x, y)) {
        cljn_gc_push(record_full_map(a));
        cljn_gc_push(record_full_map(b));
        int equal = cljn_equal_raw(gc_stack[gc_sp - 2], gc_stack[gc_sp - 1]);
        cljn_gc_popn(2);
        return equal;
    }
    for (int64_t i = 0; i < x->n; i++) {
        if (!cljn_equal_raw(x->vals[i], y->vals[i])) return 0;
    }
    return record_extras_equal(x->map, y->map);
}
/* The metadata of map or record `x` (#962), which a record's copies keep
 * (ADR-0036), of a symbol (#987) or of a list or cons cell
 * (#978); NIL for any other Value, including the empty list. Does not allocate. */
static Value coll_meta(Value x) {
    if (obj_type(x) == T_SYM) {
        return sym_meta_p((Obj *)x) ? ((MetaSym *)x)->meta : NIL;
    }
    if (obj_type(x) == T_CONS) {
        return cons_meta_p((Obj *)x) ? ((MetaCons *)x)->meta : NIL;
    }
    if (obj_type(x) == T_RECORD) {
        return ((Record *)x)->meta;
    }
    Value *slot = map_meta_slot(x);
    return slot != NULL ? *slot : NIL;
}

/* A copy of array, hash or sorted map `m`, or of hash or sorted set `m`
 * (#1101), sharing its entries, with metadata `meta` (#962). A flat set, which
 * has no metadata slot, becomes a hash set with its members. GC: the caller
 * roots `m` and `meta`. Allocates one object, or a hash set's nodes for a flat
 * set. */
static Value map_with_meta(Value m, Value meta) {
    int type = obj_type(m);
    Value copy;
    if (type == T_MAP) {
        Map *nm = map_obj(((Map *)m)->n);
        GC_INIT_COPY(nm->kv, ((Map *)m)->kv, (size_t)(2 * nm->n) * sizeof(Value));
        copy = (Value)nm;
    } else if (type == T_SET) {
        copy = set_promote(m);
    } else if (type == T_HMAP || type == T_HSET) {
        HMap *nm = hmap_obj(type);
        nm->count = ((HMap *)m)->count;
        GC_INIT(nm->root, ((HMap *)m)->root);
        copy = (Value)nm;
    } else {
        Sorted *nm = sorted_obj(type);
        nm->count = ((Sorted *)m)->count;
        GC_INIT(nm->root, ((Sorted *)m)->root);
        GC_INIT(nm->cmp, ((Sorted *)m)->cmp);
        copy = (Value)nm;
    }
    *map_meta_slot(copy) = meta;
    GC_DIRTY(copy); /* a store through the meta slot alias */
    return copy;
}

/* A map, set (#1101), record, symbol (#987) or list (#978) equal to `x` with
 * metadata `meta` (#962); a record becomes a copy with the metadata (ADR-0036), a symbol becomes a MetaSym copy and a list a MetaCons copy of its
 * first cell. `x` itself when it already has `meta`, and the empty list, which
 * carries no metadata natively. GC: the caller roots `x` and `meta`. Fatal
 * for another Value. */
static Value coll_with_meta(Value x, Value meta) {
    if (coll_meta(x) == meta || x == EMPTY) {
        return x;
    }
    if (obj_type(x) == T_SYM) {
        return sym_with_meta(x, meta);
    }
    if (obj_type(x) == T_CONS) {
        return cons_with_meta(x, meta);
    }
    if (obj_type(x) != T_RECORD) {
        if (map_meta_slot(x) == NULL && obj_type(x) != T_SET) {
            die("with-meta: esperava vetor, mapa, set ou record");
        }
        return map_with_meta(x, meta);
    }
    Record *record = record_copy(x);
    GC_INIT(record->meta, meta);
    return (Value)record;
}

/* Return a record's type-name Value; does not allocate. */
Value cljn_record_type(Value r) { return ((Record *)r)->type_name; }
/* A fresh map of every entry of record `r`, fields first (ADR-0036). GC: the
 * caller roots `r`. Allocates. */
Value cljn_record_map(Value r) { return record_full_map(r); }

/* Entries are process-lifetime malloc allocations and permanent GC roots. */
typedef struct MethodEntry {
    int64_t method_id;
    Value key;
    Value impl;
    struct MethodEntry *next;
} MethodEntry;
static MethodEntry *method_table = NULL;

/* Entries of the protocol lookup cache; a power of two. */
#define PROTOCOL_CACHE_SIZE 1024
/* Entries of one cache set: two ways, the most recently filled first. */
#define PROTOCOL_CACHE_WAYS 2
/* One cached cljn_lookup_protocol result: `impl` for method `method_id` and
 * type key `key`, NIL when none applies. */
typedef struct {
    Value method_id;
    Value key;
    Value impl;
} ProtocolCacheEntry;
/* Two-way set-associative cache in front of the method table (#1106, #1316),
 * compared by key identity: an equal key in another object only misses. A
 * set is two adjacent entries; a miss moves the first to the second and fills
 * the first, so two hot keys of one set no longer evict each other.
 * INVARIANT: an entry whose key is not 0 holds the result of the full lookup
 * since the last cljn_register_method, which empties the cache; an empty entry
 * never matches, as no Value is 0. The class hierarchy that the lookup also
 * reads is static.
 * GC: cached keys and implementations are roots, marked with the method table. */
static ProtocolCacheEntry protocol_cache[PROTOCOL_CACHE_SIZE];

/* The first entry of the cache set of (`method_id`, `key`): the top bits of
 * both words, each multiplied by its own odd constant and combined by xor, so
 * the small consecutive method IDs of one type key spread over different sets.
 * Pure. */
static size_t protocol_cache_slot(Value method_id, Value key) {
    uint64_t mixed = (uint64_t)key * 0x9E3779B97F4A7C15ULL ^ (uint64_t)method_id * 0xC2B2AE3D27D4EB4FULL;
    size_t sets = PROTOCOL_CACHE_SIZE / PROTOCOL_CACHE_WAYS;
    return ((size_t)(mixed >> 55) & (sets - 1)) * PROTOCOL_CACHE_WAYS;
}

/* Return the stable dispatch key for a Value.
 * ABI: fixnum keys must match analyzer key_for and core capability IDs. */
Value cljn_type_key(Value v) {
    if (num_is_int64(v)) return MK_FIX(1000); /* fixnum or boxed Long (ADR-0026) */
    if (IS_BYTE(v)) return MK_FIX(1019); /* java.lang.Byte (#461) */
    if (v == NIL) return MK_FIX(1010);
    if (v == TRUEV || v == FALSEV) return MK_FIX(1011);
    if (v == EMPTY) return MK_FIX(1002);
    switch (obj_type(v)) {
        case T_STR: return MK_FIX(1001);
        case T_CONS: return MK_FIX(1002);
        case T_FN: return MK_FIX(1003);
        case T_KW: return MK_FIX(1004);
        case T_SYM: return MK_FIX(1012);
        case T_SBUILDER: return MK_FIX(1013); /* java.lang.StringBuilder (#324) */
        case T_BIGINT: return MK_FIX(((BigInt *)v)->flavor == BIG_JAVA ? 1022 : 1021); /* ADR-0027 */
        case T_RATIO: return MK_FIX(1023); /* clojure.lang.Ratio (#912) */
        case T_BIGDEC: return MK_FIX(1024); /* java.math.BigDecimal (#914) */
        case T_FLOAT: return MK_FIX(1028); /* java.lang.Double (#1260) */
        case T_REF: return MK_FIX(1029); /* atoms, volatiles, delays: IDeref (#1346) */
        case T_HOST: return ((HostObject *)v)->cls; /* class name symbol (#325) */
        case T_VEC: return MK_FIX(map_entry_p(v) ? 1027 : 1005); /* clojure.lang.MapEntry (#1116) */
        case T_MAP: case T_HMAP: case T_SMAP: return MK_FIX(1006);
        case T_SET: case T_HSET: case T_SSET: return MK_FIX(1007);
        case T_RECORD: return ((Record *)v)->type_name;
        case T_READER: /* class name symbol of a character reader (#1085) */
            return ((Reader *)v)->jclass != NIL ? ((Reader *)v)->jclass : MK_FIX(1099);
    }
    return MK_FIX(1099);
}
/*
 * Register an implementation for the raw method ID and boxed key. Replaces
 * an equal key's implementation in place, or allocates one malloc-owned entry.
 * Entries live until process exit. Empties the protocol lookup cache.
 * Allocation failure is fatal. O(entries).
 * GC: the caller roots key and impl. Only current entries are permanent roots.
 * ABI: counterpart register_method. No returned value.
 */
void cljn_register_method(Value method_id, Value key, Value impl) {
    memset(protocol_cache, 0, sizeof protocol_cache);
    if ((int64_t)method_id <= CORE_CAPABILITY_FIRST_INTERFACE) host_capabilities_registered = 1;
    for (MethodEntry *current = method_table; current; current = current->next) {
        if (current->method_id == (int64_t)method_id && cljn_equal_raw(current->key, key)) {
            current->key = key;
            current->impl = impl;
            return;
        }
    }
    MethodEntry *e = xalloc(sizeof(MethodEntry));
    e->method_id = (int64_t)method_id;
    e->key = key;
    e->impl = impl;
    e->next = method_table;
    method_table = e;
}
/* Look up a registered implementation, returning NIL when absent. O(entries). */
Value cljn_lookup_method(Value method_id, Value key) {
    for (MethodEntry *e = method_table; e; e = e->next)
        if (e->method_id == (int64_t)method_id && cljn_equal_raw(e->key, key)) return e->impl;
    return NIL;
}
/* Protocol dispatch keys with a fallback role (#462). ABI: they match
 * `dispatch_code` in clojure-analyzer/src/type_names.rs. */
enum {
    TYPE_KEY_SEQ = 1002,       /* lists and seqs; seq host classes fall back to it */
    TYPE_KEY_VECTOR = 1005,    /* vectors; map entries fall back to it */
    TYPE_KEY_MAP = 1006,       /* every native map; records fall back to it */
    TYPE_KEY_NIL = 1010,       /* nil, never covered by Object */
    TYPE_KEY_SYMBOL = 1012,    /* symbols; class values fall back to it */
    TYPE_KEY_OBJECT = 1020,    /* extend-type Object: every non-nil value */
    TYPE_KEY_MAP_ENTRY = 1027, /* map entries: MapEntry, AMapEntry (#1116) */
    TYPE_KEY_ENTRY_INTERFACE = 1031, /* IMapEntry, Map$Entry: after the vector key (#1356) */
    TYPE_KEY_CLASS = 1030,     /* java.lang.Class: symbols that are class values (#1349) */
};
/* Host classes of native seqs, which are clojure.lang.ISeq on the JVM (#977).
 * INVARIANT: the same classes that cljn_seqp accepts as host objects. */
static const char *const seq_host_classes[] = {
    "clojure.lang.LazySeq", "clojure.lang.Iterate", "clojure.lang.Repeat"};

/* Whether type key `key` is the class name symbol of a native seq host class.
 * Does not allocate. */
static int seq_class_key_p(Value key) {
    if (obj_type(key) != T_SYM) {
        return 0;
    }
    /* SAFETY: the type tag was checked above; a symbol shares the Str layout. */
    const Str *name = (const Str *)key;
    for (size_t i = 0; i < sizeof seq_host_classes / sizeof *seq_host_classes; i++) {
        const char *cls = seq_host_classes[i];
        if (name->len == strlen(cls) && memcmp(name->data, cls, name->len) == 0) {
            return 1;
        }
    }
    return 0;
}

/* The fallback key that type key `key` tries before `Object`: the
 * `java.util.Map` key for a record (#462), the seq key for a native seq host
 * class (#977), the vector key for a map entry, an APersistentVector on the
 * JVM (#1116), or NIL when there is none. Does not allocate. */
static Value protocol_parent_key(Value key) {
    if (obj_type(key) == T_KW) {
        return MK_FIX(TYPE_KEY_MAP);
    }
    if (key == MK_FIX(TYPE_KEY_MAP_ENTRY)) {
        return MK_FIX(TYPE_KEY_VECTOR);
    }
    if (seq_class_key_p(key)) {
        return MK_FIX(TYPE_KEY_SEQ);
    }
    if (key == MK_FIX(TYPE_KEY_CLASS)) {
        return MK_FIX(TYPE_KEY_SYMBOL);
    }
    return NIL;
}

/* Whether symbol `v` is a class value, as the core's `__cljn-class-value?`
 * decides (#1349): unqualified, with a last dotted segment that starts with an
 * ASCII upper-case letter, such as `java.lang.String`. Does not allocate.
 * O(length of the symbol). */
static int class_symbol_p(Value v) {
    const Str *s = (const Str *)v;
    size_t dot = s->len;
    for (size_t i = 0; i < s->len; i++) {
        if (s->data[i] == '/') {
            return 0;
        }
        if (s->data[i] == '.') {
            dot = i;
        }
    }
    return dot + 1 < s->len && s->data[dot + 1] >= 'A' && s->data[dot + 1] <= 'Z';
}

/* The protocol dispatch key of `v` (#1349): cljn_type_key's, except that a
 * class value (class_symbol_p) has the java.lang.Class key, whose parent key
 * is the Symbol one, so a protocol extended to Class reaches class values
 * first, as on the JVM, where they are Classes. Does not allocate.
 * ABI: counterpart `protocol_key` in clojure-codegen/src/runtime_abi.rs. */
Value cljn_protocol_key(Value v) {
    Value key = cljn_type_key(v);
    if (key == MK_FIX(TYPE_KEY_SYMBOL) && class_symbol_p(v)) {
        return MK_FIX(TYPE_KEY_CLASS);
    }
    return key;
}
static Value protocol_ancestor_impl(Value method_id, Value key); /* fwd (105) */
static Value protocol_fallback_impl(Value method_id, Value key);

/* The implementation of method `method_id` for type key `key` through the
 * method table: the exact key, then the fallbacks of cljn_lookup_protocol.
 * Does not allocate. O(entries), or O(ancestors * entries). */
static Value protocol_resolve(Value method_id, Value key) {
    Value impl = cljn_lookup_method(method_id, key);
    if (impl != NIL || key == MK_FIX(TYPE_KEY_NIL)) {
        return impl;
    }
    return protocol_fallback_impl(method_id, key);
}

/*
 * Look up the protocol implementation of method `method_id` for type key `key`
 * (from cljn_type_key), as the JVM resolves extend-protocol (#462): the exact
 * key first; for a record without its own implementation, the `java.util.Map`
 * one, as records are maps, and for a lazy, iterate or repeat seq the
 * `clojure.lang.ISeq` one (#977); for a map entry the vector one, then the
 * `IMapEntry`/`Map$Entry` one (#1356); for a host class, the one of its nearest
 * ancestor class (#1056); then, for any key but nil's, the `Object` one.
 * Returns NIL when none applies. Multimethods and core capabilities keep the
 * exact cljn_lookup_method. Does not allocate. O(1) when the result is in the
 * protocol cache (#1106); otherwise O(entries), or O(ancestors * entries) when
 * a host class falls back to an ancestor, and the result fills the first
 * entry of its set.
 * ABI: counterpart `lookup_protocol` in clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_lookup_protocol(Value method_id, Value key) {
    ProtocolCacheEntry *set = &protocol_cache[protocol_cache_slot(method_id, key)];
    if (set[0].key == key && set[0].method_id == method_id) {
        return set[0].impl;
    }
    if (set[1].key == key && set[1].method_id == method_id) {
        return set[1].impl;
    }
    Value impl = protocol_resolve(method_id, key);
    set[1] = set[0];
    set[0] = (ProtocolCacheEntry){method_id, key, impl};
    return impl;
}

/* The implementation of core capability `capability`, a raw CORE_* ID, that
 * a `reify` of a `clojure.lang` interface or `Object` method registered for
 * the class of host object `v` (#1366), or NIL for any other value. O(1), and
 * no lookup at all until a program registers such a capability, so built-in
 * host objects such as lazy seqs pay one branch. Does not allocate. */
static Value host_capability(Value v, Value capability) {
    if (!host_capabilities_registered || obj_type(v) != T_HOST) return NIL;
    return cljn_lookup_protocol(capability, cljn_type_key(v));
}

/*
 * `(__cljn-capability x id)`: host_capability of `x` for the capability whose
 * ID is the fixnum `id`, as the compiled core's `deref`, `meta` and
 * `with-meta` consult it. Does not allocate.
 * ABI: counterpart `capability` in clojure-codegen/src/runtime_abi.rs; the
 * IDs match clojure-analyzer/src/core_interfaces.rs.
 */
Value cljn_capability(Value v, Value id) {
    return IS_FIX(id) ? host_capability(v, (Value)FIX(id)) : NIL;
}

/* The fallbacks of cljn_lookup_protocol after the exact key: the parent key,
 * the map entry interfaces for an entry, which the JVM tries after its
 * APersistentVector superclass (#1356), the nearest ancestor class and Object.
 * Kept out of line so the exact-key path saves no extra registers (#1056).
 * Does not allocate. */
__attribute__((noinline)) static Value protocol_fallback_impl(Value method_id, Value key) {
    Value impl;
    Value parent = protocol_parent_key(key);
    if (parent != NIL) {
        impl = cljn_lookup_method(method_id, parent);
        if (impl != NIL) {
            return impl;
        }
    }
    if (key == MK_FIX(TYPE_KEY_MAP_ENTRY)) {
        impl = cljn_lookup_method(method_id, MK_FIX(TYPE_KEY_ENTRY_INTERFACE));
        if (impl != NIL) {
            return impl;
        }
    }
    impl = protocol_ancestor_impl(method_id, key);
    if (impl != NIL) {
        return impl;
    }
    return cljn_lookup_method(method_id, MK_FIX(TYPE_KEY_OBJECT));
}
/* Compiled-core function that throws the exception of a protocol method
 * without an implementation for its receiver (#1057), or 0 before the core
 * installs it. GC: a permanent root once installed, marked with the method
 * table. */
static Value no_method_hook = 0;

/*
 * `(__cljn-no-method-hook! f)`: installs `f`, a two-argument function, as the
 * thrower cljn_no_method calls; returns nil. Does not allocate.
 * ABI: counterpart `set_no_method_hook` in clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_set_no_method_hook(Value f) {
    no_method_hook = f;
    return NIL;
}

CLJN_INTERNAL Value call_fn2(Value f, Value a, Value b); /* fwd (100_exceptions.c) */

/* Throw the type error of `receiver` through the installed hook, which receives
 * `missing`, the JVM message up to the receiver's class name, and `receiver`.
 * Before installation, or if the hook returns, the call is fatal with the
 * Portuguese diagnostic `fatal`. GC: roots both operands while the hook runs;
 * the throw unwinds the shadow stack. Does not return. */
static void type_error_through_hook(Value missing, Value receiver, const char *fatal) {
    if (no_method_hook != 0) {
        cljn_gc_push(missing);
        cljn_gc_push(receiver);
        call_fn2(no_method_hook, missing, receiver);
    }
    die(fatal);
}

/*
 * Throw the exception of calling a protocol method on `receiver`, which has no
 * implementation: the installed hook receives `missing`, the JVM message up to
 * the receiver's class name, and `receiver`, and throws the catchable
 * IllegalArgumentException (#1057). Before installation, or if the hook
 * returns, the call is fatal. GC: roots both operands while the hook runs; the
 * throw unwinds the shadow stack. Does not return.
 * ABI: counterpart `no_method` in clojure-codegen/src/runtime_abi.rs.
 */
void cljn_no_method(Value missing, Value receiver) {
    type_error_through_hook(missing, receiver, "protocolo não implementado para o tipo");
}

/* Throw the JVM's catchable type error of `receiver` whose message starts with
 * the NUL-terminated `missing` (#1061): the hook names the receiver's class
 * after it, as an UnsupportedOperationException for the `nth` prefix and an
 * IllegalArgumentException otherwise. Before the core installs the hook the
 * call is fatal with `fatal`. Allocates the message string.
 * GC: the caller need not root `receiver`; it is rooted across the allocation.
 * Does not return. */
static void throw_type_error(const char *missing, Value receiver, const char *fatal) {
    cljn_gc_push(receiver);
    Value message = cljn_str_from(missing, (long)strlen(missing));
    cljn_gc_popn(1);
    type_error_through_hook(message, receiver, fatal);
}

/* JVM message prefix of a seq coercion of a value that is not seqable. */
static const char NOT_SEQABLE_PREFIX[] = "Don't know how to create ISeq from: ";
/* JVM message prefix of `nth` on a value that is neither indexed nor sequential. */
static const char NTH_UNSUPPORTED_PREFIX[] = "nth not supported on this type: ";
/* JVM message prefix of `count` on a scalar, which is not countable (#1063). */
static const char COUNT_UNSUPPORTED_PREFIX[] = "count not supported on this type: ";
/* Mark the type key and implementation of every protocol method entry and
 * protocol cache entry (#1106), and the installed missing-method hook. */
static void gc_mark_method_table(void) {
    for (MethodEntry *e = method_table; e; e = e->next) {
        gc_mark(e->key);
        gc_mark(e->impl);
    }
    for (size_t i = 0; i < PROTOCOL_CACHE_SIZE; i++) {
        if (protocol_cache[i].key != 0) {
            gc_mark(protocol_cache[i].key);
            gc_mark(protocol_cache[i].impl);
        }
    }
    if (no_method_hook != 0) {
        gc_mark(no_method_hook);
    }
}

Value cljn_contains(Value coll, Value key);
/* Item `i` of byte array `b` as a signed java.lang.Byte immediate (#452), or
 * MNOTFOUND out of range, as RT reads a Java array (#596). Does not allocate. */
static Value bytes_at(Value b, int64_t i) {
    const Bytes *x = (const Bytes *)b;
    return i >= 0 && i < x->len ? MK_BYTE(x->data[i]) : MNOTFOUND;
}
/* Generic associative lookup; returns NIL for absent keys or unsupported types. */
Value cljn_get(Value coll, Value key) {
    switch (obj_type(coll)) {
        case T_RECORD: return record_get(coll, key, NIL);
        case T_MAP: case T_HMAP: return cljn_map_get(coll, key);
        case T_VEC: {
            PVec *v = (PVec *)coll;
            if (IS_FIX(key)) { int64_t i = FIX(key); if (i >= 0 && i < v->count) return pv_nth(v, i); }
            return NIL;
        }
        case T_SET: return set_member((Vec *)coll, key) ? key : NIL;
        case T_HSET: return (node_get(((HMap *)coll)->root, 0, cljn_hash(key), key) != MNOTFOUND) ? key : NIL;
        case T_SMAP: return cljn_sorted_get(coll, key);
        case T_SSET: return (tn_get(((Sorted *)coll)->root, ((Sorted *)coll)->cmp, key) != MNOTFOUND) ? key : NIL;
        case T_TVEC: { PVec *tv = (PVec *)coll; if (IS_FIX(key)) { int64_t i = FIX(key); if (i >= 0 && i < tv->count) return pv_nth(tv, i); } return NIL; }
        case T_TBOX: return cljn_get(((TBox *)coll)->inner, key);
        case T_STR: {
            Value c = IS_FIX(key) ? str_unit_at((Str *)coll, FIX(key)) : MNOTFOUND;
            return c == MNOTFOUND ? NIL : c;
        }
        case T_BYTES: {
            Value b = IS_FIX(key) ? bytes_at(coll, FIX(key)) : MNOTFOUND;
            return b == MNOTFOUND ? NIL : b;
        }
        case T_JAVA: return java_collection(JAVA_GET, coll, key, NIL);
        case T_HOST: {
            Value lookup = host_capability(coll, CORE_LOOKUP);
            if (lookup != NIL) return call_fn2(lookup, coll, key); /* ILookup.valAt (#1366) */
            return host_reader_get(coll, key, NIL);
        }
        default: return NIL;
    }
}
/* Tagged key/index membership of a native collection, or MNODEKEY for a
 * receiver without native support. Does not allocate. */
static Value contains_native(Value coll, Value key) {
    switch (obj_type(coll)) {
        case T_RECORD: return record_contains(coll, key);
        case T_MAP: case T_HMAP: return cljn_map_contains(coll, key);
        case T_SET: case T_HSET: return cljn_set_contains(coll, key);
        case T_SMAP: case T_SSET: return cljn_sorted_contains(coll, key);
        case T_VEC: { PVec *v = (PVec *)coll; return b2v(IS_FIX(key) && FIX(key) >= 0 && FIX(key) < v->count); }
        case T_TBOX: return cljn_contains(((TBox *)coll)->inner, key);
        case T_TVEC: { PVec *tv = (PVec *)coll; return b2v(IS_FIX(key) && FIX(key) >= 0 && FIX(key) < tv->count); }
        case T_STR: return b2v(IS_FIX(key) && str_unit_at((Str *)coll, FIX(key)) != MNOTFOUND);
        case T_BYTES: return b2v(IS_FIX(key) && bytes_at(coll, FIX(key)) != MNOTFOUND);
        default: return MNODEKEY;
    }
}
/* Return tagged boolean key/index membership across supported collections; a
 * Java handle asks the object (#600), other values are false. */
Value cljn_contains(Value coll, Value key) {
    Value present = contains_native(coll, key);
    if (present != MNODEKEY) {
        return present;
    }
    return obj_type(coll) == T_JAVA ? java_collection(JAVA_CONTAINS, coll, key, NIL) : FALSEV;
}
/*
 * Associative lookup returning `nf` when `key` is absent: `(get coll key nf)`.
 *
 * Accepts every receiver of cljn_get/cljn_contains. A present key with nil or
 * false returns that value. Unsupported receivers return nf.
 * A Java handle asks the object, as RT.getFrom does (#600): that path roots
 * its inputs and may allocate the result or throw. Native receivers do not
 * allocate and never throw.
 * ABI: counterpart `p_get_or` in clojure-codegen/src/runtime_abi.rs (ternary).
 * Complexity: two lookups of the receiver's cljn_get cost.
 */
Value cljn_get_or(Value coll, Value key, Value nf) {
    if (obj_type(coll) == T_HOST) {
        Value lookup = host_capability(coll, CORE_LOOKUP_OR);
        if (lookup != NIL) return call_fn3(lookup, coll, key, nf); /* ILookup.valAt (#1366) */
        return host_reader_get(coll, key, nf);
    }
    Value present = contains_native(coll, key);
    if (present == TRUEV) {
        return cljn_get(coll, key);
    }
    if (present == MNODEKEY && obj_type(coll) == T_JAVA) {
        return java_collection(JAVA_GET, coll, key, nf);
    }
    return nf;
}
/* Lookup in a checked flat map with a compiler-proven interned keyword.
 * Keyword equality is pointer equality; no type dispatch is needed for entries.
 * Does not allocate, O(n). Missing keys return the caller's fallback. */
static Value keyword_map_get(const Map *map, Value key, Value fallback) {
    for (int64_t i = 0; i < map->n; i++) {
        if (map->kv[2 * i] == key) {
            return map->kv[2 * i + 1];
        }
    }
    return fallback;
}

/* Literal-key get. ABI: RuntimeAbi::p_get_keyword. The compiler guarantees that
 * key is an interned keyword. GC: the caller roots coll and key for the generic
 * fallback, which may call the JVM bridge. */
Value cljn_get_keyword(Value coll, Value key) {
    int type = obj_type(coll);
    if (type == T_MAP) {
        return keyword_map_get((Map *)coll, key, NIL);
    }
    if (type == T_RECORD) {
        return record_get(coll, key, NIL);
    }
    return cljn_get(coll, key);
}

/* Literal-key get with explicit fallback. ABI: RuntimeAbi::p_get_keyword_or.
 * GC: the caller roots coll, key and fallback across the generic fallback. */
Value cljn_get_keyword_or(Value coll, Value key, Value fallback) {
    int type = obj_type(coll);
    if (type == T_MAP) {
        return keyword_map_get((Map *)coll, key, fallback);
    }
    if (type == T_RECORD) {
        return record_get(coll, key, fallback);
    }
    return cljn_get_or(coll, key, fallback);
}
Value cljn_conj_bang(Value t, Value x);          /* fwd (70_transients.c) */
Value cljn_assoc_bang(Value t, Value k, Value v); /* fwd */
Value cljn_emptyp(Value v); /* fwd (80_core_operations.c) */

Value cljn_assoc(Value coll, Value k, Value v); /* fwd */

/* Associate entry `e`, a `[k v]` vector, into hash, array or sorted map or
 * record `coll` (#1231). Another value is fatal. GC: the caller roots `coll`
 * and `e`, which keeps `k` and `v` reachable; allocates. */
static Value map_conj_entry(Value coll, Value e) {
    if (obj_type(e) != T_VEC || ((PVec *)e)->count != 2) {
        die("conj em mapa requer [k v]");
    }
    Value k = pv_nth((PVec *)e, 0);
    Value v = pv_nth((PVec *)e, 1);
    switch (obj_type(coll)) {
        case T_SMAP: return cljn_sorted_assoc(coll, k, v);
        case T_RECORD: return cljn_assoc(coll, k, v);
        default: return cljn_map_assoc(coll, k, v);
    }
}

/*
 * conj `x` onto map or record `coll` as APersistentMap.cons does (#957,
 * #1231): a `[k v]` vector adds one entry, nil returns `coll`, a map or record
 * adds all its entries, and any other value is read as a sequence of `[k v]` entries (realizing a lazy one).
 * Differs from the JVM: map entries are vectors natively, so a sequence of plain
 * pair vectors is accepted where the JVM throws ClassCastException.
 * GC: the caller roots `coll` and `x`; the accumulator and the remaining entries
 * stay rooted across each association, and each entry is reachable from them.
 * A non-pair entry or a non-sequence is fatal. O(n) associations.
 */
static Value map_conj(Value coll, Value x) {
    if (x == NIL) {
        return coll;
    }
    int t = obj_type(x);
    if (t == T_VEC) {
        return map_conj_entry(coll, x);
    }
    int is_map = t == T_MAP || t == T_HMAP || t == T_SMAP || t == T_RECORD;
    cljn_gc_push(coll);
    cljn_gc_push(is_map ? map_entry_seq(x) : x);
    while (cljn_emptyp(gc_stack[gc_sp - 1]) == FALSEV) {
        Value e = cljn_first(gc_stack[gc_sp - 1]);
        gc_stack[gc_sp - 2] = map_conj_entry(gc_stack[gc_sp - 2], e);
        gc_stack[gc_sp - 1] = cljn_rest(gc_stack[gc_sp - 1]);
    }
    Value result = gc_stack[gc_sp - 2];
    cljn_gc_popn(2);
    return result;
}

/*
 * Add `x` according to the collection's semantics.
 *
 * May allocate. Transient receivers are mutated only on the analyzer's unique
 * threading path. An unsupported receiver throws the JVM's ClassCastException
 * (#1063).
 */
Value cljn_conj(Value coll, Value x) {
    switch (obj_type(coll)) {
        case T_VEC: return cljn_vec_conj(coll, x);
        /* INVARIANT: analyzer linearity proves transient receiver uniqueness. */
        case T_TVEC: case T_TBOX: return cljn_conj_bang(coll, x);
        case T_SET: case T_HSET: return cljn_set_conj(coll, x);
        case T_SSET: return cljn_sorted_set_conj(coll, x);
        case T_CONS: return cljn_cons(x, coll);
        case T_HOST:
            if (host_lazy_p(coll) || host_iterate_p(coll)) return cljn_cons(x, coll);
            if (host_queue_p(coll)) {
                return host_queue_conj(coll, x);
            }
            die_cast("clojure.lang.IPersistentCollection", NULL, coll, "conj: coleção não suportada");
            return coll;
        case T_MAP: case T_HMAP: case T_SMAP: case T_RECORD:
            return map_conj(coll, x);
        default:
            if (coll == EMPTY || coll == NIL) return cljn_cons(x, EMPTY);
            die_cast("clojure.lang.IPersistentCollection", NULL, coll, "conj: coleção não suportada");
            return coll;
    }
}
/* Associate one key/value pair through built-in or registered capability.
 * NIL creates a map. An unsupported receiver throws the JVM's
 * ClassCastException (#1063). */
Value cljn_assoc(Value coll, Value k, Value v) {
    switch (obj_type(coll)) {
        case T_RECORD: return record_assoc(coll, k, v);
        case T_MAP: case T_HMAP: return cljn_map_assoc(coll, k, v);
        case T_SMAP: return cljn_sorted_assoc(coll, k, v);
        case T_VEC: return cljn_vec_assoc(coll, k, v);
        case T_TVEC: case T_TBOX: return cljn_assoc_bang(coll, k, v);
        default:
            if (coll == NIL) { Value m = cljn_map_alloc(0); return cljn_map_assoc(m, k, v); }
            /* Fall back to a nominal-type capability. */
            {
                Value impl = cljn_lookup_method(CORE_ASSOC_ONE, cljn_type_key(coll));
                if (impl != NIL) return call_fn3(impl, coll, k, v);
            }
            die_cast("clojure.lang.Associative", NULL, coll, "assoc: receptor sem suporte");
            return coll;
    }
}
/* Walk a list or lazy seq to the requested index, realizing only needed cells.
 * The caller roots coll. Return MNOTFOUND when out of bounds. */
static Value nth_seq(Value coll, int64_t i) {
    if (i < 0) return MNOTFOUND;
    for (;;) {
        coll = host_seq_cell(coll);
        if (host_repeat_p(coll)) return ((HostObject *)coll)->slots[0];
        if (obj_type(coll) != T_CONS) return MNOTFOUND;
        if (i-- == 0) return ((Cons *)coll)->head;
        coll = ((Cons *)coll)->tail;
    }
}
/* Built-in indexed lookup returns element, MNOTFOUND, or unsupported sentinel. */
static Value nth_builtin(Value coll, int64_t i) {
    if (coll == EMPTY) return MNOTFOUND;
    switch (obj_type(coll)) {
        case T_VEC: { PVec *v = (PVec *)coll; return (i >= 0 && i < v->count) ? pv_nth(v, i) : MNOTFOUND; }
        case T_TVEC: { PVec *tv = (PVec *)coll; return (i >= 0 && i < tv->count) ? pv_nth(tv, i) : MNOTFOUND; }
        case T_STR: return str_unit_at((Str *)coll, i);
        case T_BYTES: return bytes_at(coll, i);
        case T_CONS: return nth_seq(coll, i);
        case T_HOST:
            if (host_lazy_p(coll) || host_iterate_p(coll)) return nth_seq(coll, i);
            if (host_object_array_p(coll)) return nth_builtin(host_object_array_items(coll), i);
            break;
    }
    return MNODEKEY;
}
/* Throw the JVM's catchable exception of `(nth coll i)` past the bounds (#966):
 * StringIndexOutOfBoundsException with the JDK message for a string,
 * ArrayIndexOutOfBoundsException without a message for a byte or object array,
 * and IndexOutOfBoundsException without a message otherwise. Allocates the
 * exception; the caller roots `coll`. Does not return. */
static void nth_out_of_bounds(Value coll, int64_t i) {
    if (obj_type(coll) == T_STR) {
        const Str *s = (const Str *)coll;
        char msg[96];
        snprintf(msg, sizeof msg, "Index %lld out of bounds for length %lld", (long long)i,
                 (long long)str_units_before(s, s->len));
        host_exception("java.lang.StringIndexOutOfBoundsException", msg);
    }
    int array = obj_type(coll) == T_BYTES || host_object_array_p(coll);
    host_exception(array ? "java.lang.ArrayIndexOutOfBoundsException"
                         : "java.lang.IndexOutOfBoundsException", NULL);
}

/* `nth` of StringBuilder `sb`, a CharSequence (#1293): unit `idx` of a snapshot
 * of its text, as String's; past the bounds `nf` when `has_default`, else the
 * String's StringIndexOutOfBoundsException, as the JVM's charAt throws. GC: the
 * caller roots `sb`; the snapshot is rooted across the lookup. O(length). */
static Value sb_nth(Value sb, Value idx, Value nf, int has_default) {
    Value text = cljn_sb_to_string(sb);
    cljn_gc_push(text);
    Value r = has_default ? cljn_nth_or(text, idx, nf) : cljn_nth(text, idx);
    cljn_gc_popn(1);
    return r;
}

/* Indexed lookup. An index past the bounds throws the JVM's exception (#966);
 * a non-integer index or an unsupported receiver is fatal. A Java handle is
 * indexed by the bridge (#600); one without an indexed interface throws the
 * catchable :jvm-unsupported-operation (#602). */
Value cljn_nth(Value coll, Value idx) {
    if (!IS_FIX(idx)) die("nth: índice deve ser inteiro");
    if (coll == NIL) return NIL;
    if (obj_type(coll) == T_SBUILDER) return sb_nth(coll, idx, NIL, 0);
    int64_t i = FIX(idx);
    Value r = nth_builtin(coll, i);
    if (r == MNODEKEY && obj_type(coll) == T_JAVA) r = java_collection(JAVA_NTH, coll, idx, MNOTFOUND);
    if (r == MNOTFOUND) {
        nth_out_of_bounds(coll, i);
    }
    if (r != MNODEKEY) {
        return r;
    }
    Value impl = cljn_lookup_method(CORE_NTH, cljn_type_key(coll));
    if (impl != NIL) return call_fn2(impl, coll, idx);
    throw_type_error(NTH_UNSUPPORTED_PREFIX, coll, "nth: receptor não indexado nem sequencial");
    return NIL;
}
/* Indexed lookup returning `nf` only for a valid out-of-bounds index. */
Value cljn_nth_or(Value coll, Value idx, Value nf) {
    if (!IS_FIX(idx)) die("nth: índice deve ser inteiro");
    if (coll == NIL) return nf;
    if (obj_type(coll) == T_SBUILDER) return sb_nth(coll, idx, nf, 1);
    int64_t i = FIX(idx);
    Value r = nth_builtin(coll, i);
    if (r == MNODEKEY && obj_type(coll) == T_JAVA) return java_collection(JAVA_NTH, coll, idx, nf);
    if (r != MNODEKEY) return (r == MNOTFOUND) ? nf : r;
    Value impl = cljn_lookup_method(CORE_NTH_OR, cljn_type_key(coll));
    if (impl != NIL) return call_fn3(impl, coll, idx, nf);
    throw_type_error(NTH_UNSUPPORTED_PREFIX, coll, "nth: receptor não indexado nem sequencial");
    return nf;
}

/* `(fn? x)`: tagged true for function objects. Pure; does not allocate.
 * ABI: counterpart `fnp` in clojure-codegen/src/runtime_abi.rs (issue #290). */
Value cljn_fnp(Value x) { return b2v(obj_type(x) == T_FN); }

/* `(sorted? x)`: tagged true for sorted maps and sets. Pure; does not allocate.
 * ABI: counterpart `sortedp` in clojure-codegen/src/runtime_abi.rs (issue #290). */
Value cljn_sortedp(Value x) { return b2v(obj_type(x) == T_SMAP || obj_type(x) == T_SSET); }

/* `(set? x)`: tagged true for hashed and sorted sets. Pure; does not allocate.
 * ABI: counterpart `setp` in clojure-codegen/src/runtime_abi.rs (issue #308). */
Value cljn_setp(Value x) {
    int type = obj_type(x);
    return b2v(type == T_SET || type == T_HSET || type == T_SSET);
}

/*
 * `(satisfies? P x)`: tagged true when the runtime type of `x` (nil, a builtin
 * type or a record) has an implementation of method `method_id`, the first method
 * of protocol P, as registered by extend-type/extend-protocol/defrecord, including
 * the `java.util.Map` and `Object` fallbacks of cljn_lookup_protocol (#462).
 *
 * `method_id` is a tagged fixnum emitted by the analyzer. Does not allocate.
 * ABI: counterpart `satisfies` in clojure-codegen/src/runtime_abi.rs (issue #290).
 */
Value cljn_satisfies(Value method_id, Value x) {
    return b2v(cljn_lookup_protocol(FIX(method_id), cljn_protocol_key(x)) != NIL);
}

/*
 * INVARIANT: `gensym_counter` is the only state of `gensym`; it starts at 0 and
 * only increases, so every number it returns is unique within one process.
 */
static int64_t gensym_counter = 0;

/* The next number for `gensym`, as a tagged fixnum. Single-threaded runtime.
 * ABI: counterpart `gensym_next` in clojure-codegen/src/runtime_abi.rs (#290). */
Value cljn_gensym_next(void) { return MK_FIX(++gensym_counter); }
