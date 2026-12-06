
/*
 * Multimethod registration and invocation.
 *
 * Dispatch functions are process-lifetime entries keyed by raw method ID.
 * Implementations reuse the protocol method table with structural dispatch
 * values, falling back to the cached :default keyword.
 * GC: dispatch functions and :default are permanent roots.
 */
typedef struct MultiEntry { int64_t mid; Value fn; struct MultiEntry *next; } MultiEntry;
static MultiEntry *multi_table = NULL;
static Value cljn_default_kw = 0;
/* INVARIANT: 0 until first needed, then the permanent symbol java.lang.Object. */
static Value cljn_object_sym = 0;

/*
 * Register the dispatch function `fn` for raw multimethod ID `mid`. A keyword,
 * symbol or collection dispatch function, such as `(defmulti area :shape)`, is
 * stored as its cljn_as_fn wrapper (#317); other non-functions are kept and
 * rejected when called.
 * GC: `fn` must be rooted by the caller; it is rooted while a wrapper is
 * allocated, and the stored function becomes a permanent root.
 */
void cljn_multi_register(Value mid, Value fn) {
    cljn_gc_push(fn);
    Value callable = lookup_callable(fn) ? cljn_as_fn(fn) : fn;
    cljn_gc_popn(1);
    MultiEntry *e = xalloc(sizeof(MultiEntry));
    e->mid = (int64_t)mid; e->fn = callable; e->next = multi_table; multi_table = e;
}
static Value multi_dispatch_fn(int64_t mid) {
    for (MultiEntry *e = multi_table; e; e = e->next) if (e->mid == mid) return e->fn;
    return NIL;
}
/*
 * The implementation of `mid` for dispatch value `dv` that has no exact one: the
 * `java.lang.Object` method when `dv` is a symbol, since native class values are
 * class name symbols and every class isa Object on the JVM (#365); then the
 * `:default` method. NIL when neither exists. Allocates the cached keys once.
 * GC: `dv` must be rooted by the caller; the cached keys are permanent roots.
 */
static Value multi_fallback(int64_t mid, Value dv) {
    if (obj_type(dv) == T_SYM) {
        if (cljn_object_sym == 0) {
            cljn_object_sym = cljn_sym("java.lang.Object", 16);
        }
        Value impl = cljn_lookup_method((Value)mid, cljn_object_sym);
        if (impl != NIL) {
            return impl;
        }
    }
    if (cljn_default_kw == 0) {
        cljn_default_kw = cljn_kw("default", 7);
    }
    return cljn_lookup_method((Value)mid, cljn_default_kw);
}
/*
 * Dispatch and invoke a multimethod with raw argc and rooted argv pointer.
 *
 * Missing dispatch functions or implementations terminate with Portuguese
 * diagnostics. The dispatch value is rooted across lookup/default allocation.
 */
Value cljn_multi_call(Value mid, Value argc, Value argv_) {
    int64_t n = (int64_t)argc;
    Value *argv = (Value *)argv_;
    Value df = multi_dispatch_fn((int64_t)mid);
    if (obj_type(df) != T_FN) { fprintf(stderr, "erro: multimethod sem função de dispatch\n"); exit(1); }
    Value dv = ((FnCode)((Fn *)df)->code)(df, n, argv);
    gc_stack[gc_sp++] = dv;
    Value impl = cljn_lookup_method(mid, dv);
    if (impl == NIL) {
        impl = multi_fallback((int64_t)mid, dv);
    }
    gc_sp--;
    if (obj_type(impl) != T_FN) {
        fputs("erro: sem método de multimethod para o valor de dispatch: ", stderr);
        SB b; sb_init(&b); write_native(&b, dv, 0); fwrite(b.p, 1, b.len, stderr); free(b.p);
        fputc('\n', stderr);
        exit(1);
    }
    return ((FnCode)((Fn *)impl)->code)(impl, n, argv);
}
static void gc_mark_multi(void) {
    for (MultiEntry *e = multi_table; e; e = e->next) gc_mark(e->fn);
    if (cljn_default_kw) gc_mark(cljn_default_kw);
    if (cljn_object_sym) gc_mark(cljn_object_sym);
}
