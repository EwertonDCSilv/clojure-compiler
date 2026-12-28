/*
 * Generic sequence observation and traversal.
 *
 * Owns empty?, first, rest, seq and count, including byte/object-array views
 * and lazy, host and Java sequence adapters. Per-function contracts retain
 * their existing rooting, allocation and failure behavior. This fragment
 * belongs to the core runtime module and preserves the existing ABI.
 */
/* Length of a checked native object array. Its storage is a private TVec. */
static int64_t object_array_size(Value v) {
    return ((TVec *)host_object_array_items(v))->count;
}

/* Return tagged emptiness for supported collections; unsupported values are false.
 * May realize a lazy seq or ask a Java handle (#600). The caller roots v. */
Value cljn_emptyp(Value v) {
    if (obj_type(v) == T_CONS) {
        return FALSEV;
    }
    if (host_eduction_p(v)) v = host_eduction_seq(v);
    v = host_lazy_force(v);
    if (v == EMPTY || v == NIL) return TRUEV;
    if (host_object_array_p(v)) return b2v(object_array_size(v) == 0);
    if (host_queue_p(v)) {
        v = host_queue_items(v); /* a PersistentQueue reads its items (#363) */
    }
    switch (obj_type(v)) {
        case T_STR: return b2v(((Str *)v)->len == 0);
        case T_SBUILDER: return b2v(((StrBuilder *)v)->len == 0); /* a CharSequence (#1293) */
        case T_SET: return b2v(((Vec *)v)->len == 0);
        case T_HSET: return b2v(((HMap *)v)->count == 0);
        case T_VEC: return b2v(((PVec *)v)->count == 0);
        case T_MAP: return b2v(((Map *)v)->n == 0);
        case T_HMAP: return b2v(((HMap *)v)->count == 0);
        case T_SMAP: case T_SSET: return b2v(((Sorted *)v)->count == 0);
        case T_RECORD: return b2v(FIX(cljn_count(v)) == 0);
        case T_BYTES: return b2v(((Bytes *)v)->len == 0);
        case T_JAVA: return java_collection(JAVA_EMPTY, v, NIL, NIL);
    }
    return FALSEV;
}
/* The first item of byte array `v` as a signed java.lang.Byte immediate
 * (#452), or NIL when empty. Does not allocate. */
static Value bytes_first(Value v) {
    const Bytes *b = (const Bytes *)v;
    return b->len > 0 ? MK_BYTE(b->data[0]) : NIL;
}
/*
 * The items of byte array `v` after the first, as a new list of signed
 * java.lang.Byte immediates (#452), or EMPTY.
 * GC: the caller roots `v`; the list under construction stays rooted across
 * each cons allocation, and its items are immediates. O(n) cells.
 */
static Value bytes_rest(Value v) {
    Value acc = EMPTY;
    cljn_gc_push(acc);
    for (int64_t i = ((Bytes *)v)->len - 1; i >= 1; i--) {
        acc = cljn_cons(MK_BYTE(((Bytes *)v)->data[i]), acc);
        gc_stack[gc_sp - 1] = acc;
    }
    cljn_gc_popn(1);
    return acc;
}
/* First element of a native array, which may be nil even when nonempty. */
static Value object_array_first(Value v) {
    return object_array_size(v) == 0 ? NIL : cljn_nth(host_object_array_items(v), MK_FIX(0));
}

/* Snapshot the remaining array items into a list. The caller roots the
 * array, which traces its storage; the partial list has its own root. */
static Value object_array_rest(Value v) {
    Value items = host_object_array_items(v);
    Value acc = EMPTY;
    cljn_gc_push(acc);
    for (int64_t i = object_array_size(v) - 1; i >= 1; i--) {
        acc = cljn_cons(cljn_nth(items, MK_FIX(i)), acc);
        gc_stack[gc_sp - 1] = acc;
    }
    cljn_gc_popn(1);
    return acc;
}

static Value first_general(Value v); /* fwd */
/*
 * Return the first item of a supported sequence or NIL when empty.
 *
 * A string yields its first UTF-16 unit (#216, #322); a map or record its first `[k v]`
 * entry in `keys` order (#316); a byte array its first signed Byte (#452). Hash-set order follows its internal traversal.
 * A Java Iterable or Map handle yields its first element or `[k v]` entry
 * through the bridge (#599); another handle throws :jvm-unsupported-operation.
 * Other invalid receivers are fatal. May allocate while materializing a hash, sorted,
 * map or record view; `v` must be rooted by the caller. An infinite repeat
 * (#415) yields its value.
 */
Value cljn_first(Value v) {
    if (obj_type(v) == T_CONS) {
        return ((Cons *)v)->head;
    }
    return first_general(v);
}
/* cljn_first of a value that is not a cons cell. Out of line so the cons path
 * of cljn_first saves no registers and sets no stack guard (#1375). */
static __attribute__((noinline)) Value first_general(Value v) {
    if (obj_type(v) == T_SBUILDER) return cljn_first(cljn_seq(v)); /* #1293 */
    v = host_seq_cell(v);
    if (host_object_array_p(v)) return object_array_first(v);
    if (v == EMPTY || v == NIL) return NIL;
    if (host_repeat_p(v)) {
        return ((HostObject *)v)->slots[0];
    }
    if (host_queue_p(v)) {
        v = host_queue_items(v); /* a PersistentQueue reads its items (#363) */
    }
    switch (obj_type(v)) {
        case T_CONS: return ((Cons *)v)->head;
        case T_SET: { Vec *x = (Vec *)v; return x->len > 0 ? x->items[0] : NIL; }
        case T_HSET: {
            cljn_gc_push(EMPTY);
            hmap_cons_walk(((HMap *)v)->root, 0);
            Value l = gc_stack[gc_sp - 1];
            cljn_gc_popn(1);
            return l == EMPTY ? NIL : ((Cons *)l)->head;
        }
        case T_VEC: { PVec *x = (PVec *)v; return x->count > 0 ? pv_nth(x, 0) : NIL; }
        case T_SMAP: case T_SSET: return cljn_sorted_first(v);
        case T_STR: {
            Value c = str_unit_at((Str *)v, 0);
            return c == MNOTFOUND ? NIL : c;
        }
        case T_MAP: case T_HMAP: case T_RECORD: {
            Value entries = map_entry_seq(v);
            return entries == EMPTY ? NIL : ((Cons *)entries)->head;
        }
        case T_BYTES: return bytes_first(v);
        case T_JAVA: {
            Value items = java_items(v, 1, "first"); /* Iterable or Map (#599) */
            return items == EMPTY ? NIL : ((Cons *)items)->head;
        }
    }
    throw_type_error(NOT_SEQABLE_PREFIX, v, "first: não é uma sequência");
    return NIL;
}
static Value rest_general(Value v); /* fwd */
/*
 * Return the remaining items as a sequence, or EMPTY when no items remain.
 *
 * Vectors, sets, strings (UTF-16 units, #216/#322), maps and records (`[k v]` entries,
 * #316) and byte arrays (signed Bytes, #452) are eagerly materialized as lists and therefore allocate O(n) cells;
 * `v` must be rooted by the caller. An infinite repeat (#415) is its own rest.
 * A Java Iterable or Map handle is materialized the same way, through the
 * bridge (#599). Any other receiver throws the JVM's catchable
 * IllegalArgumentException "Don't know how to create ISeq from: <class>" (#1061).
 */
Value cljn_rest(Value v) {
    if (obj_type(v) == T_CONS) {
        return ((Cons *)v)->tail;
    }
    return rest_general(v);
}
/* cljn_rest of a value that is not a cons cell. Out of line so the cons path
 * of cljn_rest saves no registers and sets no stack guard (#1375). */
static __attribute__((noinline)) Value rest_general(Value v) {
    if (obj_type(v) == T_SBUILDER) return cljn_rest(cljn_seq(v)); /* #1293 */
    v = host_seq_cell(v);
    if (host_object_array_p(v)) return object_array_rest(v);
    if (v == EMPTY || v == NIL) return EMPTY;
    if (host_repeat_p(v)) {
        return v;
    }
    if (host_queue_p(v)) {
        v = host_queue_items(v); /* a PersistentQueue reads its items (#363) */
    }
    if (obj_type(v) == T_CONS) return ((Cons *)v)->tail;
    if (obj_type(v) == T_HSET) {
        cljn_gc_push(EMPTY);
        hmap_cons_walk(((HMap *)v)->root, 0);
        Value l = gc_stack[gc_sp - 1];
        cljn_gc_popn(1);
        return l == EMPTY ? EMPTY : ((Cons *)l)->tail;
    }
    if (obj_type(v) == T_SMAP || obj_type(v) == T_SSET) {
        Value l = sorted_seq(v, obj_type(v) == T_SSET ? 0 : 2);
        return l == EMPTY ? EMPTY : ((Cons *)l)->tail;
    }
    if (obj_type(v) == T_SET || obj_type(v) == T_VEC) {
        int is_vec = obj_type(v) == T_VEC;
        int64_t len = is_vec ? ((PVec *)v)->count : ((Vec *)v)->len;
        Value acc = EMPTY;
        cljn_gc_push(acc);
        for (int64_t i = len - 1; i >= 1; i--) {
            Value el = is_vec ? pv_nth((PVec *)v, i) : ((Vec *)v)->items[i];
            acc = cljn_cons(el, acc);
            gc_stack[gc_sp - 1] = acc;
        }
        cljn_gc_popn(1);
        return acc;
    }
    if (obj_type(v) == T_STR) return str_unit_seq(v, 1);
    if (obj_type(v) == T_BYTES) return bytes_rest(v);
    if (obj_type(v) == T_MAP || obj_type(v) == T_HMAP || obj_type(v) == T_RECORD) {
        Value entries = map_entry_seq(v);
        return entries == EMPTY ? EMPTY : ((Cons *)entries)->tail;
    }
    if (obj_type(v) == T_JAVA) {
        Value items = java_items(v, -1, "rest"); /* Iterable or Map (#599) */
        return items == EMPTY ? EMPTY : ((Cons *)items)->tail;
    }
    throw_type_error(NOT_SEQABLE_PREFIX, v, "rest: não é uma sequência");
    return EMPTY;
}
/* Convert a rooted, nonempty value to its seq. A realized lazy cell's cached
 * result stays reachable through v. GC: root a freshly obtained head across
 * rest and cons; cons roots its tail. */
static Value seq_nonempty(Value v) {
    if (host_lazy_p(v)) return ((HostObject *)v)->slots[1];
    if (cljn_seqp(v) == TRUEV) return v;
    Value head = cljn_first(v);
    cljn_gc_push(head);
    Value tail = cljn_rest(v);
    Value result = cljn_cons(head, tail);
    cljn_gc_popn(1);
    return result;
}

/* Return the seq of v, or nil for empty. Concrete cons cells are returned
 * directly; LinkedList reads its snapshot, lazy seqs realize as before, and
 * other collections materialize first/rest. GC: roots the input across
 * realization; allocation and failures follow first/rest.
 * ABI: Runtime::seq in runtime_abi.rs. */
static Value call_fn1(Value f, Value a); /* fwd: 100_exceptions.c */
Value cljn_seq(Value v) {
    if (v == NIL || v == EMPTY) return NIL;
    if (obj_type(v) == T_CONS) return v;
    Value seq_method = host_capability(v, CORE_SEQ);
    if (seq_method != NIL) return call_fn1(seq_method, v); /* Seqable.seq (#1366) */
    if (host_class_p(v, "java.util.LinkedList")) v = ((HostObject *)v)->slots[0];
    if (host_eduction_p(v)) v = host_eduction_seq(v); /* a fresh seq (#885) */
    /* A StringBuilder is a CharSequence: its units at this moment (#1293). GC:
     * the caller roots the builder; the snapshot is rooted below. */
    if (obj_type(v) == T_SBUILDER) v = cljn_sb_to_string(v);
    cljn_gc_push(v);
    Value result = cljn_truthy(cljn_emptyp(v)) ? NIL : seq_nonempty(v);
    cljn_gc_popn(1);
    return result;
}

/* Whether `v` is a long, double, boolean, keyword or symbol, which the JVM's
 * `count` rejects. Characters are left out until their class is native
 * (#1094). Pure. */
static int count_unsupported(Value v) {
    int t = obj_type(v);
    return IS_FIX(v) || v == TRUEV || v == FALSEV || t == T_FLOAT || t == T_KW || t == T_SYM;
}

/* Count list cells, realizing lazy tails on demand. The original input remains
 * rooted by the caller. An infinite repeat tail throws the usual count error;
 * a scalar throws the JVM's UnsupportedOperationException (#1063). */
static int64_t count_seq(Value v) {
    int64_t n = 0;
    for (;;) {
        v = host_lazy_force(v);
        if (obj_type(v) != T_CONS) break;
        n++;
        v = ((Cons *)v)->tail;
    }
    if (host_repeat_p(v) || host_iterate_p(v)) host_infinite_sequence("count");
    if (n == 0 && count_unsupported(v)) {
        throw_type_error(COUNT_UNSUPPORTED_PREFIX, v, "count: tipo sem contagem");
    }
    return n;
}

/*
 * Return a tagged fixnum count.
 *
 * Flat and tree collections are O(1); cons lists are O(n). A string counts its
 * UTF-16 units, as on the JVM (#216, #322): O(n) on the first call, which
 * caches the count in the string header, and O(1) afterwards (#1099); a
 * StringBuilder its UTF-16 units in O(1) (#1293). An
 * infinite repeat (#415) throws the catchable :infinite-sequence error, where
 * the JVM never returns. A number, boolean, keyword or symbol throws the JVM's
 * UnsupportedOperationException (#1063).
 */
Value cljn_count(Value v) {
    if (host_object_array_p(v)) return MK_FIX(object_array_size(v));
    Value count_method = host_capability(v, CORE_COUNT);
    if (count_method != NIL) return call_fn1(count_method, v); /* Counted.count (#1366) */
    if (host_eduction_p(v)) { /* the JVM's Eduction is not Counted (#885) */
        throw_type_error(COUNT_UNSUPPORTED_PREFIX, v, "count: tipo sem contagem");
    }
    if (host_queue_p(v)) {
        v = host_queue_items(v); /* a PersistentQueue reads its items (#363) */
    }
    switch (obj_type(v)) {
        case T_STR: return MK_FIX(str_units_before((Str *)v, ((Str *)v)->len));
        case T_SBUILDER: return MK_FIX(((StrBuilder *)v)->units); /* #1293 */
        case T_BYTES: return MK_FIX(((Bytes *)v)->len);
        case T_SET: return MK_FIX(((Vec *)v)->len);
        case T_HSET: return MK_FIX(((HMap *)v)->count);
        case T_VEC: return MK_FIX(((PVec *)v)->count);
        case T_MAP: return MK_FIX(((Map *)v)->n);
        case T_HMAP: return MK_FIX(((HMap *)v)->count);
        case T_SMAP: case T_SSET: return MK_FIX(((Sorted *)v)->count);
        case T_TVEC: return MK_FIX(((PVec *)v)->count);
        case T_TBOX: return cljn_count(((TBox *)v)->inner);
        case T_RECORD: return MK_FIX(((Map *)((Record *)v)->map)->n);
        case T_JAVA: return java_collection(JAVA_COUNT, v, NIL, NIL);
    }
    return MK_FIX(count_seq(v));
}

