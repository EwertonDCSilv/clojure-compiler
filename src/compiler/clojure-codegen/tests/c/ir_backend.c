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
void cljn_gc_set(Value index, Value value);
Value cljn_add(Value a, Value b);
Value cljn_mul(Value a, Value b);
Value cljn_eq(Value a, Value b);

Value ir_add(Value self, int64_t argc, Value *argv);
Value ir_mul(Value self, int64_t argc, Value *argv);
Value ir_add5(Value self, int64_t argc, Value *argv);
Value ir_truth(Value self, int64_t argc, Value *argv);
Value ir_not(Value self, int64_t argc, Value *argv);
Value ir_max(Value self, int64_t argc, Value *argv);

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
    cljn_gc_set(0, a);
    cljn_gc_set(1, b);
    Value argv[2] = {a, b};
    Value result = f(NIL, 2, argv);
    cljn_gc_leave(base);
    return result;
}

/* Calls the one-argument entry `f` with `a`. */
static Value call1(Value (*f)(Value, int64_t, Value *), Value a) {
    Value base = cljn_gc_enter(1);
    cljn_gc_set(0, a);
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

int main(void) {
    if (test_checked_arithmetic() || test_truthiness() || test_loop()) {
        return 1;
    }
    printf("ir backend harness: ok\n");
    return 0;
}
