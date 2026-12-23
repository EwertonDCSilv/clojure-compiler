
/*
 * Native throw and try/catch/finally control flow.
 *
 * setjmp/longjmp remain entirely inside cljn_try; generated Cranelift frames do
 * not contain setjmp state. Throw unwinds to the nearest Handler, which restores
 * both shadow-stack depth and no-GC nesting before invoking user handlers.
 *
 * ABI: body, catch, and finally are closures using (self, argc, argv).
 */

/* Entry point of a compiled function: (self, argc, argv). */
typedef Value (*FnCode)(Value, int64_t, Value *);
/* Call closure `f` with no arguments; `argv` is the unused shadow-stack top. */
static Value call_fn0(Value f) {
    return ((FnCode)((Fn *)f)->code)(f, 0, &gc_stack[gc_sp]);
}
/* Call closure `f` with `a`, pushed on the shadow stack for the duration of the
 * call so that `argv` points at rooted storage. */
static Value call_fn1(Value f, Value a) {
    gc_stack[gc_sp++] = a; /* arg no topo; argv aponta pra ele (rooteado) */
    Value r = ((FnCode)((Fn *)f)->code)(f, 1, &gc_stack[gc_sp - 1]);
    gc_sp--;
    return r;
}
/* Call closure `f` with `a` and `b`, rooted on the shadow stack as in call_fn1. */
static Value call_fn2(Value f, Value a, Value b) {
    gc_stack[gc_sp] = a; gc_stack[gc_sp + 1] = b; gc_sp += 2;
    Value r = ((FnCode)((Fn *)f)->code)(f, 2, &gc_stack[gc_sp - 2]);
    gc_sp -= 2;
    return r;
}
/* Call closure `f` with `a`, `b` and `c`, rooted on the shadow stack as in
 * call_fn1. */
static Value call_fn3(Value f, Value a, Value b, Value c) {
    gc_stack[gc_sp] = a; gc_stack[gc_sp + 1] = b; gc_stack[gc_sp + 2] = c; gc_sp += 3;
    Value r = ((FnCode)((Fn *)f)->code)(f, 3, &gc_stack[gc_sp - 3]);
    gc_sp -= 3;
    return r;
}
/* One active cljn_try frame, linked to the enclosing one. `env` is the longjmp
 * target of cljn_throw; `saved_sp` and `saved_gc_disabled` restore the
 * shadow-stack depth and the no-GC nesting when an exception unwinds to it. */
typedef struct Handler {
    jmp_buf env;
    struct Handler *prev;
    size_t saved_sp;
    int saved_gc_disabled;
} Handler;
static Handler *handler_top = NULL;
static Value exception_value = NIL;

/*
 * Throw tagged Value `v` to the nearest active handler.
 *
 * Never returns normally when a handler exists. Without a handler, prints the
 * value and terminates. GC: exception_value is a permanent in-flight root.
 */
Value cljn_throw(Value v) {
    exception_value = v;
    if (handler_top == NULL) {
        SB b; sb_init(&b); write_native(&b, v, 0);
        fputs("exceção não capturada: ", stderr);
        fwrite(b.p, 1, b.len, stderr); fputc('\n', stderr);
        free(b.p);
        exit(1);
    }
    longjmp(handler_top->env, 1);
}

/*
 * Run `finally` and rethrow the in-flight exception `ex`.
 *
 * GC: `ex` stays rooted on the shadow stack while `finally` runs, since a throw
 * caught inside `finally` replaces exception_value. Never returns.
 */
static Value try_finally_rethrow(Value finally, Value ex) {
    gc_stack[gc_sp++] = ex;
    call_fn0(finally);
    gc_sp--;
    return cljn_throw(ex);
}

static void stack_guard_rearm(void); /* fwd: 102_stack_guard.c */
/* Unwind bookkeeping after a longjmp to handler `h`: pop it, restore the
 * shadow-stack depth and no-GC nesting saved when it was installed, and raise
 * a stack limit lowered by an overflow back to its armed value (#1100). */
static void try_restore(const Handler *h) {
    handler_top = h->prev;
    gc_sp = h->saved_sp;
    gc_disabled = h->saved_gc_disabled;
    stack_guard_rearm();
}

/*
 * Call `catch` with `ex` so that `finally` (non-nil) still runs when the catch
 * throws, including the rethrow of a typed catch whose classes do not match.
 * Returns the catch result (the caller then runs `finally`); when the catch
 * throws, runs `finally` and rethrows.
 */
static Value try_guarded_catch(Value catch, Value ex, Value finally) {
    Handler h;
    h.prev = handler_top;
    h.saved_sp = gc_sp;
    h.saved_gc_disabled = gc_disabled;
    if (setjmp(h.env) == 0) {
        handler_top = &h;
        Value result = call_fn1(catch, ex);
        handler_top = h.prev;
        return result;
    }
    try_restore(&h);
    return try_finally_rethrow(finally, exception_value);
}

/*
 * Invoke body with optional catch and finally closures.
 *
 * Catch receives the thrown Value. Finally runs after normal or caught exit, and
 * before the rethrow when there is no catch or the catch throws. Restores GC
 * bookkeeping on longjmp and returns the body/catch result.
 */
Value cljn_try(Value body, Value catch, Value finally) {
    Handler h;
    h.prev = handler_top;
    h.saved_sp = gc_sp;
    h.saved_gc_disabled = gc_disabled;
    Value result;
    if (setjmp(h.env) == 0) {
        handler_top = &h;
        result = call_fn0(body);
        handler_top = h.prev;
    } else {
        try_restore(&h);
        Value ex = exception_value;
        if (catch == NIL) {
            if (finally != NIL) {
                return try_finally_rethrow(finally, ex);
            }
            return cljn_throw(ex);
        }
        result = finally != NIL ? try_guarded_catch(catch, ex, finally) : call_fn1(catch, ex);
    }
    if (finally != NIL) {
        gc_stack[gc_sp++] = result;
        call_fn0(finally);
        gc_sp--;
    }
    return result;
}
/* Mark the most recently thrown exception value. */
/* Compiled-core function that throws the exception of calling non-function
 * `f` (#963), or 0 before the core installs it.
 * GC: a permanent root once installed, marked with exception_value. */
static Value not_fn_hook = 0;

/*
 * `(__cljn-not-fn-hook! f)`: installs `f`, a one-argument function, as the
 * thrower cljn_as_fn calls for a value that cannot be called; returns nil.
 * Does not allocate. ABI: counterpart `set_not_fn_hook` in
 * clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_set_not_fn_hook(Value f) {
    not_fn_hook = f;
    return NIL;
}

/* Throw the exception of calling non-function `f` through the installed hook;
 * before installation, or if the hook returns, the call is fatal.
 * GC: the caller roots `f`. Does not return. */
static void throw_not_fn(Value f) {
    if (not_fn_hook != 0) {
        call_fn1(not_fn_hook, f);
    }
    die("valor chamado não é uma função");
}

/* Compiled-core function that throws the exception of using a value as an
 * instance of a class it does not belong to (#1062), or 0 before the core
 * installs it. GC: a permanent root once installed, marked with
 * exception_value. */
static Value cast_hook = 0;

/*
 * `(__cljn-cast-hook! f)`: installs `f`, a two-argument function taking a
 * detail string and a value, as the thrower of the runtime's cast errors;
 * returns nil. For a nil value the detail is the JVM's NullPointerException
 * message; otherwise it is the name of the class the value is not an instance
 * of. Does not allocate. ABI: counterpart `set_cast_hook` in
 * clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_set_cast_hook(Value f) {
    cast_hook = f;
    return NIL;
}

/* Throw, through the installed cast hook, the JVM's exception of using `v` as
 * an instance of class `target`: the hook receives `null_message` for nil, the
 * NullPointerException message of the failing JVM operation, and the class
 * name otherwise, for its ClassCastException (#1062). Returns only when the
 * core has not installed the hook, or when `v` is nil and `null_message` is
 * NULL, so the caller keeps its fatal diagnostic.
 * GC: roots `v` while the detail string is allocated and the hook runs. */
static void throw_cast_error(const char *target, const char *null_message, Value v) {
    if (cast_hook == 0 || (v == NIL && null_message == NULL)) {
        return;
    }
    const char *detail = v == NIL ? null_message : target;
    cljn_gc_push(v);
    Value text = cljn_str_from(detail, (long)strlen(detail));
    call_fn2(cast_hook, text, gc_stack[gc_sp - 1]);
}

/* Compiled-core function that throws clojure.lang.ArityException (#1064), or
 * 0 before the core installs it. GC: a permanent root once installed, marked
 * with exception_value. */
static Value arity_hook = 0;

/*
 * `(__cljn-arity-hook! f)`: installs `f`, a two-argument function taking the
 * argument count and the called target, as the thrower of wrong-arity calls;
 * returns nil. The target is the JVM name string of a compiled function, or
 * the keyword, symbol or collection called as a function. Does not allocate.
 * ABI: counterpart `set_arity_hook` in clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_set_arity_hook(Value f) {
    arity_hook = f;
    return NIL;
}

/* Throw, through the installed arity hook, the ArityException of passing
 * `argc` arguments to `target` (#1064). Before installation, or if the hook
 * returns, the call is fatal with the Portuguese diagnostic.
 * GC: `target` need not be rooted; call_fn2 roots it before the hook
 * allocates. Does not return. */
static void throw_arity(int64_t argc, Value target) {
    if (arity_hook != 0) {
        call_fn2(arity_hook, MK_FIX(argc), target);
    }
    fprintf(stderr, "erro: aridade errada (recebeu %ld argumentos)\n", (long)argc);
    exit(1);
}

/*
 * Throw the ArityException of a compiled function entry whose declared
 * arities do not accept raw count `argc` (#1064). `bytes` and `len` are the
 * UTF-8 JVM name of the function, static object data of the program; the
 * runtime allocates the name string. Fatal before the core installs its hook.
 * ABI: counterpart `throw_arity` in clojure-codegen/src/runtime_abi.rs;
 * replaces `cljn_check_arity` in generated entries. Does not return.
 */
void cljn_throw_arity(Value argc, Value bytes, Value len) {
    /* SAFETY: generated code passes the address of `len` bytes of object data. */
    Value name = cljn_str_from((const char *)bytes, (long)len);
    throw_arity((int64_t)argc, name);
}

/* Throw the exception of using `v` as a java.lang.Number in operation `op`:
 * a Java handle throws its catchable unsupported-operation error (#602);
 * another value throws the JVM's ClassCastException, or for nil the
 * NullPointerException of `Object.getClass()`, through the cast hook (#1062).
 * Before the core installs the hook the call is fatal with the Portuguese
 * diagnostic. Does not return. */
static void throw_not_number(Value v, const char *op) {
    java_unsupported_check(v, op);
    throw_cast_error("java.lang.Number", "Cannot invoke \"Object.getClass()\" because \"x\" is null", v);
    fprintf(stderr, "erro: argumento não-numérico em %s\n", op);
    exit(1);
}

/* Contract in 00_types.c (#1063). GC: as throw_cast_error; does not return. */
static void die_cast(const char *target, const char *null_message, Value v, const char *fatal) {
    throw_cast_error(target, null_message, v);
    die(fatal);
}

static void gc_mark_exceptions(void) {
    gc_mark(exception_value);
    if (not_fn_hook != 0) {
        gc_mark(not_fn_hook);
    }
    if (cast_hook != 0) {
        gc_mark(cast_hook);
    }
    if (arity_hook != 0) {
        gc_mark(arity_hook);
    }
}
