/*
 * Specialized lazy sequence construction, filtering and fixnum ranges.
 *
 * A LazySeq uses the existing T_HOST layout. Pending raw thunks hold the
 * closure in slot 0, while pending filters hold their predicate and collection
 * in slots 0 and 1. Pending fixnum ranges (#1515) hold their next item and end
 * in slots 0 and 1 and their step in slot 3, all immediates. Slot 2 is an
 * immediate state marker; completed cells keep only their cached result in
 * slot 1. GC: gc_mark_host_tail traces slots 0 and 1, which covers every heap
 * value of a pending cell, and realization roots the cursor and item across
 * every allocation.
 * ABI: cljn_lazy_filter and cljn_lazy_range in clojure-codegen/src/runtime_abi.rs.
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
    HostObject *o = (HostObject *)obj_alloc(HOST_OBJECT_BYTES(HOST_SLOTS), T_HOST);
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

/* Items of one realized fixnum range chunk (#1515), as the JVM's LongRange. */
#define LAZY_RANGE_CHUNK 32

/* Return a pending range from `start` toward `end` by `step` when all three
 * are fixnums, and nil otherwise, for the compiled core's generic fallback.
 * The caller has checked that `start` is in bounds and `step` is nonzero.
 * Allocates one LazySeq; its slots hold only immediates.
 * ABI: Runtime::lazy_range in runtime_abi.rs. */
Value cljn_lazy_range(Value start, Value end, Value step) {
    if (!(IS_FIX(start) && IS_FIX(end) && IS_FIX(step))) return NIL;
    Value lazy = host_lazy_allocate(start, end, LAZY_RANGE_PENDING);
    GC_INIT(((HostObject *)lazy)->slots[3], step);
    return lazy;
}

/* Whether fixnum value `i` comes before `end` in the direction of `step`. */
static int lazy_range_in_bounds(int64_t i, int64_t end, int64_t step) {
    return step > 0 ? i < end : i > end;
}

/* Realize one chunk of a pending range whose next item `next` is in bounds:
 * up to LAZY_RANGE_CHUNK cons cells, then a pending range for the rest, or nil
 * at the end. Fixnums are at most 63 bits wide, so `i + step` cannot overflow
 * int64, and a sum outside the fixnum range is past the fixnum `end` and ends
 * the seq. Out of line, so the chunk buffer stays out of host_seq_value, which
 * every lazy seq realization runs. GC: every item is an immediate; cljn_cons
 * roots its tail across its allocation and nothing else allocates between the
 * calls. */
static __attribute__((noinline)) Value lazy_range_step(Value next, Value end, Value step) {
    int64_t items[LAZY_RANGE_CHUNK];
    int64_t i = FIX(next), stop = FIX(end), by = FIX(step);
    int n = 0;
    while (n < LAZY_RANGE_CHUNK && lazy_range_in_bounds(i, stop, by)) {
        items[n++] = i;
        i += by;
    }
    Value result = lazy_range_in_bounds(i, stop, by) ? cljn_lazy_range(MK_FIX(i), end, step) : NIL;
    while (n > 0) result = cljn_cons(MK_FIX(items[--n]), result);
    return result;
}
