/*
 * Harness of the IR backend's calls and closures (#1444): calls the tagged
 * entries that `compile_ir_module` emitted from hand-built IR
 * (tests/ir_backend_calls.rs) and checks direct calls, recursion, calls of
 * function values and keywords, `apply`, function references, and closures.
 * With the argument `arity` or `not-callable` it makes the call that the
 * runtime rejects instead, which does not return.
 *
 * ABI: each entry is `Value f(Value self, int64_t argc, Value *argv)`. The
 * harness roots the arguments in `argv` for the whole call, as generated
 * callers do with the shadow stack.
 */
#include <stdint.h>
#include <stdio.h>
#include <string.h>

typedef intptr_t Value;

#define NIL ((Value)2)
#define TRUEV ((Value)10)
#define MK_FIX(n) ((Value)(((uintptr_t)(intptr_t)(n) << 1) | 1u))
#define FIX(v) ((intptr_t)(v) >> 1)
#define FIX_MAX (((intptr_t)1 << 62) - 1)

Value cljn_gc_enter(Value nslots);
void cljn_gc_leave(Value base);
/* `index` is an absolute shadow-stack slot: callers add their frame base. */
void cljn_gc_set(Value index, Value value);
Value cljn_add(Value a, Value b);
Value cljn_eq(Value a, Value b);
Value cljn_kw(const char *p, long len);
Value cljn_map_alloc(Value n);
Value cljn_assoc(Value coll, Value k, Value v);
Value cljn_vec_empty(void);
Value cljn_conj(Value coll, Value x);

Value ir_inc1(Value self, int64_t argc, Value *argv);
Value ir_call(Value self, int64_t argc, Value *argv);
Value ir_fib(Value self, int64_t argc, Value *argv);
Value ir_ref(Value self, int64_t argc, Value *argv);
Value ir_call_value(Value self, int64_t argc, Value *argv);
Value ir_apply(Value self, int64_t argc, Value *argv);
Value ir_adder(Value self, int64_t argc, Value *argv);
Value ir_ref2(Value self, int64_t argc, Value *argv);

#define CHECK(condition)                                                        \
    do {                                                                        \
        if (!(condition)) {                                                     \
            fprintf(stderr, "CHECK falhou em %s:%d: %s\n", __FILE__, __LINE__, \
                    #condition);                                                \
            return 1;                                                           \
        }                                                                       \
    } while (0)

typedef Value (*Entry)(Value, int64_t, Value *);

/* Calls `f` with the `argc` arguments of `args`, rooted in the shadow stack
 * for the whole call. */
static Value call(Entry f, int64_t argc, Value *args) {
    Value base = cljn_gc_enter(argc);
    for (int64_t i = 0; i < argc; i++) {
        cljn_gc_set(base + i, args[i]);
    }
    Value result = f(NIL, argc, args);
    cljn_gc_leave(base);
    return result;
}

static Value call0(Entry f) { return call(f, 0, NULL); }

static Value call1(Entry f, Value a) {
    Value args[1] = {a};
    return call(f, 1, args);
}

static Value call2(Entry f, Value a, Value b) {
    Value args[2] = {a, b};
    return call(f, 2, args);
}

/* Direct calls of a generic entry, and a recursion whose first result lives
 * across the second call. */
static int test_direct_calls(void) {
    CHECK(FIX(call1(ir_call, MK_FIX(41))) == 42);
    Value base = cljn_gc_enter(1);
    Value big = call1(ir_call, MK_FIX(FIX_MAX));
    cljn_gc_set(base + 0, big);
    CHECK(cljn_eq(big, cljn_add(MK_FIX(FIX_MAX), MK_FIX(1))) == TRUEV);
    cljn_gc_leave(base);
    CHECK(FIX(call1(ir_fib, MK_FIX(20))) == 6765);
    return 0;
}

/* Function references keep one identity; a function value, a keyword, and
 * `apply` call through the callable ABI. */
static int test_function_values(void) {
    Value base = cljn_gc_enter(4);
    Value inc1 = call0(ir_ref);
    cljn_gc_set(base + 0, inc1);
    CHECK(call0(ir_ref) == inc1);
    CHECK(FIX(call2(ir_call_value, inc1, MK_FIX(41))) == 42);
    Value key = cljn_kw("a", 1);
    cljn_gc_set(base + 1, key);
    Value map = cljn_assoc(cljn_map_alloc(MK_FIX(0)), key, MK_FIX(7));
    cljn_gc_set(base + 2, map);
    CHECK(FIX(call2(ir_call_value, key, map)) == 7);
    Value args = cljn_conj(cljn_vec_empty(), MK_FIX(41));
    cljn_gc_set(base + 3, args);
    CHECK(FIX(call2(ir_apply, call0(ir_ref2), args)) == 42);
    CHECK(FIX(call2(ir_apply, inc1, cljn_vec_empty())) == 2);
    cljn_gc_leave(base);
    return 0;
}

/* A closure keeps its capture, a heap one included, across later allocations. */
static int test_closures(void) {
    Value base = cljn_gc_enter(3);
    Value five = call1(ir_adder, MK_FIX(5));
    cljn_gc_set(base + 0, five);
    CHECK(FIX(call2(ir_call_value, five, MK_FIX(37))) == 42);
    Value big = cljn_add(MK_FIX(FIX_MAX), MK_FIX(1));
    cljn_gc_set(base + 1, big);
    Value huge = call1(ir_adder, big);
    cljn_gc_set(base + 2, huge);
    CHECK(cljn_eq(call2(ir_call_value, huge, MK_FIX(1)), cljn_add(big, MK_FIX(1))) == TRUEV);
    CHECK(FIX(call2(ir_call_value, five, MK_FIX(-5))) == 0);
    cljn_gc_leave(base);
    return 0;
}

int main(int argc, char **argv) {
    if (argc > 1 && strcmp(argv[1], "arity") == 0) {
        call2(ir_inc1, MK_FIX(1), MK_FIX(2));
        return 0;
    }
    if (argc > 1 && strcmp(argv[1], "not-callable") == 0) {
        call2(ir_call_value, MK_FIX(3), MK_FIX(1));
        return 0;
    }
    if (test_direct_calls() || test_function_values() || test_closures()) {
        return 1;
    }
    printf("ir backend calls: ok\n");
    return 0;
}
