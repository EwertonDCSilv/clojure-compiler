/*
 * Specialized lazy sequence construction and filtering.
 *
 * A LazySeq uses the existing T_HOST layout. Pending raw thunks hold the
 * closure in slot 0, while pending filters hold their predicate and collection
 * in slots 0 and 1. Slot 2 is an immediate state marker; completed cells keep
 * only their cached result in slot 1. GC: gc_mark_host_tail traces both live
 * slots, and realization roots the cursor and item across every allocation.
 * ABI: cljn_lazy_filter in clojure-codegen/src/runtime_abi.rs.
 */

/* Closure call implementation in 100_exceptions.c. */
static Value call_fn1(Value f, Value a);

/* Create a pending LazySeq. Roots its two values across allocation; the
 * shared class-name symbol is permanently rooted by gc_collect. The state
 * marker is always an immediate. */
static Value host_lazy_allocate(Value first, Value second, Value state) {
    cljn_gc_push(first);
    cljn_gc_push(second);
    if (gc_lazy_class == NIL) {
        gc_lazy_class = cljn_sym("clojure.lang.LazySeq", 20);
    }
    HostObject *o = (HostObject *)obj_alloc(sizeof(HostObject), T_HOST);
    GC_INIT(o->cls, gc_lazy_class);
    GC_INIT(o->slots[0], first);
    GC_INIT(o->slots[1], second);
    GC_INIT(o->slots[2], state);
    o->slots[3] = NIL;
    cljn_gc_popn(2);
    return (Value)o;
}

/* Return a deferred filter without evaluating pred or coll. Allocates a
 * LazySeq and initializes the class symbol on first use; roots both inputs.
 * ABI: Runtime::lazy_filter in runtime_abi.rs. */
Value cljn_lazy_filter(Value pred, Value coll) {
    return host_lazy_allocate(pred, coll, LAZY_FILTER_PENDING);
}

/* Invoke pred as an ordinary IFn. The caller roots pred and item. Root the
 * callable wrapper across the call, including when pred is a Var or a map. */
static int lazy_filter_matches(Value pred, Value item) {
    Value f = cljn_as_fn(pred);
    cljn_gc_push(f);
    int matches = cljn_truthy(call_fn1(f, item));
    cljn_gc_popn(1);
    return matches;
}

/* Realize at most one matching item; the owner keeps pred and coll rooted.
 * The cursor remains rooted while first/rest or a predicate allocates, and
 * the matched item remains rooted until the result cons is constructed.
 * A throwing predicate leaves the owner pending; exception unwind restores
 * temporary roots. Work is proportional to the skipped prefix. */
static Value lazy_filter_step(Value pred, Value coll) {
    Value cursor = cljn_seq(coll);
    cljn_gc_push(cursor);
    while (cursor != NIL) {
        Value item = cljn_first(cursor);
        cljn_gc_push(item);
        if (lazy_filter_matches(pred, item)) {
            Value tail = cljn_lazy_filter(pred, cljn_rest(cursor));
            Value result = cljn_cons(item, tail);
            cljn_gc_popn(2);
            return result;
        }
        cljn_gc_popn(1);
        cursor = cljn_seq(cljn_rest(cursor));
        gc_stack[gc_sp - 1] = cursor;
    }
    cljn_gc_popn(1);
    return NIL;
}
