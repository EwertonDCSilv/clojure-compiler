/*
 * Harness of the IR backend's runtime calls, heap constants, and globals
 * (#1445): calls the tagged entries that `compile_ir_module` emitted from the
 * lowering of hand-built programs (tests/ir_backend_runtime.rs) and checks
 * constant literals and their cache, computed collection literals, lookups,
 * `str`, `def` globals, and a value live across a runtime call. With the
 * argument `nth-bounds` or `count-type` it makes the IR call that the runtime
 * rejects instead; with the suffix `-runtime` it calls the runtime function
 * itself, which the test compares with.
 *
 * ABI: each entry is `Value f(Value self, int64_t argc, Value *argv)`. The
 * harness roots the arguments in the shadow stack for the whole call, as
 * generated callers do.
 */
#include <stdint.h>
#include <stdio.h>
#include <string.h>

typedef intptr_t Value;

#define NIL ((Value)2)
#define TRUEV ((Value)10)
#define MK_FIX(n) ((Value)(((uintptr_t)(intptr_t)(n) << 1) | 1u))
#define FIX_MAX (((intptr_t)1 << 62) - 1)

Value cljn_gc_enter(Value nslots);
void cljn_gc_leave(Value base);
/* `index` is an absolute shadow-stack slot: callers add their frame base. */
void cljn_gc_set(Value index, Value value);
Value cljn_add(Value a, Value b);
Value cljn_eq(Value a, Value b);
Value cljn_kw(const char *p, long len);
Value cljn_str_from(const char *p, long len);
Value cljn_float_from_bits(Value bits);
Value cljn_count(Value v);
Value cljn_nth(Value coll, Value idx);
Value cljn_get(Value coll, Value key);
Value cljn_contains(Value coll, Value key);
Value cljn_vec_empty(void);
extern Value gc_stack[];
extern int64_t gc_sp;

Value user__kw(Value self, int64_t argc, Value *argv);
Value user__vec(Value self, int64_t argc, Value *argv);
Value user__map(Value self, int64_t argc, Value *argv);
Value user__set(Value self, int64_t argc, Value *argv);
Value user__pair(Value self, int64_t argc, Value *argv);
Value user__get(Value self, int64_t argc, Value *argv);
Value user__nth(Value self, int64_t argc, Value *argv);
Value user__count(Value self, int64_t argc, Value *argv);
Value user__str(Value self, int64_t argc, Value *argv);
Value user__def(Value self, int64_t argc, Value *argv);
Value user__read(Value self, int64_t argc, Value *argv);
Value user__branch(Value self, int64_t argc, Value *argv);
Value user__conj2(Value self, int64_t argc, Value *argv);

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

static Value call3(Entry f, Value a, Value b, Value c) {
    Value args[3] = {a, b, c};
    return call(f, 3, args);
}

/* Whether `a` and `b` are `=`. */
static int equal(Value a, Value b) { return cljn_eq(a, b) == TRUEV; }

/* A heap value: a fixnum sum promoted past the fixnum range. */
static Value big(void) { return cljn_add(MK_FIX(FIX_MAX), MK_FIX(1)); }

/* Shadow-stack slots of the checks, each a value a later allocation must
 * not collect. */
enum { KEYWORD, VECTOR, MAP, SET, OTHER, TEMPORARY, SLOTS };

/* Roots the temporary `value` of a check until the next one. */
static Value kept(Value base, Value value) {
    cljn_gc_set(base + TEMPORARY, value);
    return value;
}

static int test_constants(Value base) {
    Value keyword = call0(user__kw);
    cljn_gc_set(base + KEYWORD, keyword);
    CHECK(call0(user__kw) == keyword);
    CHECK(equal(keyword, cljn_kw("a", 1)));
    Value vector = call0(user__vec);
    cljn_gc_set(base + VECTOR, vector);
    CHECK(cljn_count(vector) == MK_FIX(4));
    CHECK(cljn_nth(vector, MK_FIX(0)) == MK_FIX(1));
    CHECK(equal(cljn_nth(vector, MK_FIX(1)), keyword));
    CHECK(equal(cljn_nth(vector, MK_FIX(2)), kept(base, cljn_str_from("s", 1))));
    double half = 2.5;
    Value bits;
    memcpy(&bits, &half, sizeof bits);
    CHECK(equal(cljn_nth(vector, MK_FIX(3)), kept(base, cljn_float_from_bits(bits))));
    Value map = call0(user__map);
    cljn_gc_set(base + MAP, map);
    CHECK(cljn_get(map, keyword) == MK_FIX(1));
    CHECK(cljn_count(cljn_get(map, kept(base, cljn_str_from("b", 1)))) == MK_FIX(1));
    Value set = call0(user__set);
    cljn_gc_set(base + SET, set);
    CHECK(cljn_count(set) == MK_FIX(2));
    CHECK(cljn_contains(set, kept(base, cljn_kw("b", 1))) == TRUEV);
    return 0;
}

static int test_computed(Value base) {
    Value heap = big();
    cljn_gc_set(base + OTHER, heap);
    Value pair = call1(user__pair, heap);
    cljn_gc_set(base + VECTOR, pair);
    CHECK(cljn_count(pair) == MK_FIX(3));
    CHECK(cljn_nth(pair, MK_FIX(0)) == heap);
    Value map = cljn_nth(pair, MK_FIX(1));
    CHECK(cljn_count(map) == MK_FIX(1));
    CHECK(cljn_get(map, kept(base, cljn_kw("k", 1))) == heap);
    Value set = cljn_nth(pair, MK_FIX(2));
    CHECK(cljn_count(set) == MK_FIX(2));
    CHECK(cljn_contains(set, heap) == TRUEV);
    CHECK(cljn_contains(set, kept(base, cljn_kw("s", 1))) == TRUEV);
    Value conj = call3(user__conj2, kept(base, cljn_vec_empty()), MK_FIX(1), heap);
    cljn_gc_set(base + VECTOR, conj);
    CHECK(cljn_count(conj) == MK_FIX(2));
    CHECK(cljn_nth(conj, MK_FIX(1)) == heap);
    return 0;
}

static int test_lookups(Value base) {
    Value vector = call0(user__vec);
    cljn_gc_set(base + VECTOR, vector);
    Value map = call0(user__map);
    cljn_gc_set(base + MAP, map);
    Value keyword = call0(user__kw);
    cljn_gc_set(base + KEYWORD, keyword);
    CHECK(call2(user__get, map, keyword) == MK_FIX(1));
    CHECK(equal(call2(user__nth, vector, MK_FIX(2)), kept(base, cljn_str_from("s", 1))));
    CHECK(call1(user__count, vector) == MK_FIX(4));
    Value text = call1(user__str, MK_FIX(5));
    cljn_gc_set(base + OTHER, text);
    CHECK(equal(text, kept(base, cljn_str_from("n=5", 3))));
    return 0;
}

/* A function without root slots whose branches each load a constant must
 * not touch the shadow stack below its own pushes: on either path, every
 * slot of its caller and the depth stay as they were. */
enum { SNAPSHOT_MAX = 64 };

/*
 * GC: `user__branch` plans no root slots and loads a different, still uncached
 * keyword in each branch. The first call takes the truthy branch while this
 * frame is open, so a cached `gc_sp` left undefined there would be flushed as 0
 * by the constant's slow path. The shadow stack must keep its depth and contents.
 */
static int test_branch_constants(void) {
    int64_t depth = gc_sp;
    CHECK(depth > 0 && depth <= SNAPSHOT_MAX);
    Value before[SNAPSHOT_MAX];
    memcpy(before, gc_stack, (size_t)depth * sizeof(Value));
    Value results[2];
    for (int round = 0; round < 2; round++) {
        results[0] = call1(user__branch, TRUEV);
        CHECK(gc_sp == depth);
        results[1] = call1(user__branch, NIL);
        CHECK(gc_sp == depth);
        CHECK(memcmp(before, gc_stack, (size_t)depth * sizeof(Value)) == 0);
    }
    CHECK(equal(results[0], cljn_kw("then", 4)));
    CHECK(equal(results[1], cljn_kw("else", 4)));
    return 0;
}

static int test_globals(Value base) {
    Value heap = big();
    cljn_gc_set(base + OTHER, heap);
    CHECK(call1(user__def, heap) == NIL);
    CHECK(call0(user__read) == heap);
    return 0;
}

/* Makes the failing call `mode` names; returns 2 for an unknown mode. */
static int fail(const char *mode) {
    Value vector = call0(user__vec);
    if (strcmp(mode, "nth-bounds") == 0) {
        call2(user__nth, vector, MK_FIX(10));
    } else if (strcmp(mode, "nth-bounds-runtime") == 0) {
        cljn_nth(vector, MK_FIX(10));
    } else if (strcmp(mode, "count-type") == 0) {
        call1(user__count, MK_FIX(5));
    } else if (strcmp(mode, "count-type-runtime") == 0) {
        cljn_count(MK_FIX(5));
    } else {
        return 2;
    }
    fprintf(stderr, "%s retornou\n", mode);
    return 3;
}

int main(int argc, char **argv) {
    if (argc > 1) {
        return fail(argv[1]);
    }
    Value base = cljn_gc_enter(SLOTS);
    int failed = test_constants(base) || test_computed(base) || test_lookups(base) ||
                 test_branch_constants() || test_globals(base);
    cljn_gc_leave(base);
    if (failed) {
        return 1;
    }
    printf("ir backend runtime: ok\n");
    return 0;
}
