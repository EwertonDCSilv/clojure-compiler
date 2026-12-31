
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
/* The allocation counters and the budget live in cljn_alloc_state (00_types.c),
 * which generated code's inline allocation shares (#1172). The budget holds
 * precomputed limits from the survivors of the last collection, immutable
 * between collections, so allocation safepoints only compare. It is {0, 0}
 * until gc_init_env reads the collector switches, so the first allocation
 * reaches obj_alloc, which reads them.
 * ABI: data `cljn_alloc_state` of runtime/abi.tsv. */
CljnAllocState cljn_alloc_state;
#define alloc_since_gc (cljn_alloc_state.objects)
#define alloc_bytes_since_gc (cljn_alloc_state.bytes)
#define gc_budget (cljn_alloc_state.budget)
/* The generation policy (12_gc_generations.c, #1174) sets the budget after
 * every collection: fwd. `objects` and `bytes` are the objects the collection
 * marked besides those it re-traced, `allocated` the objects allocated since
 * the previous one. */
static int gc_policy_after_collection(int major, size_t objects, size_t bytes, size_t allocated);
static int gc_stress = -1;
/* CLJN_GC_VERIFY (ADR-0035): check each collection's minor marking against a
 * full mark and stop on an object the write barrier missed. -1 until read. */
static int gc_verify = -1;

static void gc_collect(void);       /* fwd (12_gc_generations.c) */
static void gc_collect_major(void); /* fwd (12_gc_generations.c) */
static void gc_retrace(Obj *o);    /* fwd (12_gc_generations.c) */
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

/* The non-moving allocator (11_gc_heap.c, #1316); its size classes are in
 * 00_types.c. */
static Obj *heap_alloc_small(unsigned c);  /* fwd (11_gc_heap.c) */
static Obj *heap_alloc_large(size_t size); /* fwd (11_gc_heap.c) */
static int heap_test_and_mark(Obj *o);     /* fwd (11_gc_heap.c) */
static int heap_is_marked(const Obj *o);   /* fwd (11_gc_heap.c) */
static void heap_after_mark(int clear);    /* fwd (11_gc_heap.c) */

/* Whether environment variable `name` enables its switch: it is set,
 * non-empty and does not start with `0`. */
static int gc_env_switch(const char *name) {
    const char *e = getenv(name);
    return (e && e[0] && e[0] != '0') ? 1 : 0;
}
/* The budget the allocators compare against for policy budget `budget`: none
 * under CLJN_GC_STRESS, so every allocation, generated code's inline ones
 * included, reaches obj_alloc, which collects; no limit under CLJN_GC_OFF, so
 * an inline allocation never needs obj_alloc for the budget (#1172). */
static GcBudget gc_mode_budget(GcBudget budget) {
    if (gc_off > 0) {
        return (GcBudget){SIZE_MAX, SIZE_MAX};
    }
    return gc_stress > 0 ? (GcBudget){0, 0} : budget;
}
/* Read the collector switches once: CLJN_GC_STRESS collects at every
 * safepoint, CLJN_GC_OFF disables collection and CLJN_GC_VERIFY checks the
 * write barrier at every collection (ADR-0035). */
static void gc_init_env(void) {
    gc_stress = gc_env_switch("CLJN_GC_STRESS");
    gc_off = gc_env_switch("CLJN_GC_OFF");
    gc_verify = gc_env_switch("CLJN_GC_VERIFY");
    gc_budget = gc_mode_budget((GcBudget){GC_OBJECT_BUDGET, GC_BYTE_BUDGET});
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
 * Collect the whole heap now, whatever budget remains, at a phase boundary
 * such as the end of program startup (#577): a major collection (ADR-0035). Skipped when the collector is off or a no-GC region is
 * active. GC: a safepoint like any allocation; callers keep live values rooted.
 */
CLJN_INTERNAL void gc_collect_at_phase_boundary(void) {
    if (gc_stress < 0) gc_init_env();
    if (gc_off || gc_disabled) return;
    gc_collect_major();
}

/* Allocate a `size`-byte object of type `type`, initializing only its header.
 * Sizes up to SZC_MAX are rounded to a 16-byte size class and served by its
 * slabs (heap_alloc_small); larger objects use malloc. Counts toward the object
 * and byte budgets. Fatal on OOM.
 * GC: a safepoint unless a no-GC region is active, so every live Value must be
 * rooted by the caller; the new object is unrooted on return. */
CLJN_INTERNAL Obj *obj_alloc(size_t size, int type) {
    /* Allocation is a safepoint unless a bounded no-GC region is active. The
     * stress switch is read once, so the fast path loads it once. */
    int stress = gc_stress;
    if (stress < 0) {
        gc_init_env();
        stress = gc_stress;
    }
    if (!gc_disabled && !gc_off && (stress || gc_budget_spent(alloc_since_gc, alloc_bytes_since_gc, gc_budget))) {
        gc_collect();
    }
    size_t asz = (size + (SZC_GRAN - 1)) & ~(size_t)(SZC_GRAN - 1);
    unsigned c = (unsigned)(asz / SZC_GRAN);
    Obj *o;
    if (c < NSZC) {
        o = heap_alloc_small(c);
    } else {
        o = heap_alloc_large(size);
        c = 0;
    }
    o->type = (uint8_t)type;
    o->mark = 0;
    o->hash = 0; /* A recycled keyword, MetaSym or string must not leak its tag or unit cache (#987, #1099). */
    o->szc = (uint16_t)c; /* Zero denotes a direct allocation. */
    alloc_since_gc++;
    alloc_bytes_since_gc += c ? asz : size;
    return o;
}

/* Longest text stored inside its Str object (#479): the object then fits a
 * small size class of at most 512 bytes, so short text costs no malloc and no
 * free. Fixed rather than derived from SZC_MAX, which grew past 512 bytes only
 * for the HAMT nodes (#1175). */
#define STR_INLINE_MAX (512 - sizeof(Str))
_Static_assert(512 <= SZC_MAX, "inline text fits a size class");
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
    GC_INIT(mc->c.head, ((const Cons *)cell)->head);
    GC_INIT(mc->c.tail, ((const Cons *)cell)->tail);
    mc->c.h.hash = CONS_META_FLAG;
    GC_INIT(mc->meta, meta);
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
    if (len <= STR_INLINE_MAX + sizeof(Str) - sizeof(MetaSym)) {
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
    GC_INIT(ms->meta, meta);
    return (Value)ms;
}

static void gc_mark(Value v);
/* Whether the marking in progress flags each object it marks OBJ_OLD (#1174).
 * A marking that no minor collection can follow leaves the headers unwritten,
 * which keeps full collections of small heaps as cheap as before ADR-0035.
 * INVARIANT: set by the collection that starts the marking; while a minor
 * collection may follow, every old object is flagged OBJ_OLD. */
static int gc_mark_sets_old = 1;
/* Size-class granules of the objects marked by the current collection: the
 * live bytes that scale the byte budget (#1105). Direct allocations (granule
 * class 0) and owned text buffers are not counted, so that budget never
 * exceeds one scaled from exact bytes. Counted while marking, where the header
 * is already in cache, rather than in the latency-bound sweep loop.
 * INVARIANT: zero outside gc_collect. */
static size_t gc_marked_granules = 0;
/* Objects marked by the current collection: the live objects that scale the
 * object budget. INVARIANT: zero outside gc_collect. */
static size_t gc_marked_objects = 0;
/* Old objects and their granules a minor collection re-traced from dirty
 * cards (12_gc_generations.c): counted by gc_marked_* but not promoted.
 * INVARIANT: zero outside gc_collect. */
static size_t gc_retraced_objects = 0;
static size_t gc_retraced_granules = 0;
/* Bytes of the out-of-line text buffers (gc_owned_alloc) of the strings,
 * symbols and keywords the current collection marked. A minor collection
 * counts them as promoted, so old garbage that holds large text brings the
 * next major collection forward. INVARIANT: zero outside gc_collect. */
static size_t gc_marked_text_bytes = 0;

/* Count the out-of-line text of leaf object `o` in gc_marked_text_bytes. */
static inline void gc_count_text(const Obj *o) {
    int text = o->type == T_STR || o->type == T_SYM || o->type == T_KW;
    if (text && !str_text_inline((const Str *)o)) {
        gc_marked_text_bytes += ((const Str *)o)->len;
    }
}

static void gc_mark_old(Value v);   /* gc_mark_with flagging OBJ_OLD */
static void gc_mark_plain(Value v); /* gc_mark_with leaving the headers */
/* Mark child `x` with the instance of gc_mark_with that `sets_old` selects,
 * testing in line for an immediate, which needs no call. */
static inline __attribute__((always_inline)) void gc_mark_child(Value x, const int sets_old) {
    if (IS_PTR(x) && x != 0) {
        if (sets_old) {
            gc_mark_old(x);
        } else {
            gc_mark_plain(x);
        }
    }
}
#define GC_MARK_CHILD(x) gc_mark_child((x), sets_old)

/* Mark the slots of deftype instance `h` past HOST_SLOTS (#1387). Kept out of
 * line so the marking loop of every other object keeps its code. `sets_old`
 * as gc_mark_with. */
static __attribute__((noinline)) void gc_mark_host_wide(HostObject *h, const int sets_old) {
    for (uint32_t i = HOST_SLOTS, n = host_slot_count(h); i < n; i++) {
        GC_MARK_CHILD(h->slots[i]);
    }
}

/* Follow the cached lazy tail iteratively, just like a cons tail. Pending
 * thunks reach their closure in slot 0; pending filters reach their predicate
 * in slot 0 and input collection in slot 1. The state marker is immediate.
 * `sets_old` as gc_mark_with. */
static inline __attribute__((always_inline)) Value gc_mark_host_tail(HostObject *h, const int sets_old) {
    if (host_lazy_p((Value)h) || host_iterate_p((Value)h)) {
        GC_MARK_CHILD(h->cls);
        GC_MARK_CHILD(h->slots[0]);
        return h->slots[1];
    }
    for (int i = 0; i < HOST_SLOTS; i++) GC_MARK_CHILD(h->slots[i]);
    if (__builtin_expect(h->h.hash > HOST_SLOTS, 0)) {
        gc_mark_host_wide(h, sets_old);
    }
    return h->cls;
}

/* Mark the children of transient vector `tv`. conj! and assoc! store into its
 * tail without a write barrier (70_transients.c), so the tail is traced again
 * even when already marked, and `tv`'s own card is dirtied, so the next minor
 * collection re-traces `tv`, and with it the tail, whether or not `tv` is
 * still reachable. INVARIANT: outside a collection, every transient vector
 * flagged OBJ_OLD is on a dirty card. O(VWIDTH) plus the children's marking. */
static void gc_mark_transient_vector(TVec *tv) {
    gc_mark(tv->root);
    gc_mark(tv->edit);
    GC_DIRTY(tv);
    if (IS_PTR(tv->tail) && tv->tail != 0 && heap_is_marked((Obj *)tv->tail)) {
        gc_retrace((Obj *)tv->tail);
    } else {
        gc_mark(tv->tail);
    }
}

/* Mark `v` and every object reachable from it. Children are marked recursively,
 * except that a list tail is followed in a loop so that long lists do not
 * deepen the C stack. Immediates and the null Value are ignored. `sets_old`,
 * a constant in each of its two instances, says whether each object marked
 * is flagged OBJ_OLD (gc_mark_sets_old), so neither tests it per object. */
static inline __attribute__((always_inline)) void gc_mark_with(Value v, const int sets_old) {
    while (IS_PTR(v) && v != 0) {
        Obj *o = (Obj *)v;
        if (heap_test_and_mark(o)) return;
        if (sets_old) {
            o->mark |= OBJ_OLD; /* the write barrier records stores into it from now on */
        }
        gc_marked_objects++;
        gc_marked_granules += o->szc;
        if (o->type == T_CONS) {
            if (cons_meta_p(o)) {
                GC_MARK_CHILD(((MetaCons *)v)->meta); /* List metadata (#978). */
            }
            GC_MARK_CHILD(((Cons *)v)->head);
            v = ((Cons *)v)->tail; /* Iterate the tail to bound recursion. */
        } else if (o->type == T_FN) {
            Fn *f = (Fn *)v;
            for (int64_t i = 0; i < f->nfree; i++) GC_MARK_CHILD(f->freev[i]);
            return;
        } else if (o->type == T_SET) {
            Vec *vec = (Vec *)v;
            for (int64_t i = 0; i < vec->len; i++) GC_MARK_CHILD(vec->items[i]);
            return;
        } else if (o->type == T_VNODE) {
            VNode *nd = (VNode *)v;
            GC_MARK_CHILD(nd->edit); /* Keep the transient ownership token alive. */
            for (int i = 0; i < VWIDTH; i++) GC_MARK_CHILD(nd->slots[i]);
            return;
        } else if (o->type == T_VEC) {
            PVec *pv = (PVec *)v;
            GC_MARK_CHILD(pv->meta);
            GC_MARK_CHILD(pv->root);
            GC_MARK_CHILD(pv->tail);
            return;
        } else if (o->type == T_MAP) {
            Map *m = (Map *)v;
            GC_MARK_CHILD(m->meta);
            for (int64_t i = 0; i < m->n * 2; i++) GC_MARK_CHILD(m->kv[i]);
            return;
        } else if (o->type == T_HMAP || o->type == T_HSET) {
            GC_MARK_CHILD(((HMap *)v)->meta);
            GC_MARK_CHILD(((HMap *)v)->root);
            return;
        } else if (o->type == T_SMAP || o->type == T_SSET) {
            GC_MARK_CHILD(((Sorted *)v)->meta);
            GC_MARK_CHILD(((Sorted *)v)->cmp);
            GC_MARK_CHILD(((Sorted *)v)->root);
            return;
        } else if (o->type == T_TVEC) {
            gc_mark_transient_vector((TVec *)v);
            return;
        } else if (o->type == T_TBOX) {
            v = ((TBox *)v)->inner;
        } else if (o->type == T_REF) {
            GC_MARK_CHILD(((Ref *)v)->meta);    /* the atom's metadata map (#903) */
            GC_MARK_CHILD(((Ref *)v)->watches); /* the atom's watch map (#1129) */
            v = ((Ref *)v)->value; /* the referenced value or delay thunk (#280) */
        } else if (o->type == T_READER) {
            GC_MARK_CHILD(((Reader *)v)->jclass); /* class name symbol (#1085) */
            v = ((Reader *)v)->src;
        } else if (o->type == T_TNODE) {
            TNode *nd = (TNode *)v;
            GC_MARK_CHILD(nd->key);
            GC_MARK_CHILD(nd->val);
            GC_MARK_CHILD(nd->left);
            v = nd->right; /* Iterate the right child. */
        } else if (o->type == T_MNODE) {
            MNode *nd = (MNode *)v;
            int slots = 2 * __builtin_popcount(nd->bitmap);
            for (int i = 0; i < slots; i++) GC_MARK_CHILD(nd->arr[i]);
            return;
        } else if (o->type == T_MCOLL) {
            MColl *c = (MColl *)v;
            for (int64_t i = 0; i < c->n * 2; i++) GC_MARK_CHILD(c->pairs[i]);
            return;
        } else if (o->type == T_RECORD) {
            Record *r = (Record *)v;
            GC_MARK_CHILD(r->type_name);
            GC_MARK_CHILD(r->map);
            GC_MARK_CHILD(r->keys);
            GC_MARK_CHILD(r->meta);
            for (int64_t i = 0; i < r->n; i++) GC_MARK_CHILD(r->vals[i]);
            return;
        } else if (o->type == T_HOST) {
            v = gc_mark_host_tail((HostObject *)v, sets_old);
        } else if (o->type == T_RATIO) {
            GC_MARK_CHILD(((Ratio *)v)->num); /* ADR-0027 (#912) */
            v = ((Ratio *)v)->den;
        } else if (o->type == T_BIGDEC) {
            v = ((BigDec *)v)->unscaled; /* ADR-0027 (#914) */
        } else if (sym_meta_p(o)) {
            v = ((MetaSym *)v)->meta; /* Symbol metadata (#987). */
        } else {
            gc_count_text(o);
            return; /* Remaining object types are leaves. */
        }
    }
}

static __attribute__((noinline)) void gc_mark_old(Value v) {
    gc_mark_with(v, 1);
}
static __attribute__((noinline)) void gc_mark_plain(Value v) {
    gc_mark_with(v, 0);
}
/* Mark `v` and every object reachable from it, flagging each OBJ_OLD while
 * gc_mark_sets_old is set. An immediate costs no call. */
static inline void gc_mark(Value v) {
    if (IS_PTR(v) && v != 0) {
        if (gc_mark_sets_old) {
            gc_mark_old(v);
        } else {
            gc_mark_plain(v);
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
/* Whether dead object `o` owns a resource outside the heap, so the sweep must
 * call gc_finalize: its type is a finalizer type, and a string, symbol or
 * keyword only when its text is out of line. Lets the sweep skip the call for
 * the common short text in line (#1372). Pure. */
static inline int gc_needs_finalize(const Obj *o) {
    if (!gc_type_needs_finalizer(o->type)) {
        return 0;
    }
    int text = o->type == T_STR || o->type == T_SYM || o->type == T_KW;
    return !text || !str_text_inline((const Str *)o);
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
/* Mark from every root: the shadow stack `gc_stack[0..gc_sp)`, the protocol
 * method table, the exception in flight, the registered module roots
 * (multimethods), cached constants, built-in dynamic Vars, the print and
 * stack-overflow hooks and the globals. A minor and a major collection both
 * mark all roots (ADR-0035); they differ in which marks are already set. */
static void gc_mark_roots(void) {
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
}
/* End a collection once it has marked (11_gc_heap.c, #1316, #1372): dead
 * keywords leave the intern table; the dead objects are finalized and their
 * slots return to the free lists; the generation policy sets the next
 * budget from the survivors (#1010, #1174). */
static void gc_finish_collection(int major) {
    kw_intern_sweep();      /* Drop dead keywords from the weak table (#478). */
    size_t text = major ? 0 : gc_marked_text_bytes; /* promoted text; a major keeps the old budget */
    int next_major = gc_policy_after_collection(major, gc_marked_objects - gc_retraced_objects,
                                                (gc_marked_granules - gc_retraced_granules) * SZC_GRAN + text,
                                                alloc_since_gc);
    heap_after_mark(next_major);
    gc_marked_objects = 0;
    gc_marked_granules = 0;
    gc_retraced_objects = 0;
    gc_retraced_granules = 0;
    gc_marked_text_bytes = 0;
    alloc_since_gc = 0;
    alloc_bytes_since_gc = 0;
}
