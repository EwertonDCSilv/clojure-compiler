/*
 * Persistent and transient 32-way bitmapped vector tries.
 *
 * Persistent updates path-copy O(log32 n) nodes and share the remainder.
 * Transient helpers mutate nodes carrying the caller's unique edit token.
 * GC: compound operations enter bounded no-GC regions because intermediate
 * nodes are not individually rooted.
 */

/* Allocate a persistent trie node with every slot NIL. GC: a safepoint. */
static VNode *vnode_new(void) {
    VNode *n = (VNode *)obj_alloc(sizeof(VNode), T_VNODE);
    n->edit = NIL;
    for (int i = 0; i < VWIDTH; i++) n->slots[i] = NIL;
    return n;
}
/* Allocate a persistent node with the slots of `src`.
 * GC: a safepoint unless the caller's no-GC region is active. */
static VNode *vnode_copy(VNode *src) {
    VNode *n = (VNode *)obj_alloc(sizeof(VNode), T_VNODE);
    n->edit = NIL;
    GC_INIT_COPY(n->slots, src->slots, sizeof(n->slots));
    return n;
}
/* Allocate a unique transient ownership token. */
Value cljn_edit_new(void) { return (Value)obj_alloc(sizeof(Edit), T_EDIT); }
/* vnode_new owned by the transient token `edit`. */
static VNode *vnode_new_edit(Value edit) { VNode *n = vnode_new(); GC_INIT(n->edit, edit); return n; }
/* vnode_copy owned by the transient token `edit`. */
static VNode *vnode_copy_edit(VNode *src, Value edit) { VNode *n = vnode_copy(src); GC_INIT(n->edit, edit); return n; }
/* Return an owned node or copy it and attach the requested edit token. */
static VNode *vnode_editable(VNode *node, Value edit) {
    return (node->edit == edit) ? node : vnode_copy_edit(node, edit);
}
/* new_path for a transient: the new nodes are owned by `edit`. */
static VNode *new_path_edit(int64_t level, VNode *node, Value edit) {
    if (level == 0) return node;
    VNode *ret = vnode_new_edit(edit);
    GC_WRITE(ret, ret->slots[0], (Value)new_path_edit(level - VBITS, node, edit));
    return ret;
}
/* push_tail for a transient: nodes owned by `edit` are updated in place and
 * the others are copied and adopted. */
static VNode *tv_push_tail(int64_t level, VNode *parent, VNode *tailnode, int64_t cnt, Value edit) {
    int subidx = (int)(((cnt - 1) >> level) & VMASK);
    VNode *ret = vnode_editable(parent, edit);
    VNode *insert;
    if (level == VBITS) {
        insert = tailnode;
    } else {
        Value child = ret->slots[subidx];
        insert = (obj_type(child) == T_VNODE)
                     ? tv_push_tail(level - VBITS, (VNode *)child, tailnode, cnt, edit)
                     : new_path_edit(level - VBITS, tailnode, edit);
    }
    GC_WRITE(ret, ret->slots[subidx], (Value)insert);
    return ret;
}
/* do_assoc for a transient: nodes owned by `edit` are updated in place and the
 * others are copied and adopted. */
static VNode *tv_do_assoc(int64_t level, VNode *node, int64_t i, Value x, Value edit) {
    VNode *ret = vnode_editable(node, edit);
    if (level == 0) {
        GC_WRITE(ret, ret->slots[i & VMASK], x);
    } else {
        int subidx = (int)((i >> level) & VMASK);
        Value child = (Value)tv_do_assoc(level - VBITS, (VNode *)ret->slots[subidx], i, x, edit);
        if (ret->slots[subidx] != child) { /* an owned child was edited in place */
            GC_WRITE(ret, ret->slots[subidx], child);
        }
    }
    return ret;
}
/*
 * Allocate an empty persistent vector.
 *
 * GC: performs one safepoint before allocating the wrapper, root, and tail in a
 * bounded no-GC region. Complexity: O(1).
 */
Value cljn_vec_empty(void) {
    maybe_gc();
    gc_disabled++;
    PVec *v = (PVec *)obj_alloc(sizeof(PVec), T_VEC);
    v->count = 0;
    v->shift = VBITS;
    GC_INIT(v->root, (Value)vnode_new());
    GC_INIT(v->tail, (Value)vnode_new());
    v->tail_len = 0;
    v->meta = NIL;
    gc_disabled--;
    return (Value)v;
}
/*
 * Build a persistent vector holding `items[0..n)` in order, for 0 <= n <=
 * VWIDTH (#654): one wrapper, an empty root and a single tail node, instead of
 * an empty vector followed by one persistent conj copy per item.
 *
 * Accepts: `items` points to `n` Values rooted by the caller (generated code
 * passes its spilled shadow-stack slots, which never move); any other `n` is an
 * internal error and fatal. GC: cljn_vec_empty performs the only safepoint, and
 * the items are copied into its fresh, unshared tail afterwards without
 * allocating. Returns a new vector the caller must root. Complexity: O(n).
 * ABI: counterpart `vec_of` in clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_vec_of(const Value *items, int64_t n) {
    if (n < 0 || n > VWIDTH) {
        die("vec_of: quantidade de itens fora da cauda do vetor");
    }
    PVec *v = (PVec *)cljn_vec_empty();
    GC_INIT_COPY(((VNode *)v->tail)->slots, items, (size_t)n * sizeof(Value));
    v->count = n;
    v->tail_len = n;
    return (Value)v;
}
/* Elements [s, e) of `src`, at most VWIDTH of them, as a one-tail vector:
 * cljn_vec_of copies them from a C buffer. GC: its one safepoint frees none of
 * them, because they stay reachable from `src`, which the caller roots and
 * nobody mutates, and the collector never moves an object. */
static Value subvec_tail(PVec *src, int64_t s, int64_t e) {
    Value items[VWIDTH];
    for (int64_t i = s; i < e; i++) items[i - s] = pv_nth(src, i);
    return cljn_vec_of(items, e - s);
}
/* Elements [s, e) of `src` conj!ed into a transient, then frozen. GC: the
 * empty vector and the transient stay on the shadow stack across every
 * allocation; `src` is rooted by the caller. */
static Value subvec_conj(PVec *src, int64_t s, int64_t e) {
    Value empty = cljn_vec_empty();
    cljn_gc_push(empty);
    Value t = cljn_transient(empty);
    cljn_gc_push(t);
    for (int64_t i = s; i < e; i++) cljn_conj_bang(t, pv_nth(src, i));
    Value out = cljn_persistent_bang(t);
    cljn_gc_popn(2);
    return out;
}
/*
 * The persistent vector of the elements [start, end) of persistent vector `v`
 * (`subvec`, #1478): a copy that shares no node with `v` and has no metadata.
 * The JVM returns an O(1) view that retains `v` instead.
 *
 * Accepts: a T_VEC `v` and fixnums 0 <= start <= end <= count, which the
 * compiled core's `subvec` checks and converts before the call; anything else
 * is an internal error and fatal. GC: `v` is rooted by the caller; a range of
 * at most VWIDTH items allocates only the wrapper, root and tail of
 * cljn_vec_of. Returns a new vector the caller must root.
 * Complexity: O((end - start) log32 count). ABI: counterpart `subvec` in
 * clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_subvec(Value v, Value start, Value end) {
    if (obj_type(v) != T_VEC || !IS_FIX(start) || !IS_FIX(end)) {
        die("subvec: argumentos fora do contrato do primitivo");
    }
    PVec *src = (PVec *)v;
    int64_t s = FIX(start), e = FIX(end);
    if (s < 0 || e < s || e > src->count) die("subvec: índices fora dos limites");
    return (e - s <= VWIDTH) ? subvec_tail(src, s, e) : subvec_conj(src, s, e);
}
/* Index of the first element held in the tail. */
static int64_t pv_tailoff(PVec *v) { return v->count - v->tail_len; }
/* Element `i` of `v`, from the tail or by descending the trie five index bits
 * per level. Precondition: 0 <= i < count. O(log32 n); does not allocate. */
CLJN_INTERNAL Value pv_nth(PVec *v, int64_t i) {
    if (i >= pv_tailoff(v)) return ((VNode *)v->tail)->slots[i - pv_tailoff(v)];
    VNode *node = (VNode *)v->root;
    for (int64_t level = v->shift; level > 0; level -= VBITS)
        node = (VNode *)node->slots[(i >> level) & VMASK];
    return node->slots[i & VMASK];
}
/* Wrap `node` in fresh single-child nodes up to `level`: the new rightmost path
 * of a trie that grows a level or lacks the subtree. */
static VNode *new_path(int64_t level, VNode *node) {
    if (level == 0) return node;
    VNode *ret = vnode_new();
    GC_WRITE(ret, ret->slots[0], (Value)new_path(level - VBITS, node));
    return ret;
}
/* Path-copy the trie from `parent` at `level` and place the full tail node
 * `tailnode` as the leaf ending at element count `cnt`, creating a missing
 * subtree with new_path. */
static VNode *push_tail(int64_t level, VNode *parent, VNode *tailnode, int64_t cnt) {
    int subidx = (int)(((cnt - 1) >> level) & VMASK);
    VNode *ret = vnode_copy(parent);
    VNode *insert;
    if (level == VBITS) {
        insert = tailnode;
    } else {
        Value child = parent->slots[subidx];
        insert = (obj_type(child) == T_VNODE)
                     ? push_tail(level - VBITS, (VNode *)child, tailnode, cnt)
                     : new_path(level - VBITS, tailnode);
    }
    GC_WRITE(ret, ret->slots[subidx], (Value)insert);
    return ret;
}
/* Return `vec` with `x` appended using structural sharing.
 * GC: vec and x are rooted by the caller. Complexity: amortized O(1). */
Value cljn_vec_conj(Value vec, Value x) {
    maybe_gc();
    gc_disabled++;
    PVec *o = (PVec *)vec;
    PVec *nv = (PVec *)obj_alloc(sizeof(PVec), T_VEC);
    GC_INIT(nv->meta, o->meta);
    nv->count = o->count + 1;
    nv->shift = o->shift;
    GC_INIT(nv->root, o->root);
    if (o->tail_len < VWIDTH) {
        VNode *nt = vnode_copy((VNode *)o->tail);
        GC_INIT(nt->slots[o->tail_len], x);
        GC_INIT(nv->tail, (Value)nt);
        nv->tail_len = o->tail_len + 1;
    } else {
        VNode *tailnode = (VNode *)o->tail;
        VNode *newroot;
        int64_t newshift = o->shift;
        if ((o->count >> VBITS) > (1LL << o->shift)) {
            newroot = vnode_new();
            GC_INIT(newroot->slots[0], o->root);
            GC_INIT(newroot->slots[1], (Value)new_path(o->shift, tailnode));
            newshift += VBITS;
        } else {
            newroot = push_tail(o->shift, (VNode *)o->root, tailnode, o->count);
        }
        VNode *nt = vnode_new();
        GC_INIT(nt->slots[0], x);
        GC_INIT(nv->root, (Value)newroot);
        nv->shift = newshift;
        GC_INIT(nv->tail, (Value)nt);
        nv->tail_len = 1;
    }
    gc_disabled--;
    return (Value)nv;
}
/* Path-copy the trie from `node` at `level` with element `i` set to `x`. */
static VNode *do_assoc(int64_t level, VNode *node, int64_t i, Value x) {
    VNode *ret = vnode_copy(node);
    if (level == 0) {
        GC_WRITE(ret, ret->slots[i & VMASK], x);
    } else {
        int subidx = (int)((i >> level) & VMASK);
        GC_WRITE(ret, ret->slots[subidx], (Value)do_assoc(level - VBITS, (VNode *)node->slots[subidx], i, x));
    }
    return ret;
}
/*
 * Return `vec` with tagged fixnum `idx` associated to `x`.
 *
 * An index equal to count appends; other out-of-range indices are fatal.
 * GC: vec and x are rooted by the caller. Complexity: O(log32 n).
 */
Value cljn_vec_assoc(Value vec, Value idx, Value x) {
    PVec *o = (PVec *)vec;
    int64_t i = IS_FIX(idx) ? FIX(idx) : -1;
    if (i < 0 || i > o->count) die("assoc: índice fora dos limites do vetor");
    if (i == o->count) return cljn_vec_conj(vec, x);
    maybe_gc();
    gc_disabled++;
    PVec *nv = (PVec *)obj_alloc(sizeof(PVec), T_VEC);
    GC_INIT(nv->meta, o->meta);
    nv->count = o->count;
    nv->shift = o->shift;
    GC_INIT(nv->root, o->root);
    GC_INIT(nv->tail, o->tail);
    nv->tail_len = o->tail_len;
    if (i >= pv_tailoff(o)) {
        VNode *nt = vnode_copy((VNode *)o->tail);
        GC_INIT(nt->slots[i - pv_tailoff(o)], x);
        GC_INIT(nv->tail, (Value)nt);
    } else {
        GC_INIT(nv->root, (Value)do_assoc(o->shift, (VNode *)o->root, i, x));
    }
    gc_disabled--;
    return (Value)nv;
}
static Value coll_meta(Value x);                  /* fwd (60_records_and_dispatch.c) */
static Value coll_with_meta(Value x, Value meta); /* fwd */

/* Returns the metadata of a persistent vector, map, record (#962), symbol
 * (#987) or list (#978), or nil for any other value. The name predates maps and records. No allocation or rooting
 * required. O(1). ABI: vec_meta. */
Value cljn_vec_meta(Value x) {
    if (obj_type(x) != T_VEC) {
        return coll_meta(x);
    }
    /* SAFETY: x has the persistent vector tag. */
    return ((PVec *)x)->meta;
}

/* Returns a persistent vector, map or record (#962) sharing the element storage
 * of x, or a copy of symbol x (#987) or of the first cell of list x (#978), with
 * metadata; see coll_with_meta for maps, records, symbols and lists, and for
 * the empty list, which returns unchanged. The caller passes
 * x and a map or nil, rooted for the wrapper allocation. No transfer of
 * ownership. Fatal for another value. O(1), O(n) for an array map. The name
 * predates maps and records. ABI: vec_with_meta. */
Value cljn_vec_with_meta(Value x, Value meta) {
    if (obj_type(x) != T_VEC) {
        return coll_with_meta(x, meta);
    }
    /* SAFETY: x has the persistent vector tag. */
    const PVec *old = (const PVec *)x;
    if (old->meta == meta) {
        return x;
    }
    PVec *v = (PVec *)obj_alloc(sizeof(PVec), T_VEC);
    v->count = old->count;
    v->shift = old->shift;
    GC_INIT(v->root, old->root);
    GC_INIT(v->tail, old->tail);
    v->tail_len = old->tail_len;
    GC_INIT(v->meta, meta);
    return (Value)v;
}

/* Return the vector count as an untagged integer; does not allocate. */
int64_t cljn_vec_count_raw(Value v) { return ((PVec *)v)->count; }
