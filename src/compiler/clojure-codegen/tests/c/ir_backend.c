/*
 * Harness of the IR backend (#505, D54): calls the tagged entries that
 * `compile_ir_module` emitted from hand-built IR (tests/ir_backend.rs) and
 * checks their results against the runtime's own operations.
 *
 * ABI: each entry is `Value f(Value self, int64_t argc, Value *argv)`. The
 * harness roots the arguments in `argv` for the whole call, as generated
 * callers do with the shadow stack.
 */
#include <stdint.h>
#include <stdio.h>

typedef intptr_t Value;

#define NIL ((Value)2)
#define FALSEV ((Value)6)
#define TRUEV ((Value)10)
#define MK_FIX(n) ((Value)(((uintptr_t)(intptr_t)(n) << 1) | 1u))
#define FIX(v) ((intptr_t)(v) >> 1)
#define FIX_MAX (((intptr_t)1 << 62) - 1)

Value cljn_gc_enter(Value nslots);
void cljn_gc_leave(Value base);
/* `index` is an absolute shadow-stack slot: callers add their frame base. */
void cljn_gc_set(Value index, Value value);
Value cljn_add(Value a, Value b);
Value cljn_mul(Value a, Value b);
Value cljn_eq(Value a, Value b);
Value cljn_map_alloc(Value n);
Value cljn_vec_empty(void);
Value cljn_sym(const char *p, long len);
Value cljn_host_object_new(Value cls, Value fields);
Value cljn_mapp(Value x);
Value cljn_assoc(Value coll, Value k, Value v);
Value cljn_sorted_map_empty(void);
Value cljn_kw(const char *p, long len);
Value cljn_make_record(Value type_name, Value map);
Value cljn_vectorp(Value x);
Value cljn_double(Value x);
Value cljn_floatp(Value x);

Value ir_add(Value self, int64_t argc, Value *argv);
Value ir_mul(Value self, int64_t argc, Value *argv);
Value ir_add5(Value self, int64_t argc, Value *argv);
Value ir_truth(Value self, int64_t argc, Value *argv);
Value ir_not(Value self, int64_t argc, Value *argv);
Value ir_max(Value self, int64_t argc, Value *argv);
Value ir_vectorp(Value self, int64_t argc, Value *argv);
Value ir_hostp(Value self, int64_t argc, Value *argv);
Value ir_mapp(Value self, int64_t argc, Value *argv);
Value ir_doublep(Value self, int64_t argc, Value *argv);
Value ir_spread(Value self, int64_t argc, Value *argv);
Value ir_climb(Value self, int64_t argc, Value *argv);

#define CHECK(condition)                                                        \
    do {                                                                        \
        if (!(condition)) {                                                     \
            fprintf(stderr, "CHECK falhou em %s:%d: %s\n", __FILE__, __LINE__, \
                    #condition);                                                \
            return 1;                                                           \
        }                                                                       \
    } while (0)

/* Calls the two-argument entry `f` with `a` and `b` rooted in the shadow stack. */
static Value call2(Value (*f)(Value, int64_t, Value *), Value a, Value b) {
    Value base = cljn_gc_enter(2);
    cljn_gc_set(base + 0, a);
    cljn_gc_set(base + 1, b);
    Value argv[2] = {a, b};
    Value result = f(NIL, 2, argv);
    cljn_gc_leave(base);
    return result;
}

/* Calls the one-argument entry `f` with `a`. */
static Value call1(Value (*f)(Value, int64_t, Value *), Value a) {
    Value base = cljn_gc_enter(1);
    cljn_gc_set(base + 0, a);
    Value argv[1] = {a};
    Value result = f(NIL, 1, argv);
    cljn_gc_leave(base);
    return result;
}

/* Checked arithmetic: the fast path, and the slow path on overflow and on a
 * non-fixnum operand, which must agree with the runtime operation. */
static int test_checked_arithmetic(void) {
    CHECK(FIX(call2(ir_add, MK_FIX(20), MK_FIX(22))) == 42);
    CHECK(FIX(call2(ir_add, MK_FIX(-5), MK_FIX(3))) == -2);
    Value big = call2(ir_add, MK_FIX(FIX_MAX), MK_FIX(1));
    CHECK((big & 1) == 0);
    CHECK(cljn_eq(big, cljn_add(MK_FIX(FIX_MAX), MK_FIX(1))) == TRUEV);
    Value sum = call2(ir_add, big, MK_FIX(-1));
    CHECK(cljn_eq(sum, MK_FIX(FIX_MAX)) == TRUEV);
    CHECK(FIX(call2(ir_mul, MK_FIX(-6), MK_FIX(7))) == -42);
    Value product = call2(ir_mul, MK_FIX(FIX_MAX), MK_FIX(2));
    CHECK(cljn_eq(product, cljn_mul(MK_FIX(FIX_MAX), MK_FIX(2))) == TRUEV);
    CHECK(FIX(call1(ir_add5, MK_FIX(37))) == 42);
    return 0;
}

/* Truthiness: only nil and false are false. */
static int test_truthiness(void) {
    CHECK(FIX(call1(ir_truth, NIL)) == 2);
    CHECK(FIX(call1(ir_truth, FALSEV)) == 2);
    CHECK(FIX(call1(ir_truth, TRUEV)) == 1);
    CHECK(FIX(call1(ir_truth, MK_FIX(0))) == 1);
    CHECK(call1(ir_not, NIL) == TRUEV);
    CHECK(call1(ir_not, FALSEV) == TRUEV);
    CHECK(call1(ir_not, MK_FIX(0)) == FALSEV);
    return 0;
}

/* A loop whose header re-enters through `recur`. */
static int test_loop(void) {
    CHECK(FIX(call2(ir_max, MK_FIX(3), MK_FIX(5))) == 5);
    CHECK(FIX(call2(ir_max, MK_FIX(7), MK_FIX(5))) == 7);
    CHECK(FIX(call2(ir_max, MK_FIX(-1), MK_FIX(-1))) == -1);
    return 0;
}

/* Writes to `values` the heap values of the type tests: the four map types of
 * `cljn_mapp` (array, hash, sorted, record), a vector, a host object, and a
 * boxed double. GC: each is rooted in slots 0..6 of the caller's open frame
 * at `base` before the next allocation. */
enum { TYPE_VALUES = 7 };
static void type_values(Value base, Value *values) {
    Value map = cljn_map_alloc(MK_FIX(0));
    cljn_gc_set(base + 0, map);
    Value hash = map;
    cljn_gc_set(base + 1, hash);
    for (int key = 0; key < 9; key++) {
        hash = cljn_assoc(hash, MK_FIX(key), MK_FIX(key));
        cljn_gc_set(base + 1, hash);
    }
    Value sorted = cljn_sorted_map_empty();
    cljn_gc_set(base + 2, sorted);
    Value type = cljn_kw("R", 1);
    cljn_gc_set(base + 3, type);
    Value record = cljn_make_record(type, map);
    cljn_gc_set(base + 3, record);
    Value vector = cljn_vec_empty();
    cljn_gc_set(base + 4, vector);
    Value cls = cljn_sym("Host", 4);
    cljn_gc_set(base + 5, cls);
    Value host = cljn_host_object_new(cls, vector);
    cljn_gc_set(base + 5, host);
    Value dbl = cljn_double(MK_FIX(3));
    cljn_gc_set(base + 6, dbl);
    Value all[TYPE_VALUES] = {map, hash, sorted, record, vector, host, dbl};
    for (int i = 0; i < TYPE_VALUES; i++) {
        values[i] = all[i];
    }
}

/* The inline type tests on every map type, a vector, a host object, a boxed
 * double, nil, and a fixnum: each accepts only its own types, and `map?`, the
 * vector test and the double test (#1529) agree with `cljn_mapp`,
 * `cljn_vectorp` and `cljn_floatp`, as the direct path's inline tests do. The heap values stay rooted in one frame for the whole test. */
static int test_type_tests(void) {
    Value base = cljn_gc_enter(TYPE_VALUES);
    Value values[TYPE_VALUES + 2];
    type_values(base, values);
    values[TYPE_VALUES] = NIL;
    values[TYPE_VALUES + 1] = MK_FIX(7);
    CHECK(cljn_mapp(values[1]) == TRUEV);
    for (int i = 0; i < TYPE_VALUES + 2; i++) {
        CHECK(call1(ir_mapp, values[i]) == (i < 4 ? TRUEV : FALSEV));
        CHECK(call1(ir_vectorp, values[i]) == (i == 4 ? TRUEV : FALSEV));
        CHECK(call1(ir_hostp, values[i]) == (i == 5 ? TRUEV : FALSEV));
        CHECK(call1(ir_mapp, values[i]) == cljn_mapp(values[i]));
        CHECK(call1(ir_vectorp, values[i]) == cljn_vectorp(values[i]));
        CHECK(call1(ir_doublep, values[i]) == (i == 6 ? TRUEV : FALSEV));
        CHECK(call1(ir_doublep, values[i]) == cljn_floatp(values[i]));
    }
    cljn_gc_leave(base);
    return 0;
}

/* Heap values live across slow paths, which the root frame keeps (#507):
 * `s` of `ir_spread` across the allocation of `t`, and the accumulator of
 * `ir_climb` across each allocation of `i - 1`. Neither is an operand of the
 * allocating call, so under CLJN_GC_STRESS=1, which collects at every
 * allocation, an unrooted value would be freed and its cell reused. */
static int test_roots(void) {
    CHECK(FIX(call2(ir_spread, MK_FIX(FIX_MAX), MK_FIX(5))) == 5 - FIX_MAX);
    CHECK(FIX(call2(ir_spread, MK_FIX(2), MK_FIX(5))) == 3);
    Value base = cljn_gc_enter(2);
    Value n = cljn_add(MK_FIX(FIX_MAX), MK_FIX(3));
    cljn_gc_set(base + 0, n);
    Value expected = cljn_add(MK_FIX(FIX_MAX), MK_FIX(3));
    cljn_gc_set(base + 1, expected);
    CHECK(cljn_eq(call2(ir_climb, MK_FIX(FIX_MAX), n), expected) == TRUEV);
    CHECK(FIX(call2(ir_climb, MK_FIX(1), n)) == 4);
    cljn_gc_leave(base);
    return 0;
}

int main(void) {
    if (test_checked_arithmetic() || test_truthiness() || test_loop() || test_type_tests() ||
        test_roots()) {
        return 1;
    }
    printf("ir backend harness: ok\n");
    return 0;
}
