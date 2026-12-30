
/*
 * Multimethod registration and invocation.
 *
 * Dispatch functions are process-lifetime entries keyed by raw method ID.
 * Implementations reuse the protocol method table with structural dispatch
 * values, falling back to the cached :default keyword. `cljn_multi_method`
 * answers `get-method` with the same lookup (#1002). Without an exact or class
 * method, the compiled core's isa hook may choose another dispatch value by a
 * hierarchy (#1272).
 * The function a `defmulti` defines is recorded with its number, so
 * `.getMethod` and `.dispatchFn` reach the table from that value (#1347).
 * GC: dispatch functions, recorded functions, :default and the isa hook are
 * permanent roots, which
 * gc_mark_multi marks once the first multimethod or the hook registers it
 * (#1208).
 */
/* `stub` is the multimethod's own function once cljn_multi_record names it
 * (#1347), else NIL. */
typedef struct MultiEntry { int64_t mid; Value fn; Value stub; struct MultiEntry *next; } MultiEntry;
static MultiEntry *multi_table = NULL;
static Value cljn_default_kw = 0;
/* Compiled-core function of (mid, dv, keys) that returns the dispatch value
 * among `keys` that `dv` reaches by `isa?`, or nil (#1272); 0 until the core
 * installs it with the first hierarchy. GC: a permanent root once installed,
 * marked by gc_mark_multi. */
static Value multi_isa_hook = 0;
static void gc_mark_multi(void); /* fwd */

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
    gc_register_roots(gc_mark_multi);
    MultiEntry *e = xalloc(sizeof(MultiEntry));
    e->mid = (int64_t)mid; e->fn = callable; e->stub = NIL; e->next = multi_table; multi_table = e;
}
/* Dispatch function registered for multimethod `mid`, or NIL. O(number of
 * multimethods); does not allocate. */
static Value multi_dispatch_fn(int64_t mid) {
    for (MultiEntry *e = multi_table; e; e = e->next) if (e->mid == mid) return e->fn;
    return NIL;
}
/* Whether method-table entry `e` is a class method of multimethod `mid` that
 * class name symbol `dv` reaches through the class hierarchy. Does not allocate. */
static int multi_class_entry_p(const MethodEntry *e, int64_t mid, Value dv) {
    return e->method_id == mid && class_symbol_isa(dv, e->key);
}

/* Throw `{:kind :ambiguous-dispatch :dispatch-value dv}` when several class
 * methods match `dv` and none is more specific (#417), where the JVM throws
 * IllegalArgumentException. GC: `dv` must be rooted by the caller; the map is
 * allocated with collection disabled. Does not return. */
static void multi_ambiguous(Value dv) {
    maybe_gc();
    gc_disabled++;
    Value m = cljn_map_alloc(2);
    cljn_map_set(m, 0, cljn_kw("kind", 4), cljn_kw("ambiguous-dispatch", 18));
    cljn_map_set(m, 1, cljn_kw("dispatch-value", 14), dv);
    gc_disabled--;
    cljn_throw(m);
}

/*
 * The method of `mid` for the most specific class that class name symbol `dv`
 * descends from (#417), as `isa?` selects among class dispatch values on the
 * JVM; java.lang.Object (#365) is an ancestor of every class name. NIL when no
 * class method matches. Throws through multi_ambiguous when the matches have no
 * single most specific class. O(methods * hierarchy).
 * GC: `dv` must be rooted by the caller.
 */
static Value multi_class_method(int64_t mid, Value dv) {
    const MethodEntry *best = NULL;
    for (const MethodEntry *e = method_table; e; e = e->next) {
        if (!multi_class_entry_p(e, mid, dv)) {
            continue;
        }
        if (best == NULL || (!cljn_equal_raw(e->key, best->key) && class_symbol_isa(e->key, best->key))) {
            best = e;
        }
    }
    if (best == NULL) {
        return NIL;
    }
    for (const MethodEntry *e = method_table; e; e = e->next) {
        if (multi_class_entry_p(e, mid, dv) && !class_symbol_isa(best->key, e->key)) {
            multi_ambiguous(dv);
        }
    }
    return best->impl;
}

/*
 * `(__cljn-multi-isa-hook! f)`: installs `f`, a three-argument function of a
 * multimethod ID fixnum, a dispatch value and the vector of the multimethod's
 * dispatch values, as the chooser of a hierarchy method (#1272); returns nil.
 * The compiled core installs it with its first hierarchy, so dispatch without
 * hierarchies never calls it. Does not allocate.
 * ABI: counterpart `set_multi_isa_hook` in clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_set_multi_isa_hook(Value f) {
    gc_register_roots(gc_mark_multi);
    multi_isa_hook = f;
    return NIL;
}

/* The vector of the dispatch values of the methods of `mid`, newest first.
 * Allocates. GC: the keys are permanent method-table roots; the vector is
 * rooted while it grows. O(methods). */
static Value multi_keys(int64_t mid) {
    cljn_gc_push(cljn_vec_empty());
    for (const MethodEntry *e = method_table; e; e = e->next) {
        if (e->method_id == mid) {
            gc_stack[gc_sp - 1] = cljn_vec_conj(gc_stack[gc_sp - 1], e->key);
        }
    }
    Value keys = gc_stack[gc_sp - 1];
    cljn_gc_popn(1);
    return keys;
}

/* The method of `mid` for the dispatch value the isa hook chooses for `dv`
 * among the multimethod's dispatch values (#1272), or NIL without a hook or a
 * choice. Allocates the key vector; the hook may throw on an ambiguous
 * dispatch. GC: `dv` must be rooted by the caller. O(methods) plus the hook. */
static Value multi_isa_method(int64_t mid, Value dv) {
    if (multi_isa_hook == 0) {
        return NIL;
    }
    Value keys = multi_keys(mid);
    Value key = call_fn3(multi_isa_hook, MK_FIX(mid), dv, keys);
    return key == NIL ? NIL : cljn_lookup_method((Value)mid, key);
}

/*
 * The implementation of `mid` for dispatch value `dv` that has no exact one: the
 * method of the most specific class `dv` descends from, when `dv` is a class
 * name symbol (#365, #417); then the method of the dispatch value the isa hook
 * chooses by a hierarchy (#1272); then the `:default` method. NIL when none
 * exists. Allocates the cached :default keyword once.
 * GC: `dv` must be rooted by the caller; the cached keyword is a permanent root.
 */
static Value multi_fallback(int64_t mid, Value dv) {
    Value impl = multi_class_method(mid, dv);
    if (impl != NIL) {
        return impl;
    }
    impl = multi_isa_method(mid, dv);
    if (impl != NIL) {
        return impl;
    }
    if (cljn_default_kw == 0) {
        gc_register_roots(gc_mark_multi); /* the keyword is a root from now on */
        cljn_default_kw = cljn_kw("default", 7);
    }
    return cljn_lookup_method((Value)mid, cljn_default_kw);
}
/*
 * Dispatch and invoke a multimethod with raw argc and rooted argv pointer.
 *
 * Missing dispatch functions or implementations terminate with Portuguese
 * diagnostics. The dispatch value is rooted across lookup/default allocation.
 * GC/ABI: a generic entry consumes its `argv` (#1510), so the dispatch
 * function gets a copy pushed above the caller's; the method gets `argv`.
 */
Value cljn_multi_call(Value mid, Value argc, Value argv_) {
    int64_t n = (int64_t)argc;
    Value *argv = (Value *)argv_;
    Value df = multi_dispatch_fn((int64_t)mid);
    if (obj_type(df) != T_FN) { fprintf(stderr, "erro: multimethod sem função de dispatch\n"); exit(1); }
    if ((size_t)(gc_sp + n) > GC_STACK_CAP) { fprintf(stderr, "erro: overflow do shadow-stack de GC\n"); exit(1); }
    for (int64_t i = 0; i < n; i++) gc_stack[gc_sp + i] = argv[i];
    gc_sp += n;
    Value dv = ((FnCode)((Fn *)df)->code)(df, n, &gc_stack[gc_sp - n]);
    gc_sp -= n;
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
/*
 * `(get-method multi dv)` (#1002): the method of multimethod number `mid`, a
 * fixnum, that a call dispatching on `dv` would run: the exact method, then the
 * most specific class method, then `:default`; NIL when none exists. Several
 * equally specific class methods throw `{:kind :ambiguous-dispatch}`, as
 * `multi_fallback` does. GC: roots `dv` while the cached :default keyword may
 * be allocated once. O(methods * hierarchy).
 * ABI: counterpart `multi_method` in clojure-codegen/src/runtime_abi.rs (binary).
 */
Value cljn_multi_method(Value mid, Value dv) {
    if (!IS_FIX(mid)) {
        die("get-method: identificador de multimethod inválido");
    }
    Value impl = cljn_lookup_method((Value)FIX(mid), dv);
    if (impl != NIL) {
        return impl;
    }
    cljn_gc_push(dv);
    impl = multi_fallback(FIX(mid), dv);
    cljn_gc_popn(1);
    return impl;
}
/*
 * `(.dispatchFn multi)` (#1347): the dispatch function registered for
 * multimethod number `mid`, a fixnum, as cljn_multi_register stored it (a
 * keyword's cljn_as_fn wrapper, for example), or NIL before registration.
 * Does not allocate. O(number of multimethods).
 * ABI: counterpart `multi_dispatch_fn` in clojure-codegen/src/runtime_abi.rs (unary).
 */
Value cljn_multi_dispatch_fn(Value mid) {
    if (!IS_FIX(mid)) {
        die(".dispatchFn: identificador de multimethod inválido");
    }
    return multi_dispatch_fn(FIX(mid));
}
/*
 * Record `f`, the function a top-level `defmulti` defines, as multimethod
 * number `mid`, which program initialization registered just before (#1347),
 * so that `(.getMethod f dv)` and `(.dispatchFn f)` find `mid` from `f` at run
 * time. Returns NIL; a `mid` without registration records nothing.
 * GC: `f` becomes a permanent root, marked by gc_mark_multi. Does not
 * allocate. O(number of multimethods).
 * ABI: counterpart `multi_record` in clojure-codegen/src/runtime_abi.rs (binary).
 */
Value cljn_multi_record(Value mid, Value f) {
    for (MultiEntry *e = multi_table; e; e = e->next) {
        if (IS_FIX(mid) && e->mid == FIX(mid)) {
            e->stub = f;
            break;
        }
    }
    return NIL;
}
/*
 * The number, a fixnum, of the multimethod whose recorded function is `f`
 * (cljn_multi_record, #1347), or NIL for any other value. Compares by
 * identity. Does not allocate. O(number of multimethods).
 * ABI: counterpart `multi_id` in clojure-codegen/src/runtime_abi.rs (unary).
 */
Value cljn_multi_id(Value f) {
    for (MultiEntry *e = multi_table; e; e = e->next) {
        if (f != NIL && e->stub == f) {
            return MK_FIX(e->mid);
        }
    }
    return NIL;
}
/* Mark every registered dispatch function and the cached `:default` keyword. */
static void gc_mark_multi(void) {
    for (MultiEntry *e = multi_table; e; e = e->next) {
        gc_mark(e->fn);
        if (e->stub != NIL) {
            gc_mark(e->stub);
        }
    }
    if (cljn_default_kw) gc_mark(cljn_default_kw);
    if (multi_isa_hook) gc_mark(multi_isa_hook);
}
