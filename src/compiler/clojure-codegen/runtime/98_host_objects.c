/*
 * Instances of registered host classes without a dedicated runtime type
 * (ADR-0021): the Throwable family and java.lang.StackTraceElement (#325), and
 * java.util.concurrent.atomic.AtomicLong (#326).
 *
 * A T_HOST object holds its fully qualified class name symbol and HOST_SLOTS
 * Values. The compiled core assigns the slots per class (Throwable: message,
 * cause, data; StackTraceElement: class, method, file and line; AtomicLong: its
 * value) and dispatches host members on the class symbol, which is also the
 * object's type key, so `type` returns it. Only mutable classes such as AtomicLong
 * write slots after construction (single-threaded runtime: no atomicity is
 * needed). Objects compare by identity.
 *
 * GC: the class symbol and every slot are edges (gc_mark); only the constructor
 * allocates. The collector is non-moving and non-generational, so a slot write
 * needs no barrier. ABI: counterparts in clojure-codegen/src/runtime_abi.rs
 * (`host_object_*` fields).
 */

/* Abort unless `v` is a host object; generated callers guarantee the type. */
static HostObject *host_object_require(Value v) {
    if (obj_type(v) != T_HOST) {
        die("objeto do host: receptor inválido");
    }
    /* SAFETY: the type tag was checked above. */
    return (HostObject *)v;
}

/*
 * Allocate an instance of class `cls` (a symbol) whose slots are the items of
 * vector `fields`, in order; missing slots are nil. At most HOST_SLOTS fields.
 *
 * GC: roots `cls` and `fields` across the allocation; every slot is initialized
 * before any later allocation. Fatal for a non-symbol class or a field vector
 * that is not a vector of at most HOST_SLOTS items. O(HOST_SLOTS).
 */
Value cljn_host_object_new(Value cls, Value fields) {
    if (obj_type(cls) != T_SYM) {
        die("objeto do host: classe deve ser um símbolo");
    }
    if (!cljn_truthy(cljn_vectorp(fields))) {
        die("objeto do host: campos devem ser um vetor");
    }
    int64_t n = FIX(cljn_count(fields));
    if (n > HOST_SLOTS) {
        die("objeto do host: campos demais");
    }
    gc_stack[gc_sp++] = cls;
    gc_stack[gc_sp++] = fields;
    HostObject *o = (HostObject *)obj_alloc(sizeof(HostObject), T_HOST);
    gc_sp -= 2;
    o->cls = cls;
    for (int64_t i = 0; i < HOST_SLOTS; i++) {
        o->slots[i] = i < n ? cljn_nth(fields, MK_FIX(i)) : NIL;
    }
    return (Value)o;
}

/* The class name symbol of host object `v`, or nil for any other value. Does not
 * allocate. */
Value cljn_host_object_class(Value v) {
    return obj_type(v) == T_HOST ? ((HostObject *)v)->cls : NIL;
}

/* Slot `index` (a fixnum in [0, HOST_SLOTS)) of host object `v`. Fatal for any
 * other receiver or index. Does not allocate. */
Value cljn_host_object_slot(Value v, Value index) {
    HostObject *o = host_object_require(v);
    if (!IS_FIX(index) || FIX(index) < 0 || FIX(index) >= HOST_SLOTS) {
        die("objeto do host: índice de campo inválido");
    }
    return o->slots[FIX(index)];
}

/* Store `value` in slot `index` (a fixnum in [0, HOST_SLOTS)) of host object `v`
 * and return `value`; backs mutable classes such as AtomicLong. Fatal for any
 * other receiver or index. Does not allocate. */
Value cljn_host_object_set(Value v, Value index, Value value) {
    HostObject *o = host_object_require(v);
    if (!IS_FIX(index) || FIX(index) < 0 || FIX(index) >= HOST_SLOTS) {
        die("objeto do host: índice de campo inválido");
    }
    o->slots[FIX(index)] = value;
    return value;
}
