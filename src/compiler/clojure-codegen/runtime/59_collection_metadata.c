/*
 * Metadata wrappers for persistent collections, symbols and lists.
 *
 * The wrappers share element storage and remain in the core runtime module.
 * Per-function contracts describe allocation and rooting; this fragment
 * introduces no public ABI entry point.
 */
/* A record's copy that keeps its fields, extension map and metadata
 * (ADR-0036); defined in 60_records_and_dispatch.c. */
static Record *record_copy(Value rec); /* fwd (60_records_and_dispatch.c) */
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

