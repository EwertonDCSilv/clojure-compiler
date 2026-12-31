
/*
 * Batched mutation through transient collections.
 *
 * A transient vector shares the persistent trie and mutates only nodes carrying
 * its unique edit token; other nodes copy on first write. Map/set transients are
 * mutable boxes around persistent values. persistent! invalidates vector
 * ownership and returns a wrapper sharing the frozen trie.
 *
 * INVARIANT: mutation after vector persistent! is rejected. The analyzer only
 * threads transient receivers along uniqueness-proven paths.
 *
 * A receiver that is not a transient throws the JVM's ClassCastException, or
 * for nil its NullPointerException, through the core's cast hook (#1063).
 */
/* Convert a persistent collection to its transient representation. O(1). */
Value cljn_transient(Value coll) {
    if (obj_type(coll) == T_VEC) {
        PVec *o = (PVec *)coll;
        maybe_gc();
        gc_disabled++;
        Value edit = cljn_edit_new();
        TVec *tv = (TVec *)obj_alloc(sizeof(TVec), T_TVEC);
        o = (PVec *)coll;
        tv->count = o->count;
        tv->shift = o->shift;
        GC_INIT(tv->root, o->root);
        GC_INIT(tv->tail, (Value)vnode_copy_edit((VNode *)o->tail, edit));
        tv->tail_len = o->tail_len;
        GC_INIT(tv->edit, edit);
        gc_disabled--;
        return (Value)tv;
    }
    /* Maps and sets use a mutable box around their persistent value. */
    cljn_gc_push(coll);
    TBox *b = (TBox *)obj_alloc(sizeof(TBox), T_TBOX);
    cljn_gc_popn(1);
    GC_INIT(b->inner, coll);
    return (Value)b;
}
/* Terminate with "erro: <op>: transiente já persistido" when `tv` was already
 * made persistent, which clears its edit token. */
static void tv_check(TVec *tv, const char *op) {
    if (tv->edit == NIL) { fprintf(stderr, "erro: %s: transiente já persistido\n", op); exit(1); }
}
/*
 * Mutate transient `t` by adjoining `x` and return the same transient.
 *
 * Complexity: amortized O(1) for vectors. An invalid receiver throws the JVM's
 * exception (#1063); an invalidated vector token is fatal.
 */
Value cljn_conj_bang(Value t, Value x) {
    if (obj_type(t) == T_TVEC) {
        TVec *tv = (TVec *)t;
        tv_check(tv, "conj!");
        maybe_gc();
        gc_disabled++;
        if (tv->tail_len < VWIDTH) {
            VNode *tail = vnode_editable((VNode *)tv->tail, tv->edit);
            /* GC: every collection re-traces the tail of a live transient
             * (gc_mark_transient_vector), so the store needs no barrier. */
            GC_INIT(tail->slots[tv->tail_len], x);
            if (tv->tail != (Value)tail) {
                GC_WRITE(tv, tv->tail, (Value)tail);
            }
            tv->tail_len++;
        } else {
            VNode *tailnode = (VNode *)tv->tail;
            GC_DIRTY(tailnode); /* it leaves the tail, so its unbarriered stores are recorded */
            Value edit = tv->edit;
            VNode *newroot;
            int64_t newshift = tv->shift;
            if ((tv->count >> VBITS) > (1LL << tv->shift)) {
                newroot = vnode_new_edit(edit);
                GC_INIT(newroot->slots[0], tv->root);
                GC_INIT(newroot->slots[1], (Value)new_path_edit(tv->shift, tailnode, edit));
                newshift += VBITS;
            } else {
                newroot = tv_push_tail(tv->shift, (VNode *)tv->root, tailnode, tv->count, edit);
            }
            VNode *nt = vnode_new_edit(edit);
            GC_INIT(nt->slots[0], x);
            GC_WRITE(tv, tv->root, (Value)newroot);
            tv->shift = newshift;
            GC_WRITE(tv, tv->tail, (Value)nt);
            tv->tail_len = 1;
        }
        tv->count++;
        gc_disabled--;
        return t;
    }
    if (obj_type(t) == T_TBOX) {
        TBox *b = (TBox *)t;
        GC_WRITE(b, b->inner, cljn_conj(b->inner, x));
        return t;
    }
    die_cast("clojure.lang.ITransientCollection",
             "Cannot invoke \"clojure.lang.ITransientCollection.conj(Object)\" because \"coll\" is null",
             t, "conj!: não é um transient");
    return t;
}
/* Mutate one transient association and return the same transient. O(log32 n)
 * for vectors; boxed collections delegate to persistent association. */
Value cljn_assoc_bang(Value t, Value k, Value v) {
    if (obj_type(t) == T_TVEC) {
        TVec *tv = (TVec *)t;
        tv_check(tv, "assoc!");
        if (!IS_FIX(k)) die("assoc!: índice de vetor deve ser inteiro");
        int64_t i = FIX(k);
        if (i == tv->count) return cljn_conj_bang(t, v);
        if (i < 0 || i > tv->count) die("assoc!: índice fora dos limites");
        maybe_gc();
        gc_disabled++;
        int64_t tailoff = tv->count - tv->tail_len;
        if (i >= tailoff) {
            VNode *tail = vnode_editable((VNode *)tv->tail, tv->edit);
            GC_INIT(tail->slots[i - tailoff], v); /* the tail needs no barrier, as in conj! */
            if (tv->tail != (Value)tail) {
                GC_WRITE(tv, tv->tail, (Value)tail);
            }
        } else {
            GC_WRITE(tv, tv->root, (Value)tv_do_assoc(tv->shift, (VNode *)tv->root, i, v, tv->edit));
        }
        gc_disabled--;
        return t;
    }
    if (obj_type(t) == T_TBOX) {
        TBox *b = (TBox *)t;
        GC_WRITE(b, b->inner, cljn_assoc(b->inner, k, v));
        return t;
    }
    die_cast("clojure.lang.ITransientAssociative",
             "Cannot invoke \"clojure.lang.ITransientAssociative.assoc(Object, Object)\" because \"coll\" is null",
             t, "assoc!: não é um transient");
    return t;
}
/* Remove a key from a boxed transient map and return the same box. */
Value cljn_dissoc_bang(Value t, Value k) {
    if (obj_type(t) == T_TBOX) {
        TBox *b = (TBox *)t;
        GC_WRITE(b, b->inner, cljn_map_dissoc(b->inner, k));
        return t;
    }
    die_cast("clojure.lang.ITransientMap",
             "Cannot invoke \"clojure.lang.ITransientMap.without(Object)\" because \"map\" is null",
             t, "dissoc!: requer um mapa transiente");
    return t;
}
/*
 * Freeze a transient and return its persistent value.
 *
 * Vector freezing is O(1) and invalidates the edit token. Boxed map/set
 * transients return their inner persistent collection.
 */
Value cljn_persistent_bang(Value t) {
    if (obj_type(t) == T_TBOX) return ((TBox *)t)->inner;
    if (obj_type(t) == T_TVEC) {
        TVec *tv = (TVec *)t;
        tv_check(tv, "persistent!");
        tv->edit = NIL;
        maybe_gc();
        gc_disabled++;
        PVec *nv = (PVec *)obj_alloc(sizeof(PVec), T_VEC);
        tv = (TVec *)t;
        nv->meta = NIL;
        nv->count = tv->count;
        nv->shift = tv->shift;
        GC_INIT(nv->root, tv->root);
        GC_INIT(nv->tail, tv->tail);
        GC_DIRTY(tv->tail); /* it leaves the transient, as in conj! */
        nv->tail_len = tv->tail_len;
        gc_disabled--;
        return (Value)nv;
    }
    die_cast("clojure.lang.ITransientCollection",
             "Cannot invoke \"clojure.lang.ITransientCollection.persistent()\" because \"coll\" is null",
             t, "persistent!: não é um transient");
    return t;
}
