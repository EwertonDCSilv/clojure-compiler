/*
 * Core arithmetic, equality, predicates, and sequence operations.
 *
 * Numeric operations accept fixnums, boxed Longs (ADR-0026), boxed doubles and
 * Bytes (#461), which widen to the Long of the same value. Long overflow throws
 * the catchable ArithmeticException; a non-number operand throws the JVM's
 * ClassCastException, or NullPointerException for nil, through the core's cast
 * hook (#1062). `/` by zero throws the catchable ArithmeticException "Divide by
 * zero", except with a statically double operand, which follows IEEE 754 (#1473). A
 * Java handle operand instead throws the catchable
 * :jvm-unsupported-operation (#602), checked only on the failure path.
 * Equality is structural
 * across compatible collection representations and does not allocate.
 */
static intptr_t need_fix(Value v, const char *op) {
    v = num_unbyte(v);
    if (!IS_FIX(v)) {
        throw_not_number(v, op);
    }
    return FIX(v);
}
/* Box an IEEE-754 double. GC: allocates; heap operands stay rooted by the caller. */
CLJN_INTERNAL Value mk_float(double d) {
    Float *f = (Float *)obj_alloc(sizeof(Float), T_FLOAT);
    f->d = d;
    return (Value)f;
}
/* Reinterpret a raw 64-bit pattern as a double and box it (float literals). */
Value cljn_float_from_bits(Value bits) {
    double d;
    int64_t raw = (int64_t)bits;
    memcpy(&d, &raw, sizeof d);
    return mk_float(d);
}
/* Coerce a numeric Value to double, a BigInt correctly rounded (#911); a
 * non-number throws through throw_not_number (#1062, #602). */
CLJN_INTERNAL double num_to_double(Value v, const char *op) {
    if (num_is_exact(v)) return exact_to_double(v);
    if (IS_BYTE(v)) return (double)BYTE_VAL(v);
    if (obj_type(v) == T_FLOAT) return ((Float *)v)->d;
    throw_not_number(v, op);
    return 0.0;
}
/* The double of `v` in `*out` when `v` is a fixnum, converted as
 * exact_to_double does, or a Float; 0 for any other Value. Pure. */
static int num_fast_double(Value v, double *out) {
    if (IS_FIX(v)) {
        *out = (double)FIX(v);
        return 1;
    }
    if (obj_type(v) == T_FLOAT) {
        *out = ((const Float *)v)->d;
        return 1;
    }
    return 0;
}
/* Whether `a` and `b` are a fixnum or Float each and not two fixnums, with their
 * doubles in `*x` and `*y`: the double-first fast path of the arithmetic and the
 * ordering comparisons (#1181), which then compute what their general path does.
 * Pure. */
static int num_double_pair(Value a, Value b, double *x, double *y) {
    return !(IS_FIX(a) && IS_FIX(b)) && num_fast_double(a, x) && num_fast_double(b, y);
}
/* Add: exact for rationals and BigDecimals (#912, #914), otherwise promote to double. */
Value cljn_add(Value a, Value b) {
    double x, y;
    if (num_double_pair(a, b, &x, &y)) return mk_float(x + y);
    a = num_unbyte(a);
    b = num_unbyte(b);
    if (num_is_exact(a) && num_is_exact(b)) return exact_add(a, b, 1);
    return mk_float(num_to_double(a,"+") + num_to_double(b,"+"));
}
/* Subtract: exact for rationals and BigDecimals (#912, #914), otherwise promote to double. */
Value cljn_sub(Value a, Value b) {
    double x, y;
    if (num_double_pair(a, b, &x, &y)) return mk_float(x - y);
    a = num_unbyte(a);
    b = num_unbyte(b);
    if (num_is_exact(a) && num_is_exact(b)) return exact_add(a, b, -1);
    return mk_float(num_to_double(a,"-") - num_to_double(b,"-"));
}
/* Multiply: exact for rationals and BigDecimals (#912, #914), otherwise promote to double. */
Value cljn_mul(Value a, Value b) {
    double x, y;
    if (num_double_pair(a, b, &x, &y)) return mk_float(x * y);
    a = num_unbyte(a);
    b = num_unbyte(b);
    if (num_is_exact(a) && num_is_exact(b)) return exact_mul(a, b);
    return mk_float(num_to_double(a,"*") * num_to_double(b,"*"));
}
static int num_is_nan(Value v);
/* `(/ a b)` of two values of unknown type, as the JVM's divide(Object, Object):
 * exact numbers exactly (exact_div: an integer, Ratio or BigDecimal), otherwise a
 * double. A NaN operand is the result before any other test; then a zero divisor
 * throws the catchable ArithmeticException "Divide by zero", also for a double
 * operand (#1473), and a non-number throws as num_to_double does.
 * GC: may allocate. */
Value cljn_div(Value a, Value b) {
    double dividend, divisor;
    if (num_double_pair(a, b, &dividend, &divisor) && divisor != 0.0) {
        return mk_float(dividend / divisor);
    }
    if (num_is_nan(a)) return a;
    if (num_is_nan(b)) return b;
    a = num_unbyte(a);
    b = num_unbyte(b);
    if (num_is_exact(a) && num_is_exact(b)) return exact_div(a, b);
    double y = num_to_double(b, "/");
    if (y == 0.0) arith_exception("Divide by zero");
    return mk_float(num_to_double(a, "/") / y);
}
/* `(/ a b)` where `a` or `b` is statically a double, as the JVM's
 * divide(double, Object) and its siblings (#1473): both operands converted with
 * num_to_double and divided in IEEE 754, so a zero divisor gives ##Inf, ##-Inf or
 * ##NaN. The slow path of such a site in generated code; a non-number throws as
 * operator `/`. GC: may allocate. */
Value cljn_div_double(Value a, Value b) {
    double dividend = num_to_double(a, "/");
    return mk_float(dividend / num_to_double(b, "/"));
}
/* The operators that cljn_number_double_bits names in its exception, by code.
 * ABI: indexed by NumberOperator::abi_code in clojure-ir/src/double_op.rs. */
static const char *const number_operators[] = {
    "+", "-", "*", "/", "inc", "dec", "<", "<=", ">", ">=",
};
/* The IEEE-754 bits of the number `v` as a double (#1488), converted as
 * num_to_double converts it for the arithmetic of a double operand; a non-number
 * throws as operator `op` does. The slow path of an unboxed double operand in
 * generated code. ABI: returns the bits, not a Value. GC: allocates only to throw. */
int64_t cljn_number_double_bits(Value v, int64_t op) {
    size_t count = sizeof number_operators / sizeof number_operators[0];
    const char *name = op >= 0 && (size_t)op < count ? number_operators[op] : "+";
    double d = num_to_double(v, name);
    int64_t bits;
    memcpy(&bits, &d, sizeof bits);
    return bits;
}
/* `(quot a b)`: int_quot (26_bigint_division.c). GC: may allocate. */
Value cljn_quot(Value a, Value b) { return int_quot(a, b); }
/* `(mod a b)`: int_mod (26_bigint_division.c). GC: may allocate. */
Value cljn_mod(Value a, Value b) { return int_mod(a, b); }
/* Increment: exact for rationals and BigDecimals (#912, #914), otherwise promote to double. */
Value cljn_inc(Value a) {
    a = num_unbyte(a);
    if (num_is_exact(a)) return exact_add(a, MK_FIX(1), 1);
    return mk_float(num_to_double(a,"inc") + 1.0);
}
/* Decrement: exact for rationals and BigDecimals (#912, #914), otherwise promote to double. */
Value cljn_dec(Value a) {
    a = num_unbyte(a);
    if (num_is_exact(a)) return exact_add(a, MK_FIX(1), -1);
    return mk_float(num_to_double(a,"dec") - 1.0);
}

/* TRUEV or FALSEV for the C truth value `b`. */
CLJN_INTERNAL Value b2v(int b) { return b ? TRUEV : FALSEV; }
/* Return tagged boolean `a < b`: exact for rationals and BigDecimals (#912, #914), else as doubles. */
Value cljn_lt(Value a, Value b) {
    double x, y;
    if (num_double_pair(a, b, &x, &y)) return b2v(x < y);
    if (num_is_exact(a) && num_is_exact(b)) return b2v(exact_compare(a, b) < 0);
    return b2v(num_to_double(a, "<") < num_to_double(b, "<"));
}
/* Return tagged boolean `a <= b`. */
Value cljn_le(Value a, Value b) {
    double x, y;
    if (num_double_pair(a, b, &x, &y)) return b2v(x <= y);
    if (num_is_exact(a) && num_is_exact(b)) return b2v(exact_compare(a, b) <= 0);
    return b2v(num_to_double(a, "<=") <= num_to_double(b, "<="));
}
/* Return tagged boolean `a > b`. */
Value cljn_gt(Value a, Value b) {
    double x, y;
    if (num_double_pair(a, b, &x, &y)) return b2v(x > y);
    if (num_is_exact(a) && num_is_exact(b)) return b2v(exact_compare(a, b) > 0);
    return b2v(num_to_double(a, ">") > num_to_double(b, ">"));
}
/* Return tagged boolean `a >= b`. */
Value cljn_ge(Value a, Value b) {
    double x, y;
    if (num_double_pair(a, b, &x, &y)) return b2v(x >= y);
    if (num_is_exact(a) && num_is_exact(b)) return b2v(exact_compare(a, b) >= 0);
    return b2v(num_to_double(a, ">=") >= num_to_double(b, ">="));
}

/* Whether `v` is a NaN double; any other Value, numeric or not, is not.
 * `d != d` holds only for NaN, which avoids pulling <math.h> into the runtime. */
static int num_is_nan(Value v) {
    if (obj_type(v) != T_FLOAT) {
        return 0;
    }
    double d = ((Float *)v)->d;
    return d != d;
}
/* Greater of numbers `a` and `b`, as JVM `Numbers.max(Object, Object)` (#471):
 * a NaN operand is returned (the first when both are), otherwise `a` when
 * `a > b`, else `b`. The chosen operand is returned unconverted, so `(max 3 2.5)`
 * is the fixnum 3. Does not allocate; inputs need no rooting. A non-number
 * terminates with the `>` diagnostic. Generated code calls it only when the
 * inline both-fixnum test fails. ABI: `RuntimeAbi::max2` in runtime_abi.rs. */
Value cljn_max2(Value a, Value b) {
    if (num_is_nan(a)) {
        return a;
    }
    if (num_is_nan(b)) {
        return b;
    }
    return cljn_gt(a, b) == TRUEV ? a : b;
}
/* Lesser of numbers `a` and `b`, as JVM `Numbers.min(Object, Object)` (#471);
 * the mirror of cljn_max2 with `<`. Does not allocate. ABI: `RuntimeAbi::min2`. */
Value cljn_min2(Value a, Value b) {
    if (num_is_nan(a)) {
        return a;
    }
    if (num_is_nan(b)) {
        return b;
    }
    return cljn_lt(a, b) == TRUEV ? a : b;
}

/* Whether v participates in sequential equality as a vector or sequence. The
 * empty list is sequential, so it equals any other empty sequential value
 * (#1058). */
static int is_sequential(Value v) {
    int type = obj_type(v);
    return v == EMPTY || type == T_CONS || type == T_VEC || host_lazy_p(v) || host_iterate_p(v);
}

/* Walks a list or lazy seq using its tail, or a vector by index. The caller
 * holds the original input rooted throughout traversal. */
typedef struct { Value seq; int64_t index; } SeqCursor;

/* Read a sequential item without forcing the following cell.
 * MNOTFOUND is the end marker, distinct from a nil element. */
static Value seq_cursor_item(SeqCursor *cursor) {
    Value v = host_seq_cell(cursor->seq);
    if (obj_type(v) == T_CONS) {
        cursor->seq = ((Cons *)v)->tail;
        return ((Cons *)v)->head;
    }
    if (obj_type(v) == T_VEC && cursor->index < ((PVec *)v)->count) {
        return pv_nth((PVec *)v, cursor->index++);
    }
    return host_repeat_p(v) ? ((HostObject *)v)->slots[0] : MNOTFOUND;
}

/* Compare equally long sequences element by element. Roots the original
 * operands across realization and recursive equality. Stops at a mismatch. */
static int sequential_equal(Value a, Value b) {
    SeqCursor left = {a, 0}, right = {b, 0};
    cljn_gc_push(a);
    cljn_gc_push(b);
    int equal;
    for (;;) {
        Value x = seq_cursor_item(&left), y = seq_cursor_item(&right);
        if (x == MNOTFOUND || y == MNOTFOUND) {
            equal = x == y;
            break;
        }
        if (!cljn_equal_raw(x, y)) {
            equal = 0;
            break;
        }
    }
    cljn_gc_popn(2);
    return equal;
}
/*
 * Return raw structural equality for two Values.
 *
 * List, lazy seq and vector comparison may realize cells. Maps and sets compare
 * across implementations without insertion order. A Java handle asks the JVM
 * (#601), which may throw what its `equals` throws. Complexity is O(n) for
 * ordinary finite acyclic values and may recurse through nested collections.
 */
int cljn_equal_raw(Value a, Value b) {
    if (a == b) return 1;
    if (IS_FIX(a) && IS_FIX(b)) {
        return 0;
    }
    /* A Byte equals the Long of the same value, as Clojure = compares integers. */
    if (IS_BYTE(a) || IS_BYTE(b)) return num_unbyte(a) == num_unbyte(b);
    int ta = obj_type(a), tb = obj_type(b);
    if (ta == T_HOST) {
        /* Object.equals of a reified object (#1366), as Util.equiv calls it. */
        Value equals = host_capability(a, CORE_EQUALS);
        if (equals != NIL) return cljn_truthy(call_fn2(equals, a, b));
    }
    /* Keywords are interned (#478): a keyword equals only itself. */
    if (ta == T_KW || tb == T_KW) return 0;
    if ((ta == T_STR && tb == T_STR) || (ta == T_SYM && tb == T_SYM)) {
        Str *x = (Str *)a, *y = (Str *)b;
        /* An empty name may have NULL data, which memcmp must never receive. */
        return ta == tb && x->len == y->len && (x->len == 0 || memcmp(x->data, y->data, x->len) == 0);
    }
    /* Floats compare by value; fixnum vs float is unequal, matching Clojure =. */
    if (ta == T_FLOAT && tb == T_FLOAT) return ((Float *)a)->d == ((Float *)b)->d;
    if (num_is_exact(a) && num_is_exact(b)) return exact_equal(a, b); /* ADR-0026, ADR-0027 */
    if (is_sequential(a) && is_sequential(b))
        return sequential_equal(a, b);
    {
        int as = (ta == T_SET || ta == T_HSET || ta == T_SSET);
        int bs = (tb == T_SET || tb == T_HSET || tb == T_SSET);
        if (as && bs) {
            int64_t ca = (ta == T_HSET) ? ((HMap *)a)->count : (ta == T_SSET ? ((Sorted *)a)->count : ((Vec *)a)->len);
            int64_t cb = (tb == T_HSET) ? ((HMap *)b)->count : (tb == T_SSET ? ((Sorted *)b)->count : ((Vec *)b)->len);
            if (ca != cb) return 0;
            /* Every element of a must be present in b. */
            if (ta == T_HSET) return hnode_all_in(((HMap *)a)->root, b);
            if (ta == T_SSET) return tn_all_in(((Sorted *)a)->root, b);
            Vec *x = (Vec *)a;
            for (int64_t i = 0; i < x->len; i++)
                if (!cljn_truthy(cljn_contains(b, x->items[i]))) return 0;
            return 1;
        }
    }
    {
        int am = (ta == T_MAP || ta == T_HMAP || ta == T_SMAP);
        int bm = (tb == T_MAP || tb == T_HMAP || tb == T_SMAP);
        if (am && bm) {
            int64_t ca = (ta == T_HMAP) ? ((HMap *)a)->count : (ta == T_SMAP ? ((Sorted *)a)->count : ((Map *)a)->n);
            int64_t cb = (tb == T_HMAP) ? ((HMap *)b)->count : (tb == T_SMAP ? ((Sorted *)b)->count : ((Map *)b)->n);
            if (ca != cb) return 0;
            /* Every entry of a must be present and equal in b. */
            if (ta == T_HMAP) return hmap_node_subset(((HMap *)a)->root, b);
            if (ta == T_SMAP) return tn_map_subset(((Sorted *)a)->root, b);
            Map *x = (Map *)a;
            for (int64_t i = 0; i < x->n; i++) {
                Value k = x->kv[2 * i];
                if (!cljn_truthy(cljn_map_contains(b, k)) || !cljn_equal_raw(x->kv[2 * i + 1], cljn_map_get(b, k)))
                    return 0;
            }
            return 1;
        }
    }
    if (ta == T_RECORD && tb == T_RECORD) {
        return record_equal(a, b);
    }
    /* Host objects of the same value class compare their first two slots. */
    if (host_same_value_class(a, b)) {
        const HostObject *x = (const HostObject *)a, *y = (const HostObject *)b;
        return cljn_equal_raw(x->slots[0], y->slots[0]) && cljn_equal_raw(x->slots[1], y->slots[1]);
    }
    /* A Java handle compares through `equals`, with Clojure's numeric
     * categories (#601); every native pair has returned above. */
    if (ta == T_JAVA || tb == T_JAVA) return (int)jvm_hooks.relate(JAVA_EQUIV, a, b);
    return 0;
}
/* Return tagged boolean structural equality; see cljn_equal_raw. */
Value cljn_eq(Value a, Value b) { return b2v(cljn_equal_raw(a,b)); }
/*
 * `(identical? a b)`: tagged true when `a` and `b` are the same object. Immediates
 * (fixnums, characters, nil, booleans) are identical when equal, and keywords are
 * interned (#478), so equal keywords are one object, as on the JVM. Symbols and
 * strings compare by reference, as uninterned JVM values do. Two handles are
 * identical when they hold the same Java object (#601).
 * Pure; does not allocate. ABI: counterpart `identical` in
 * clojure-codegen/src/runtime_abi.rs (issue #349).
 */
Value cljn_identical(Value a, Value b) {
    if (a == b) return TRUEV;
    return b2v(obj_type(a) == T_JAVA && obj_type(b) == T_JAVA && jvm_hooks.relate(JAVA_SAME, a, b));
}

/* Convert a fixnum to a character, or return a character unchanged. Another
 * number is fatal; a non-number throws the JVM's ClassCastException, or for
 * nil its NullPointerException, through the cast hook (#1063). */
Value cljn_char(Value x) {
    x = num_unbyte(x);
    if (IS_CHAR(x)) return x;
    if (IS_FIX(x)) return MK_CHAR((uint32_t)FIX(x));
    if (obj_type(x) != T_FLOAT && !num_is_exact(x)) {
        die_cast("java.lang.Number",
                 "Cannot invoke \"java.lang.Number.longValue()\" because \"x\" is null", x,
                 "char: esperava inteiro ou char");
    }
    die("char: esperava inteiro ou char");
    return NIL;
}
/* Return tagged boolean indicating whether `x` is an immediate character. */
Value cljn_charp(Value x) { return b2v(IS_CHAR(x)); }
/* Coerce a number to a boxed double (fixnum or float). */
Value cljn_double(Value x) {
    if (obj_type(x) == T_FLOAT) return x;
    return mk_float(num_to_double(x, "double"));
}
/* Return tagged boolean indicating whether `x` is a boxed float. */
Value cljn_floatp(Value x) { return b2v(obj_type(x) == T_FLOAT); }
/* Return tagged boolean indicating whether `x` is a string. */
Value cljn_stringp(Value x) { return b2v(obj_type(x) == T_STR); }
/* `(int? x)`: a fixnum, boxed Long or Byte (#461), not a BigInt (#911). Pure. */
Value cljn_intp(Value x) { return b2v(num_is_int64(x) || IS_BYTE(x)); }
/*
 * `(unchecked-byte x)` (#461): the Byte holding the low 8 bits of the two's
 * complement of `x`, a fixnum, Byte or double (truncated toward zero first, as
 * the JVM narrows a double to long). Immediate result; does not allocate.
 * Fatal "argumento não-numérico" for other Values; a double outside the long
 * range throws as `long` does (81_long_bits.c). ABI: counterpart `unchecked_byte` in
 * clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_long(Value x); /* fwd (81_long_bits.c) */
Value cljn_unchecked_byte(Value x) {
    if (obj_type(x) == T_FLOAT) {
        x = cljn_long(x);
    }
    return MK_BYTE(need_fix(x, "unchecked-byte"));
}
/* Return tagged boolean indicating whether `x` is a keyword. */
Value cljn_keywordp(Value x) { return b2v(obj_type(x) == T_KW); }
/*
 * `(seq? x)`: tagged true for cons cells and the empty list, the native seqs.
 *
 * Vectors, maps, sets, strings and nil are not seqs. Pure; does not allocate.
 * ABI: counterpart `seqp` in clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_seqp(Value x) {
    return b2v(x == EMPTY || obj_type(x) == T_CONS || host_repeat_p(x) ||
               host_lazy_p(x) || host_iterate_p(x));
}
/* Return tagged boolean indicating whether `x` is a symbol. */
Value cljn_symbolp(Value x) { return b2v(obj_type(x) == T_SYM); }
/* Return tagged boolean indicating whether `x` is a persistent or transient vector. */
Value cljn_vectorp(Value x) { int t = obj_type(x); return b2v(t == T_VEC || t == T_TVEC); }
/* Return tagged boolean indicating whether `x` is a map: an array, hash or sorted
 * map, or a record, which implements IPersistentMap (#1231). ABI: the tags of
 * MAP_TYPES in clojure-codegen/src/constants.rs. Pure. */
Value cljn_mapp(Value x) {
    int t = obj_type(x);
    return b2v(t == T_MAP || t == T_HMAP || t == T_SMAP || t == T_RECORD);
}
/* Return tagged boolean indicating whether `x` is an immutable byte sequence. */
Value cljn_bytesp(Value x) { return b2v(obj_type(x) == T_BYTES); }
/*
 * Store the low 8 bits of fixnum `x` at fixnum index `i` of byte array `b` in
 * place, for `aset` (#452), and return NIL. Byte arrays are mutable, as JVM
 * byte[] values are.
 * ABI: Rust `bset` in clojure-codegen/src/runtime_abi.rs. The compiled `aset`
 * validates its arguments and the index first, so the fatal paths for a
 * non-bytes receiver, non-fixnum argument or out-of-range index are internal
 * errors. Does not allocate. O(1).
 */
Value cljn_bset(Value b, Value i, Value x) {
    if (obj_type(b) != T_BYTES) {
        die("aset: esperava bytes");
    }
    if (!IS_FIX(i) || !IS_FIX(x)) {
        die("aset: índice e valor devem ser inteiros");
    }
    Bytes *bb = (Bytes *)b;
    int64_t idx = FIX(i);
    if (idx < 0 || idx >= bb->len) {
        die("aset: índice fora dos limites");
    }
    bb->data[idx] = (uint8_t)FIX(x);
    return NIL;
}

/* Return raw C truthiness: only NIL and FALSEV are false. */
int cljn_truthy(Value v) { return (v != NIL && v != FALSEV) ? 1 : 0; }
/* Return tagged logical negation according to Clojure truthiness. */
Value cljn_not(Value v) { return b2v(!cljn_truthy(v)); }
/* Return tagged boolean indicating exact NIL identity. */
Value cljn_nilp(Value v) { return b2v(v == NIL); }
/* Length of a checked native object array. Its storage is a private TVec. */
static int64_t object_array_size(Value v) {
    return ((TVec *)host_object_array_items(v))->count;
}

/* Return tagged emptiness for supported collections; unsupported values are false.
 * May realize a lazy seq or ask a Java handle (#600). The caller roots v. */
Value cljn_emptyp(Value v) {
    if (obj_type(v) == T_CONS) {
        return FALSEV;
    }
    if (host_eduction_p(v)) v = host_eduction_seq(v);
    v = host_lazy_force(v);
    if (v == EMPTY || v == NIL) return TRUEV;
    if (host_object_array_p(v)) return b2v(object_array_size(v) == 0);
    if (host_queue_p(v)) {
        v = host_queue_items(v); /* a PersistentQueue reads its items (#363) */
    }
    switch (obj_type(v)) {
        case T_STR: return b2v(((Str *)v)->len == 0);
        case T_SBUILDER: return b2v(((StrBuilder *)v)->len == 0); /* a CharSequence (#1293) */
        case T_SET: return b2v(((Vec *)v)->len == 0);
        case T_HSET: return b2v(((HMap *)v)->count == 0);
        case T_VEC: return b2v(((PVec *)v)->count == 0);
        case T_MAP: return b2v(((Map *)v)->n == 0);
        case T_HMAP: return b2v(((HMap *)v)->count == 0);
        case T_SMAP: case T_SSET: return b2v(((Sorted *)v)->count == 0);
        case T_RECORD: return b2v(FIX(cljn_count(v)) == 0);
        case T_BYTES: return b2v(((Bytes *)v)->len == 0);
        case T_JAVA: return java_collection(JAVA_EMPTY, v, NIL, NIL);
    }
    return FALSEV;
}
/* The first item of byte array `v` as a signed java.lang.Byte immediate
 * (#452), or NIL when empty. Does not allocate. */
static Value bytes_first(Value v) {
    const Bytes *b = (const Bytes *)v;
    return b->len > 0 ? MK_BYTE(b->data[0]) : NIL;
}
/*
 * The items of byte array `v` after the first, as a new list of signed
 * java.lang.Byte immediates (#452), or EMPTY.
 * GC: the caller roots `v`; the list under construction stays rooted across
 * each cons allocation, and its items are immediates. O(n) cells.
 */
static Value bytes_rest(Value v) {
    Value acc = EMPTY;
    cljn_gc_push(acc);
    for (int64_t i = ((Bytes *)v)->len - 1; i >= 1; i--) {
        acc = cljn_cons(MK_BYTE(((Bytes *)v)->data[i]), acc);
        gc_stack[gc_sp - 1] = acc;
    }
    cljn_gc_popn(1);
    return acc;
}
/* First element of a native array, which may be nil even when nonempty. */
static Value object_array_first(Value v) {
    return object_array_size(v) == 0 ? NIL : cljn_nth(host_object_array_items(v), MK_FIX(0));
}

/* Snapshot the remaining array items into a list. The caller roots the
 * array, which traces its storage; the partial list has its own root. */
static Value object_array_rest(Value v) {
    Value items = host_object_array_items(v);
    Value acc = EMPTY;
    cljn_gc_push(acc);
    for (int64_t i = object_array_size(v) - 1; i >= 1; i--) {
        acc = cljn_cons(cljn_nth(items, MK_FIX(i)), acc);
        gc_stack[gc_sp - 1] = acc;
    }
    cljn_gc_popn(1);
    return acc;
}

static Value first_general(Value v); /* fwd */
/*
 * Return the first item of a supported sequence or NIL when empty.
 *
 * A string yields its first UTF-16 unit (#216, #322); a map or record its first `[k v]`
 * entry in `keys` order (#316); a byte array its first signed Byte (#452). Hash-set order follows its internal traversal.
 * A Java Iterable or Map handle yields its first element or `[k v]` entry
 * through the bridge (#599); another handle throws :jvm-unsupported-operation.
 * Other invalid receivers are fatal. May allocate while materializing a hash, sorted,
 * map or record view; `v` must be rooted by the caller. An infinite repeat
 * (#415) yields its value.
 */
Value cljn_first(Value v) {
    if (obj_type(v) == T_CONS) {
        return ((Cons *)v)->head;
    }
    return first_general(v);
}
/* cljn_first of a value that is not a cons cell. Out of line so the cons path
 * of cljn_first saves no registers and sets no stack guard (#1375). */
static __attribute__((noinline)) Value first_general(Value v) {
    if (obj_type(v) == T_SBUILDER) return cljn_first(cljn_seq(v)); /* #1293 */
    v = host_seq_cell(v);
    if (host_object_array_p(v)) return object_array_first(v);
    if (v == EMPTY || v == NIL) return NIL;
    if (host_repeat_p(v)) {
        return ((HostObject *)v)->slots[0];
    }
    if (host_queue_p(v)) {
        v = host_queue_items(v); /* a PersistentQueue reads its items (#363) */
    }
    switch (obj_type(v)) {
        case T_CONS: return ((Cons *)v)->head;
        case T_SET: { Vec *x = (Vec *)v; return x->len > 0 ? x->items[0] : NIL; }
        case T_HSET: {
            cljn_gc_push(EMPTY);
            hmap_cons_walk(((HMap *)v)->root, 0);
            Value l = gc_stack[gc_sp - 1];
            cljn_gc_popn(1);
            return l == EMPTY ? NIL : ((Cons *)l)->head;
        }
        case T_VEC: { PVec *x = (PVec *)v; return x->count > 0 ? pv_nth(x, 0) : NIL; }
        case T_SMAP: case T_SSET: return cljn_sorted_first(v);
        case T_STR: {
            Value c = str_unit_at((Str *)v, 0);
            return c == MNOTFOUND ? NIL : c;
        }
        case T_MAP: case T_HMAP: case T_RECORD: {
            Value entries = map_entry_seq(v);
            return entries == EMPTY ? NIL : ((Cons *)entries)->head;
        }
        case T_BYTES: return bytes_first(v);
        case T_JAVA: {
            Value items = java_items(v, 1, "first"); /* Iterable or Map (#599) */
            return items == EMPTY ? NIL : ((Cons *)items)->head;
        }
    }
    throw_type_error(NOT_SEQABLE_PREFIX, v, "first: não é uma sequência");
    return NIL;
}
static Value rest_general(Value v); /* fwd */
/*
 * Return the remaining items as a sequence, or EMPTY when no items remain.
 *
 * Vectors, sets, strings (UTF-16 units, #216/#322), maps and records (`[k v]` entries,
 * #316) and byte arrays (signed Bytes, #452) are eagerly materialized as lists and therefore allocate O(n) cells;
 * `v` must be rooted by the caller. An infinite repeat (#415) is its own rest.
 * A Java Iterable or Map handle is materialized the same way, through the
 * bridge (#599). Any other receiver throws the JVM's catchable
 * IllegalArgumentException "Don't know how to create ISeq from: <class>" (#1061).
 */
Value cljn_rest(Value v) {
    if (obj_type(v) == T_CONS) {
        return ((Cons *)v)->tail;
    }
    return rest_general(v);
}
/* cljn_rest of a value that is not a cons cell. Out of line so the cons path
 * of cljn_rest saves no registers and sets no stack guard (#1375). */
static __attribute__((noinline)) Value rest_general(Value v) {
    if (obj_type(v) == T_SBUILDER) return cljn_rest(cljn_seq(v)); /* #1293 */
    v = host_seq_cell(v);
    if (host_object_array_p(v)) return object_array_rest(v);
    if (v == EMPTY || v == NIL) return EMPTY;
    if (host_repeat_p(v)) {
        return v;
    }
    if (host_queue_p(v)) {
        v = host_queue_items(v); /* a PersistentQueue reads its items (#363) */
    }
    if (obj_type(v) == T_CONS) return ((Cons *)v)->tail;
    if (obj_type(v) == T_HSET) {
        cljn_gc_push(EMPTY);
        hmap_cons_walk(((HMap *)v)->root, 0);
        Value l = gc_stack[gc_sp - 1];
        cljn_gc_popn(1);
        return l == EMPTY ? EMPTY : ((Cons *)l)->tail;
    }
    if (obj_type(v) == T_SMAP || obj_type(v) == T_SSET) {
        Value l = sorted_seq(v, obj_type(v) == T_SSET ? 0 : 2);
        return l == EMPTY ? EMPTY : ((Cons *)l)->tail;
    }
    if (obj_type(v) == T_SET || obj_type(v) == T_VEC) {
        int is_vec = obj_type(v) == T_VEC;
        int64_t len = is_vec ? ((PVec *)v)->count : ((Vec *)v)->len;
        Value acc = EMPTY;
        cljn_gc_push(acc);
        for (int64_t i = len - 1; i >= 1; i--) {
            Value el = is_vec ? pv_nth((PVec *)v, i) : ((Vec *)v)->items[i];
            acc = cljn_cons(el, acc);
            gc_stack[gc_sp - 1] = acc;
        }
        cljn_gc_popn(1);
        return acc;
    }
    if (obj_type(v) == T_STR) return str_unit_seq(v, 1);
    if (obj_type(v) == T_BYTES) return bytes_rest(v);
    if (obj_type(v) == T_MAP || obj_type(v) == T_HMAP || obj_type(v) == T_RECORD) {
        Value entries = map_entry_seq(v);
        return entries == EMPTY ? EMPTY : ((Cons *)entries)->tail;
    }
    if (obj_type(v) == T_JAVA) {
        Value items = java_items(v, -1, "rest"); /* Iterable or Map (#599) */
        return items == EMPTY ? EMPTY : ((Cons *)items)->tail;
    }
    throw_type_error(NOT_SEQABLE_PREFIX, v, "rest: não é uma sequência");
    return EMPTY;
}
/* Convert a rooted, nonempty value to its seq. A realized lazy cell's cached
 * result stays reachable through v. GC: root a freshly obtained head across
 * rest and cons; cons roots its tail. */
static Value seq_nonempty(Value v) {
    if (host_lazy_p(v)) return ((HostObject *)v)->slots[1];
    if (cljn_seqp(v) == TRUEV) return v;
    Value head = cljn_first(v);
    cljn_gc_push(head);
    Value tail = cljn_rest(v);
    Value result = cljn_cons(head, tail);
    cljn_gc_popn(1);
    return result;
}

/* Return the seq of v, or nil for empty. Concrete cons cells are returned
 * directly; LinkedList reads its snapshot, lazy seqs realize as before, and
 * other collections materialize first/rest. GC: roots the input across
 * realization; allocation and failures follow first/rest.
 * ABI: Runtime::seq in runtime_abi.rs. */
static Value call_fn1(Value f, Value a); /* fwd: 100_exceptions.c */
Value cljn_seq(Value v) {
    if (v == NIL || v == EMPTY) return NIL;
    if (obj_type(v) == T_CONS) return v;
    Value seq_method = host_capability(v, CORE_SEQ);
    if (seq_method != NIL) return call_fn1(seq_method, v); /* Seqable.seq (#1366) */
    if (host_class_p(v, "java.util.LinkedList")) v = ((HostObject *)v)->slots[0];
    if (host_eduction_p(v)) v = host_eduction_seq(v); /* a fresh seq (#885) */
    /* A StringBuilder is a CharSequence: its units at this moment (#1293). GC:
     * the caller roots the builder; the snapshot is rooted below. */
    if (obj_type(v) == T_SBUILDER) v = cljn_sb_to_string(v);
    cljn_gc_push(v);
    Value result = cljn_truthy(cljn_emptyp(v)) ? NIL : seq_nonempty(v);
    cljn_gc_popn(1);
    return result;
}

/* Whether `v` is a long, double, boolean, keyword or symbol, which the JVM's
 * `count` rejects. Characters are left out until their class is native
 * (#1094). Pure. */
static int count_unsupported(Value v) {
    int t = obj_type(v);
    return IS_FIX(v) || v == TRUEV || v == FALSEV || t == T_FLOAT || t == T_KW || t == T_SYM;
}

/* Count list cells, realizing lazy tails on demand. The original input remains
 * rooted by the caller. An infinite repeat tail throws the usual count error;
 * a scalar throws the JVM's UnsupportedOperationException (#1063). */
static int64_t count_seq(Value v) {
    int64_t n = 0;
    for (;;) {
        v = host_lazy_force(v);
        if (obj_type(v) != T_CONS) break;
        n++;
        v = ((Cons *)v)->tail;
    }
    if (host_repeat_p(v) || host_iterate_p(v)) host_infinite_sequence("count");
    if (n == 0 && count_unsupported(v)) {
        throw_type_error(COUNT_UNSUPPORTED_PREFIX, v, "count: tipo sem contagem");
    }
    return n;
}

/*
 * Return a tagged fixnum count.
 *
 * Flat and tree collections are O(1); cons lists are O(n). A string counts its
 * UTF-16 units, as on the JVM (#216, #322): O(n) on the first call, which
 * caches the count in the string header, and O(1) afterwards (#1099); a
 * StringBuilder its UTF-16 units in O(1) (#1293). An
 * infinite repeat (#415) throws the catchable :infinite-sequence error, where
 * the JVM never returns. A number, boolean, keyword or symbol throws the JVM's
 * UnsupportedOperationException (#1063).
 */
Value cljn_count(Value v) {
    if (host_object_array_p(v)) return MK_FIX(object_array_size(v));
    Value count_method = host_capability(v, CORE_COUNT);
    if (count_method != NIL) return call_fn1(count_method, v); /* Counted.count (#1366) */
    if (host_eduction_p(v)) { /* the JVM's Eduction is not Counted (#885) */
        throw_type_error(COUNT_UNSUPPORTED_PREFIX, v, "count: tipo sem contagem");
    }
    if (host_queue_p(v)) {
        v = host_queue_items(v); /* a PersistentQueue reads its items (#363) */
    }
    switch (obj_type(v)) {
        case T_STR: return MK_FIX(str_units_before((Str *)v, ((Str *)v)->len));
        case T_SBUILDER: return MK_FIX(((StrBuilder *)v)->units); /* #1293 */
        case T_BYTES: return MK_FIX(((Bytes *)v)->len);
        case T_SET: return MK_FIX(((Vec *)v)->len);
        case T_HSET: return MK_FIX(((HMap *)v)->count);
        case T_VEC: return MK_FIX(((PVec *)v)->count);
        case T_MAP: return MK_FIX(((Map *)v)->n);
        case T_HMAP: return MK_FIX(((HMap *)v)->count);
        case T_SMAP: case T_SSET: return MK_FIX(((Sorted *)v)->count);
        case T_TVEC: return MK_FIX(((PVec *)v)->count);
        case T_TBOX: return cljn_count(((TBox *)v)->inner);
        case T_RECORD: return MK_FIX(record_count(v));
        case T_JAVA: return java_collection(JAVA_COUNT, v, NIL, NIL);
    }
    return MK_FIX(count_seq(v));
}

/* -- Symbol and keyword names --------------------------------------------- */

/*
 * Return the index of the `/` that separates a namespace in `s`, or `s->len`.
 *
 * The first `/` separates; a lone "/" has no namespace, and "ns//" names "/".
 * Pure; does not allocate. O(len).
 */
CLJN_INTERNAL size_t named_slash(const Str *s) {
    if (s->len <= 1) {
        return s->len;
    }
    const char *slash = memchr(s->data, '/', s->len - 1);
    return slash ? (size_t)(slash - s->data) : s->len;
}
/* Whether `x` is a keyword or symbol, whose Str text is `ns/name` or `name`. */
static int is_named(Value x) {
    int t = obj_type(x);
    return t == T_KW || t == T_SYM;
}
/*
 * `(name x)`: the name part of a keyword or symbol, or a string unchanged.
 *
 * Accepts strings, keywords and symbols; another Value throws the JVM's
 * ClassCastException, or for nil its NullPointerException (#1063). Allocates
 * the result string for keywords and symbols; `x` must be rooted by the caller.
 * ABI: counterpart `name` in clojure-codegen/src/runtime_abi.rs. O(len).
 */
Value cljn_name(Value x) {
    if (obj_type(x) == T_STR) {
        return x;
    }
    if (!is_named(x)) {
        die_cast("clojure.lang.Named",
                 "Cannot invoke \"clojure.lang.Named.getName()\" because \"x\" is null", x,
                 "name: esperava string, keyword ou símbolo");
    }
    Str *s = (Str *)x;
    size_t slash = named_slash(s);
    size_t start = (slash < s->len) ? slash + 1 : 0;
    return cljn_str_from(s->data + start, (long)(s->len - start));
}
/*
 * `(namespace x)`: the namespace string of a keyword or symbol, or nil.
 *
 * Another Value throws the JVM's ClassCastException, or for nil its
 * NullPointerException (#1063). Allocates the result; `x` must be rooted by
 * the caller. ABI: counterpart `namespace` in clojure-codegen/src/runtime_abi.rs. O(len).
 */
Value cljn_namespace(Value x) {
    if (!is_named(x)) {
        die_cast("clojure.lang.Named",
                 "Cannot invoke \"clojure.lang.Named.getNamespace()\" because \"x\" is null", x,
                 "namespace: esperava keyword ou símbolo");
    }
    Str *s = (Str *)x;
    size_t slash = named_slash(s);
    return (slash < s->len) ? cljn_str_from(s->data, (long)slash) : NIL;
}
/* JVM message of `symbol` given a value it cannot convert. */
static const char NO_SYMBOL_CONVERSION[] = "no conversion to symbol";
/* Require `ns` (nil or a string) and `name` (a string) of `symbol` or
 * `keyword`: a non-string throws the JVM's ClassCastException (#1063); a nil
 * name keeps the fatal `fatal`. */
static void require_name_parts(Value ns, Value name, const char *fatal) {
    if (ns != NIL && obj_type(ns) != T_STR) {
        die_cast("java.lang.String", NULL, ns, fatal);
    }
    if (obj_type(name) != T_STR) {
        die_cast("java.lang.String", NULL, name, fatal);
    }
}
/*
 * `(symbol x)`: a symbol with the text of a string or keyword; a symbol unchanged;
 * a clojure.lang.Var host object's qualified name symbol, its slot 0, as Clojure
 * 1.10+ converts a Var (#1289).
 *
 * Another Value throws the JVM's IllegalArgumentException "no conversion to
 * symbol" (#1063). Allocates only for a string or keyword; `x` must be rooted by
 * the caller. ABI: counterpart `symbol` in clojure-codegen/src/runtime_abi.rs. O(len).
 */
Value cljn_symbol(Value x) {
    int t = obj_type(x);
    if (t == T_SYM) {
        return x;
    }
    if (host_class_p(x, "clojure.lang.Var")) {
        return ((HostObject *)x)->slots[0];
    }
    if (t != T_STR && t != T_KW) {
        throw_type_error(NO_SYMBOL_CONVERSION, x, "symbol: esperava string, keyword ou símbolo");
    }
    Str *s = (Str *)x;
    return cljn_sym(s->data, (long)s->len);
}
/*
 * `(symbol ns name)`: a symbol from a namespace string (or nil) and a name string.
 *
 * A non-string argument throws the JVM's ClassCastException (#1063); a nil name
 * is fatal. Allocates; inputs must be rooted by the caller. ABI: counterpart
 * `symbol2` in clojure-codegen/src/runtime_abi.rs. O(len).
 */
Value cljn_symbol2(Value ns, Value name) {
    require_name_parts(ns, name, "symbol: namespace e nome devem ser strings");
    Str *n = (Str *)name;
    if (ns == NIL) {
        return sym_from_parts(NULL, 0, n->data, n->len);
    }
    Str *q = (Str *)ns;
    return sym_from_parts(q->data, q->len, n->data, n->len);
}
/*
 * `(keyword x)`: a keyword with the text of a string or symbol; a keyword is
 * returned unchanged, and nil or any other Value gives nil, as on the JVM
 * (issue #229, #1063).
 *
 * Allocates; `x` must be rooted by the caller.
 * ABI: counterpart `keyword` in clojure-codegen/src/runtime_abi.rs. O(len).
 */
Value cljn_keyword(Value x) {
    if (x == NIL || obj_type(x) == T_KW) {
        return x;
    }
    if (obj_type(x) != T_STR && obj_type(x) != T_SYM) {
        return NIL;
    }
    Str *s = (Str *)x;
    return cljn_kw(s->data, (long)s->len);
}
/*
 * `(keyword ns name)`: the keyword `:ns/name`, or `:name` when `ns` is nil.
 *
 * A non-string argument throws the JVM's ClassCastException (#1063); a nil name
 * is fatal. Builds the text in malloc'd memory and
 * allocates the keyword once; inputs must be rooted by the caller.
 * ABI: counterpart `keyword2` in clojure-codegen/src/runtime_abi.rs. O(len).
 */
Value cljn_keyword2(Value ns, Value name) {
    require_name_parts(ns, name, "keyword: namespace e nome devem ser strings");
    Str *n = (Str *)name;
    if (ns == NIL) {
        return cljn_kw(n->data, (long)n->len);
    }
    Str *q = (Str *)ns;
    size_t len = q->len + 1 + n->len;
    char *buffer = xalloc(len);
    if (q->len > 0) {
        memcpy(buffer, q->data, q->len);
    }
    buffer[q->len] = '/';
    if (n->len > 0) {
        memcpy(buffer + q->len + 1, n->data, n->len);
    }
    Value result = cljn_kw(buffer, (long)len);
    free(buffer);
    return result;
}

/*
 * Mutable references: atoms, volatiles and delays (issue #280).
 *
 * One `Ref` type carries a kind tag and one value. The runtime is single-threaded,
 * so atom updates need no synchronization; the compiled core builds `swap!`,
 * `deref`, `force` and `memoize` on these four entries. An atom also holds its
 * metadata (#903) and its watch map (#1129); the compiled core calls the
 * watches. No validators.
 */

/* Return the Ref behind `ref`, or terminate with the Portuguese `message`. */
static Ref *ref_require(Value ref, const char *message) {
    if (obj_type(ref) != T_REF) {
        die(message);
    }
    return (Ref *)ref;
}

/* A fresh reference of tagged-fixnum `kind` holding `value`. Allocates;
 * GC: `value` must be rooted by the caller. ABI: counterpart `ref_new`. */
Value cljn_ref_new(Value kind, Value value) {
    Ref *r = (Ref *)obj_alloc(sizeof(Ref), T_REF);
    r->kind = FIX(kind);
    GC_INIT(r->value, value);
    r->meta = NIL;
    r->watches = NIL;
    return (Value)r;
}

/* The value (or pending thunk) of a reference. Does not allocate; non-references
 * are fatal. ABI: counterpart `ref_get`. */
Value cljn_ref_get(Value ref) { return ref_require(ref, "deref: esperava atom, volatile ou delay")->value; }

/* Store `value` with tagged-fixnum `kind` in a reference and return `value`.
 * Does not allocate; non-references are fatal. ABI: counterpart `ref_put`. */
Value cljn_ref_put(Value ref, Value kind, Value value) {
    Ref *r = ref_require(ref, "reset!: esperava atom, volatile ou delay");
    r->kind = FIX(kind);
    GC_WRITE(r, r->value, value);
    return value;
}

/* The tagged-fixnum kind of a reference, or -1 for any other value. Pure.
 * ABI: counterpart `ref_kind`. */
Value cljn_ref_kind(Value x) { return MK_FIX(obj_type(x) == T_REF ? ((Ref *)x)->kind : -1); }

/* The metadata of a reference (#903): the map stored by `cljn_ref_set_meta`, or
 * nil. Does not allocate; non-references are fatal. ABI: counterpart `ref_meta`. */
Value cljn_ref_meta(Value ref) { return ref_require(ref, "meta: esperava uma referência")->meta; }

/* Store `meta` as the metadata of a reference and return it (#903). Does not
 * allocate; non-references are fatal. GC: `meta` stays reachable through the
 * reference. ABI: counterpart `ref_set_meta`. */
Value cljn_ref_set_meta(Value ref, Value meta) {
    Ref *r = ref_require(ref, "reset-meta!: esperava uma referência");
    GC_WRITE(r, r->meta, meta);
    return meta;
}

/* The watch map of a reference (#1129): the map of watch keys to functions
 * stored by `cljn_ref_set_watches`, or nil, also for any other value, so the
 * caller's own check reports a non-reference. Pure. ABI: counterpart
 * `ref_watches`. */
Value cljn_ref_watches(Value x) { return obj_type(x) == T_REF ? ((Ref *)x)->watches : NIL; }

/* Store `watches`, a map or nil, as the watch map of a reference and return it
 * (#1129). Does not allocate; non-references are fatal. GC: `watches` stays
 * reachable through the reference. ABI: counterpart `ref_set_watches`. */
Value cljn_ref_set_watches(Value ref, Value watches) {
    Ref *r = ref_require(ref, "add-watch: esperava um atom");
    GC_WRITE(r, r->watches, watches);
    return watches;
}
