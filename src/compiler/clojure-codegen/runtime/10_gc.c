
/*
 * Garbage collector and generated-code shadow stack.
 *
 * The collector is a precise, non-moving, single-threaded mark/sweep collector.
 * Generated code reserves local slots and spills heap-capable temporaries into
 * `gc_stack`; the collector never scans the native machine stack.
 *
 * ABI: generated code also accesses `gc_stack` and `gc_sp` directly.
 * GC: every heap-capable Value live across allocation must occupy a live slot.
 */
#define GC_STACK_CAP (1u << 22) /* 4M slots; ABI: GC_STACK_CAP in clojure-codegen/src/constants.rs */
Value gc_stack[GC_STACK_CAP];
int64_t gc_sp = 0;

/*
 * Reserve and clear `nslots` root slots, returning their untagged base index.
 *
 * ABI: `nslots` and the return value are raw counts carried in Value-sized
 * registers, not tagged fixnums. Exits fatally on shadow-stack overflow.
 * GC: clearing to NIL prevents stale pointers from becoming conservative roots.
 */
Value cljn_gc_enter(Value nslots) {
    size_t base = gc_sp;
    size_t n = (size_t)nslots;
    if (base + n > GC_STACK_CAP) { fprintf(stderr, "erro: overflow do shadow-stack de GC\n"); exit(1); }
    for (size_t i = 0; i < n; i++) gc_stack[base + i] = NIL; /* zera slots reservados */
    gc_sp = base + n;
    return (Value)base;
}
/* Restore `gc_sp` to an untagged base previously returned by cljn_gc_enter. */
void cljn_gc_leave(Value base) { gc_sp = (size_t)base; }
/* Push one tagged Value root; exits fatally if the fixed stack is full. */
void cljn_gc_push(Value v) {
    if (gc_sp >= GC_STACK_CAP) { fprintf(stderr, "erro: overflow do shadow-stack de GC\n"); exit(1); }
    gc_stack[gc_sp++] = v;
}
/* Remove an untagged number of temporary roots pushed by generated code. */
void cljn_gc_popn(Value n) { gc_sp -= (size_t)n; }
/* Store a tagged Value in an absolute untagged shadow-stack slot. */
void cljn_gc_set(Value idx, Value v) { gc_stack[(size_t)idx] = v; }

/* ---------- heap + coletor ---------- */
static Obj *all_objs = NULL;
/* INVARIANT: LazySeq constructors share the class-name symbol that the compiled
 * core formerly held in its constant cache. Initialized on first construction;
 * it is a permanent root after that assignment. */
static Value gc_lazy_class = NIL;
/*
 * Collection budget (#474): an allocation safepoint collects once either
 * budget has been spent since the previous collection. The object budget
 * bounds mark/sweep frequency under small garbage; the byte budget bounds
 * peak memory when objects are large (vector nodes, string text, byte arrays).
 * Both budgets scale with the live heap (#1010): a collection that keeps `live`
 * objects multiplies the object budget by `live / GC_OBJECT_BUDGET + 1` and
 * the byte budget by `live bytes / GC_BYTE_BUDGET + 1` (#1105), so the work of
 * each mark and sweep is paid for by as many new allocations, and a growing
 * live heap (a long realized lazy seq) costs amortized linear rather than
 * quadratic collection time. Every object allocation charges both budgets.
 * The heap peaks near twice the live heap plus the base.
 * INVARIANT: both counters are reset, and the scale recomputed, only by gc_collect.
 */
#define GC_OBJECT_BUDGET ((size_t)100000)
#define GC_BYTE_BUDGET ((size_t)3 << 20) /* 3 MiB */
static size_t alloc_since_gc = 0;
static size_t alloc_bytes_since_gc = 0;
/* Precomputed limits from the survivors of the last collection. Both limits
 * are immutable between collections, so allocation safepoints only compare. */
typedef struct { size_t objects, bytes; } GcBudget;
static GcBudget gc_budget = {GC_OBJECT_BUDGET, GC_BYTE_BUDGET};
static int gc_stress = -1;

static void gc_collect(void);
static void kw_intern_sweep(void); /* fwd (20_values_and_functions.c, #478) */

/*
 * Roots and finalizers that optional runtime modules register (#1208).
 *
 * The collector calls no function of an optional module directly: a module
 * registers what it needs the first time it creates state the collector must
 * see, so a module the program never reaches registers nothing and the link
 * can drop it. A root marker marks the module's permanent Values each
 * collection; a finalizer releases the resources of a dead object of one type.
 * Both tables are fixed-size and process-lifetime; registration does not
 * allocate on the GC heap and is idempotent.
 */
typedef void (*GcRootMarker)(void);
#define GC_ROOT_MARKERS_MAX 8
static GcRootMarker gc_root_markers[GC_ROOT_MARKERS_MAX];
static int gc_root_marker_count = 0;
static GcFinalizer gc_module_finalizers[T_TYPE_END];
static uint8_t gc_finalizer_types[T_TYPE_END]; /* fwd; defined with the core types */

/* Add `mark` to the roots of every following collection, once. Exits fatally
 * past GC_ROOT_MARKERS_MAX, a bound on the runtime's own modules. */
static void gc_register_roots(GcRootMarker mark) {
    for (int i = 0; i < gc_root_marker_count; i++) if (gc_root_markers[i] == mark) return;
    if (gc_root_marker_count == GC_ROOT_MARKERS_MAX) {
        fprintf(stderr, "erro: marcadores de raízes do GC esgotados\n");
        exit(1);
    }
    gc_root_markers[gc_root_marker_count++] = mark;
}
/* Finalize dead objects of `type` with `finalize`. A type has one owner: a
 * second registration replaces nothing and must name the same function. */
CLJN_INTERNAL void gc_register_finalizer(int type, GcFinalizer finalize) {
    if (!gc_module_finalizers[type]) gc_module_finalizers[type] = finalize;
    gc_finalizer_types[type] = 1; /* the sweep's one lookup sees it */
}

/* `malloc` that terminates the process with "erro: sem memória" on failure. The
 * caller owns the block; nothing is charged to the GC budget. */
CLJN_INTERNAL void *xalloc(size_t n) {
    void *p = malloc(n);
    if (!p) { fprintf(stderr, "erro: sem memória\n"); exit(1); }
    return p;
}
/* `realloc` with the fatal out-of-memory policy of xalloc. */
CLJN_INTERNAL void *xrealloc(void *old, size_t n) {
    void *p = realloc(old, n);
    if (!p) { fprintf(stderr, "erro: sem memória\n"); exit(1); }
    return p;
}
/*
 * Allocate `n` bytes for a payload owned by a collectable object (string,
 * symbol or keyword text; byte-array data) and charge them to the byte budget.
 * Ownership: the owner's gc_sweep branch frees the buffer. Fatal on OOM.
 * GC: does not collect; the charge is checked at the next allocation safepoint.
 */
CLJN_INTERNAL void *gc_owned_alloc(size_t n) {
    alloc_bytes_since_gc += n;
    return xalloc(n);
}
/* Pure policy: scale one budget with saturation rather than wraparound. */
static size_t gc_scaled_limit(size_t base, size_t scale) {
    return scale > SIZE_MAX / base ? SIZE_MAX : base * scale;
}

/* Pure policy: whether either precomputed limit has been reached. */
static int gc_budget_spent(size_t objects, size_t bytes, GcBudget budget) {
    return objects >= budget.objects || bytes >= budget.bytes;
}
/* Pure policy: the budget multiplier after a collection that kept `live`
 * objects, 1 for a heap smaller than one object budget (#1010). */
static size_t gc_budget_scale_after(size_t live) {
    return live / GC_OBJECT_BUDGET + 1;
}
/* Pure policy: both next-collection limits after a collection that kept
 * `live_objects` objects of `live_bytes` bytes, each budget scaled by its own
 * measure of the live heap (#1010, #1105). Computed once per collection, so
 * allocation safepoints only compare. */
static GcBudget gc_budget_after(size_t live_objects, size_t live_bytes) {
    return (GcBudget){
        gc_scaled_limit(GC_OBJECT_BUDGET, gc_budget_scale_after(live_objects)),
        gc_scaled_limit(GC_BYTE_BUDGET, live_bytes / GC_BYTE_BUDGET + 1)
    };
}
/* Print "erro: <m>" to stderr and exit with status 1: the fatal path for runtime
 * errors that are not catchable Clojure exceptions. */
CLJN_INTERNAL void die(const char *m) { fprintf(stderr, "erro: %s\n", m); exit(1); }
/* T_* tag of heap object `v`, or 0 for an immediate or the null Value. Pure. */
CLJN_INTERNAL int obj_type(Value v) { return (IS_PTR(v) && v != 0) ? ((Obj *)v)->type : 0; }

static int gc_off = -1;
/* A bounded no-GC region protects unrooted intermediate objects in compound
 * runtime operations. Inputs remain rooted by generated callers. */
/* The JVM bridge hooks, set by its constructor (declared in 00_types.c). */
CLJN_INTERNAL JvmBridgeHooks jvm_hooks;
CLJN_INTERNAL int gc_disabled = 0;

/* Non-moving allocator: bump slabs plus free lists in 16-byte size classes.
 * Sweep recycles small dead objects; objects larger than SZC_MAX use direct
 * malloc/free and have szc == 0. */
#define SZC_GRAN 16
#define SZC_MAX 512
#define NSZC (SZC_MAX / SZC_GRAN + 1)
static Obj *freelist[NSZC];
static char *slab_ptr = NULL, *slab_end = NULL;
/* Bump-allocate `n` bytes from the current slab, starting a new 1 MiB slab (or a
 * larger one for a bigger `n`) when the rest does not fit; the rest of the old
 * slab is abandoned. Slabs are never freed: the sweep recycles their objects
 * through the size-class free lists. */
static void *slab_bump(size_t n) {
    /* Compare the remaining room, not `slab_ptr + n`: before the first slab both
     * pointers are NULL, and adding an offset to NULL is undefined behavior. */
    if (n > (size_t)(slab_end - slab_ptr)) {
        size_t chunk = 1u << 20; /* 1 MiB */
        if (n > chunk) chunk = n;
        slab_ptr = (char *)xalloc(chunk);
        slab_end = slab_ptr + chunk;
    }
    void *p = slab_ptr;
    slab_ptr += n;
    return p;
}

/* Read the collector switches once: CLJN_GC_STRESS collects at every safepoint and
 * CLJN_GC_OFF disables collection. A variable enables its switch when it is
 * non-empty and does not start with `0`. */
static void gc_init_env(void) {
    const char *e = getenv("CLJN_GC_STRESS");
    gc_stress = (e && e[0] && e[0] != '0') ? 1 : 0;
    const char *o = getenv("CLJN_GC_OFF");
    gc_off = (o && o[0] && o[0] != '0') ? 1 : 0;
}
/* Explicit safepoint taken by compound operations before they enter a no-GC
 * region: collects in stress mode or when a budget is spent, unless collection
 * is off or a no-GC region is already active.
 * GC: every live Value must be rooted by the caller. */
CLJN_INTERNAL void maybe_gc(void) {
    if (gc_stress < 0) gc_init_env();
    if (gc_off || gc_disabled) return;
    if (gc_stress || gc_budget_spent(alloc_since_gc, alloc_bytes_since_gc, gc_budget)) gc_collect();
}
/*
 * Collect now, whatever budget remains, at a phase boundary such as the end of
 * program startup (#577). Skipped when the collector is off or a no-GC region is
 * active. GC: a safepoint like any allocation; callers keep live values rooted.
 */
CLJN_INTERNAL void gc_collect_at_phase_boundary(void) {
    if (gc_stress < 0) gc_init_env();
    if (gc_off || gc_disabled) return;
    gc_collect();
}

/* Allocate a `size`-byte object of type `type`, initializing only its header.
 * Sizes up to SZC_MAX are rounded to a 16-byte size class and served from its
 * free list or the slab; larger objects use malloc. Counts toward the object
 * and byte budgets. Fatal on OOM.
 * GC: a safepoint unless a no-GC region is active, so every live Value must be
 * rooted by the caller; the new object is unrooted on return. */
CLJN_INTERNAL Obj *obj_alloc(size_t size, int type) {
    /* Allocation is a safepoint unless a bounded no-GC region is active. */
    if (gc_stress < 0) gc_init_env();
    if (!gc_disabled && !gc_off && (gc_stress || gc_budget_spent(alloc_since_gc, alloc_bytes_since_gc, gc_budget))) {
        gc_collect();
    }
    size_t asz = (size + (SZC_GRAN - 1)) & ~(size_t)(SZC_GRAN - 1);
    unsigned c = (unsigned)(asz / SZC_GRAN);
    Obj *o;
    if (c < NSZC && freelist[c]) {
        o = freelist[c];
        freelist[c] = o->next_all; /* Reuse one same-size object. */
    } else if (c < NSZC) {
        o = (Obj *)slab_bump(asz);
    } else {
        o = (Obj *)xalloc(size); /* Large object: direct allocation. */
        c = 0;
    }
    o->type = (uint8_t)type;
    o->mark = 0;
    o->hash = 0; /* A recycled keyword, MetaSym or string must not leak its tag or unit cache (#987, #1099). */
    o->szc = (uint16_t)c; /* Zero denotes a direct allocation. */
    o->next_all = all_objs;
    all_objs = o;
    alloc_since_gc++;
    alloc_bytes_since_gc += c ? asz : size;
    return o;
}

/* Longest text stored inside its Str object (#479): the object then still fits
 * the largest small size class, so short text costs no malloc and no free. */
#define STR_INLINE_MAX (SZC_MAX - sizeof(Str))
/* Whether `s` keeps its text inside the object rather than in an owned buffer. */
/* Whether symbol, string or keyword `o` is a MetaSym (#987). Pure. */
static int sym_meta_p(const Obj *o) { return o->type == T_SYM && o->hash == SYM_META_FLAG; }
/* Whether `o` is a MetaCons, a cons cell with metadata (#978). Pure. */
static int cons_meta_p(const Obj *o) { return o->type == T_CONS && o->hash == CONS_META_FLAG; }
/*
 * Return a copy of cons cell `cell` carrying metadata `meta` (#978): a MetaCons
 * with the same head and tail, so the rest of the list is shared and the copy
 * compares, hashes and prints as `cell`. GC: the caller roots `cell` and `meta`.
 * Allocates one object. O(1).
 */
static Value cons_with_meta(Value cell, Value meta) {
    MetaCons *mc = (MetaCons *)obj_alloc(sizeof(MetaCons), T_CONS);
    mc->c.head = ((const Cons *)cell)->head;
    mc->c.tail = ((const Cons *)cell)->tail;
    mc->c.h.hash = CONS_META_FLAG;
    mc->meta = meta;
    return (Value)mc;
}
/* Whether the text of `s` lives inside its object rather than in an owned
 * buffer: right after the Str header, or after the MetaSym of a symbol with
 * metadata (#987). Pure. */
static int str_text_inline(const Str *s) {
    if (sym_meta_p(&s->h)) {
        return s->data == (const char *)((const MetaSym *)s + 1);
    }
    return s->data == (const char *)(s + 1);
}
/*
 * Allocate a T_STR, T_SYM or T_KW object with room for `len` bytes of text,
 * which the caller fills. Text up to STR_INLINE_MAX bytes lives in the object;
 * longer text gets an owned buffer charged to the byte budget. Fatal on OOM.
 * GC: a safepoint like obj_alloc; the text is uninitialized and the object is
 * unrooted on return.
 */
CLJN_INTERNAL Str *str_obj_alloc(int type, size_t len) {
    Str *s;
    if (len <= STR_INLINE_MAX) {
        s = (Str *)obj_alloc(sizeof(Str) + len, type);
        s->data = (char *)(s + 1);
    } else {
        s = (Str *)obj_alloc(sizeof(Str), type);
        s->data = gc_owned_alloc(len);
    }
    s->len = len;
    return s;
}
/*
 * Return a copy of symbol `sym` carrying metadata `meta` (#987): a MetaSym with
 * the same text, which compares, hashes and prints as `sym`. Text that fits the
 * largest size class is stored after the MetaSym; longer text gets an owned
 * buffer that the sweep frees. GC: the caller roots `sym` and `meta`; the
 * collector never moves objects, so the text of `sym` stays valid across the
 * allocation. O(length of the text).
 */
static Value sym_with_meta(Value sym, Value meta) {
    size_t len = ((const Str *)sym)->len;
    MetaSym *ms;
    if (len <= SZC_MAX - sizeof(MetaSym)) {
        ms = (MetaSym *)obj_alloc(sizeof(MetaSym) + len, T_SYM);
        ms->s.data = (char *)(ms + 1);
    } else {
        ms = (MetaSym *)obj_alloc(sizeof(MetaSym), T_SYM);
        ms->s.data = gc_owned_alloc(len);
    }
    ms->s.len = len;
    if (len > 0) {
        memcpy(ms->s.data, ((const Str *)sym)->data, len);
    }
    ms->s.h.hash = SYM_META_FLAG;
    ms->meta = meta;
    return (Value)ms;
}

static void gc_mark(Value v);
/* Size-class granules of the objects marked by the current collection: the
 * live bytes that scale the byte budget (#1105). Direct allocations (granule
 * class 0) and owned text buffers are not counted, so that budget never
 * exceeds one scaled from exact bytes. Counted while marking, where the header
 * is already in cache, rather than in the latency-bound sweep loop.
 * INVARIANT: zero outside gc_collect. */
static size_t gc_marked_granules = 0;

/* Follow the cached lazy tail iteratively, just like a cons tail. Pending
 * thunks reach their closure in slot 0; pending filters reach their predicate
 * in slot 0 and input collection in slot 1. The state marker is immediate. */
static Value gc_mark_host_tail(HostObject *h) {
    if (host_lazy_p((Value)h) || host_iterate_p((Value)h)) {
        gc_mark(h->cls);
        gc_mark(h->slots[0]);
        return h->slots[1];
    }
    for (int i = 0; i < HOST_SLOTS; i++) gc_mark(h->slots[i]);
    return h->cls;
}

/* Mark `v` and every object reachable from it. Children are marked recursively,
 * except that a list tail is followed in a loop so that long lists do not
 * deepen the C stack. Immediates and the null Value are ignored. */
static void gc_mark(Value v) {
    while (IS_PTR(v) && v != 0) {
        Obj *o = (Obj *)v;
        if (o->mark) return;
        o->mark = 1;
        gc_marked_granules += o->szc;
        if (o->type == T_CONS) {
            if (cons_meta_p(o)) {
                gc_mark(((MetaCons *)v)->meta); /* List metadata (#978). */
            }
            gc_mark(((Cons *)v)->head);
            v = ((Cons *)v)->tail; /* Iterate the tail to bound recursion. */
        } else if (o->type == T_FN) {
            Fn *f = (Fn *)v;
            for (int64_t i = 0; i < f->nfree; i++) gc_mark(f->freev[i]);
            return;
        } else if (o->type == T_SET) {
            Vec *vec = (Vec *)v;
            for (int64_t i = 0; i < vec->len; i++) gc_mark(vec->items[i]);
            return;
        } else if (o->type == T_VNODE) {
            VNode *nd = (VNode *)v;
            gc_mark(nd->edit); /* Keep the transient ownership token alive. */
            for (int i = 0; i < VWIDTH; i++) gc_mark(nd->slots[i]);
            return;
        } else if (o->type == T_VEC) {
            PVec *pv = (PVec *)v;
            gc_mark(pv->meta);
            gc_mark(pv->root);
            gc_mark(pv->tail);
            return;
        } else if (o->type == T_MAP) {
            Map *m = (Map *)v;
            gc_mark(m->meta);
            for (int64_t i = 0; i < m->n * 2; i++) gc_mark(m->kv[i]);
            return;
        } else if (o->type == T_HMAP || o->type == T_HSET) {
            gc_mark(((HMap *)v)->meta);
            gc_mark(((HMap *)v)->root);
            return;
        } else if (o->type == T_SMAP || o->type == T_SSET) {
            gc_mark(((Sorted *)v)->meta);
            gc_mark(((Sorted *)v)->cmp);
            gc_mark(((Sorted *)v)->root);
            return;
        } else if (o->type == T_TVEC) {
            TVec *tv = (TVec *)v;
            gc_mark(tv->root);
            gc_mark(tv->edit);
            v = tv->tail; /* Iterate the tail. */
        } else if (o->type == T_TBOX) {
            v = ((TBox *)v)->inner;
        } else if (o->type == T_REF) {
            gc_mark(((Ref *)v)->meta);    /* the atom's metadata map (#903) */
            gc_mark(((Ref *)v)->watches); /* the atom's watch map (#1129) */
            v = ((Ref *)v)->value; /* the referenced value or delay thunk (#280) */
        } else if (o->type == T_READER) {
            gc_mark(((Reader *)v)->jclass); /* class name symbol (#1085) */
            v = ((Reader *)v)->src;
        } else if (o->type == T_TNODE) {
            TNode *nd = (TNode *)v;
            gc_mark(nd->key);
            gc_mark(nd->val);
            gc_mark(nd->left);
            v = nd->right; /* Iterate the right child. */
        } else if (o->type == T_MNODE) {
            MNode *nd = (MNode *)v;
            int slots = 2 * __builtin_popcount(nd->bitmap);
            for (int i = 0; i < slots; i++) gc_mark(nd->arr[i]);
            return;
        } else if (o->type == T_MCOLL) {
            MColl *c = (MColl *)v;
            for (int64_t i = 0; i < c->n * 2; i++) gc_mark(c->pairs[i]);
            return;
        } else if (o->type == T_RECORD) {
            Record *r = (Record *)v;
            gc_mark(r->type_name);
            gc_mark(r->map);
            return;
        } else if (o->type == T_HOST) {
            v = gc_mark_host_tail((HostObject *)v);
        } else if (o->type == T_RATIO) {
            gc_mark(((Ratio *)v)->num); /* ADR-0027 (#912) */
            v = ((Ratio *)v)->den;
        } else if (o->type == T_BIGDEC) {
            v = ((BigDec *)v)->unscaled; /* ADR-0027 (#914) */
        } else if (sym_meta_p(o)) {
            v = ((MetaSym *)v)->meta; /* Symbol metadata (#987). */
        } else {
            return; /* Remaining object types are leaves. */
        }
    }
}

/* Types whose dead objects own a resource outside the heap (#479): the core's
 * own, and the types whose module registered a finalizer (#1208). The sweep
 * consults this table once per dead object and skips gc_finalize for the rest. */
static uint8_t gc_finalizer_types[T_TYPE_END] = {
    [T_STR] = 1, [T_SYM] = 1, [T_KW] = 1, [T_WRITER] = 1, [T_READER] = 1, [T_BYTES] = 1,
    [T_SBUILDER] = 1, [T_JAVA] = 1,
};
/* Whether a dead object of `type` needs gc_finalize before reuse. Pure. */
static int gc_type_needs_finalizer(int type) {
    return type >= 0 && type < T_TYPE_END && gc_finalizer_types[type];
}
/*
 * Release what a dead object owns outside the heap: an out-of-line text buffer,
 * a writer buffer or FILE*, a byte array, a JNI reference, or what a module's
 * registered finalizer releases (server descriptors).
 * Ownership: called once by gc_sweep, before the object returns to a free list.
 */
static void gc_finalize(Obj *o) {
    if (gc_module_finalizers[o->type]) {
        gc_module_finalizers[o->type](o);
        return;
    }
    switch (o->type) {
    case T_STR: case T_SYM: case T_KW: {
        /* Text that does not fit inline has its own buffer (#223, #479). */
        Str *s = (Str *)o;
        if (!str_text_inline(s)) free(s->data);
        return;
    }
    case T_WRITER: {
        Writer *w = (Writer *)o;
        free(w->buf);
        if (w->kind == WR_FILE && w->fp) fclose((FILE *)w->fp);
        return;
    }
    case T_READER: {
        Reader *r = (Reader *)o;
        if (r->kind == RD_FILE && r->fp) fclose((FILE *)r->fp);
        return;
    }
    case T_BYTES: free(((Bytes *)o)->data); return;
    case T_SBUILDER: free(((StrBuilder *)o)->buf); return;
    case T_JAVA:
        if (jvm_hooks.release) jvm_hooks.release(((JavaHandle *)o)->ref);
        return;
    }
}

/* Unlink every unmarked object from the all-objects list, finalize it when its
 * type owns external resources, and recycle it: a size-class object returns to
 * its free list, a direct allocation is freed. Survivors have their mark
 * cleared for the next collection; returns how many survived. */
static size_t gc_sweep(void) {
    Obj **pp = &all_objs;
    size_t live = 0;
    while (*pp) {
        Obj *o = *pp;
        if (o->mark) {
            live++;
            o->mark = 0;
            pp = &o->next_all;
        } else {
            *pp = o->next_all;
            if (gc_type_needs_finalizer(o->type)) gc_finalize(o);
            if (o->szc == 0) {
                free(o); /* Directly allocated large object. */
            } else {
                o->next_all = freelist[o->szc];
                freelist[o->szc] = o;
            }
        }
    }
    return live;
}

/* Literals and capture-free function values are cached after first construction.
 * GC: registered constants are permanent roots. */
#define CONST_MAX 8192
Value cljn_const_cache[CONST_MAX];
static int64_t const_hi = 0;
/*
 * Store `v` in the permanent constant cache at raw index `id`.
 *
 * ABI: CONST_MAX must match CONST_CACHE_MAX in clojure-codegen/src/constants.rs.
 * GC: does not allocate; the value becomes a root at the next collection.
 */
void cljn_const_register(Value id, Value v) {
    int64_t i = (int64_t)id;
    cljn_const_cache[i] = v;
    if (i + 1 > const_hi) const_hi = i + 1;
}
/* Mark the registered constants. Slot ids are reserved at compile time by every
 * site of the program, so the range is sparse: empty slots are skipped inline
 * instead of calling gc_mark for each (#480). Marking stays in slot order. */
static void gc_mark_consts(void) {
    for (int64_t i = 0; i < const_hi; i++) {
        Value v = cljn_const_cache[i];
        if (v != 0) {
            gc_mark(v);
        }
    }
}

/* Top-level `def` globals (ADR-0013 Gate 1). Initialized once in source order
 * before -main; permanent GC roots. Uninitialized slots hold 0 and are skipped
 * by gc_mark (which ignores the null Value). */
#define GLOBALS_MAX 8192
Value cljn_globals[GLOBALS_MAX];
static int64_t globals_hi = 0;
/*
 * Store `v` in global slot `idx` (raw index) and return it.
 *
 * ABI: GLOBALS_MAX must match GLOBALS_MAX in clojure-codegen/src/lib.rs; idx is a
 * raw index, not a tagged fixnum.
 * GC: does not allocate; `v` becomes a permanent root at the next collection.
 */
Value cljn_global_set(Value idx, Value v) {
    int64_t i = (int64_t)idx;
    cljn_globals[i] = v;
    if (i + 1 > globals_hi) globals_hi = i + 1;
    return v;
}
/* Read global slot `idx` (raw index). */
Value cljn_global_get(Value idx) { return cljn_globals[(int64_t)idx]; }
/* Mark the top-level `def` globals initialized so far. */
static void gc_mark_globals(void) {
    for (int64_t i = 0; i < globals_hi; i++) gc_mark(cljn_globals[i]);
}

static void gc_mark_method_table(void); /* fwd */
static void gc_mark_exceptions(void);   /* fwd */
static void gc_mark_dynvars(void);      /* fwd */
static void gc_mark_print_hook(void);   /* fwd */
static void gc_mark_stack_guard(void);  /* fwd */
/* Stop-the-world mark and sweep. Roots: the shadow stack `gc_stack[0..gc_sp)`,
 * the protocol method table, the exception in flight, the registered module
 * roots (multimethods), cached constants, built-in dynamic Vars, the print and
 * stack-overflow hooks and the globals. Dead keywords leave the intern table before the sweep; both
 * budgets restart, scaled by the survivors (#1010). */
static void gc_collect(void) {
    for (int64_t i = 0; i < gc_sp; i++) gc_mark(gc_stack[i]);
    gc_mark_method_table(); /* Permanent protocol keys and implementations. */
    gc_mark_exceptions();   /* Exception value currently in flight. */
    for (int i = 0; i < gc_root_marker_count; i++) gc_root_markers[i](); /* Module roots (#1208). */
    gc_mark_consts();       /* Cached constant vector literals. */
    gc_mark(gc_lazy_class); /* Shared LazySeq class-name symbol. */
    gc_mark_dynvars();      /* Built-in dynamic Vars. */
    gc_mark_print_hook();   /* Installed print-method hook (#391). */
    gc_mark_stack_guard();  /* Installed StackOverflowError hook (#1100). */
    gc_mark_globals();      /* Top-level def globals (ADR-0013). */
    kw_intern_sweep();      /* Drop dead keywords from the weak table (#478). */
    size_t live = gc_sweep();
    gc_budget = gc_budget_after(live, gc_marked_granules * SZC_GRAN);
    gc_marked_granules = 0;
    alloc_since_gc = 0;
    alloc_bytes_since_gc = 0;
}
