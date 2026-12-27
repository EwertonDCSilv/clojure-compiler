#include <stdint.h>
#include <stdio.h>

typedef intptr_t Value;

#define NIL ((Value)2)
#define FALSEV ((Value)6)
#define TRUEV ((Value)10)
#define EMPTY ((Value)18)
#define MK_FIX(n) ((Value)(((uintptr_t)(intptr_t)(n) << 1) | 1u))
#define FIX(v) ((intptr_t)(v) >> 1)
/* ABI: immediate Char tag, as MK_CHAR in runtime/00_types.c. */
#define MK_CHAR(cp) ((Value)(((uintptr_t)(uint32_t)(cp) << 3) | 4u))

Value cljn_gc_enter(Value nslots);
void cljn_gc_leave(Value base);
void cljn_gc_set(Value index, Value value);
void cljn_gc_force(void);

Value cljn_str_from(const char *bytes, long length);
Value cljn_str_concat(Value left, Value right);
Value cljn_str_concat3(Value a, Value b, Value c);
Value cljn_to_str(Value value);
Value cljn_kw(const char *bytes, long length);
Value cljn_sym(const char *bytes, long length);
Value cljn_symbolp(Value value);
Value cljn_symbol(Value value);
Value cljn_symbol2(Value namespace_name, Value name);
Value cljn_name(Value value);
Value cljn_namespace(Value value);
Value cljn_keyword(Value value);
Value cljn_keyword2(Value namespace_name, Value name);
Value cljn_str_sub(Value text, Value start, Value end);
Value cljn_str_index_of(Value text, Value needle, Value from);
Value cljn_as_fn(Value value);
/* ABI: uniform function entry convention (self, argc, argv). */
typedef Value (*Entry)(Value self, int64_t argc, Value *argv);
Value cljn_str_capitalize(Value text);
Value cljn_empty(void);
Value cljn_cons(Value head, Value tail);
Value cljn_first(Value value);
Value cljn_seqp(Value value);
Value cljn_seq(Value value);
Value cljn_compare(Value left, Value right);
Value cljn_rest(Value value);
Value cljn_count(Value value);
/* ABI: generic JVM bridge entry (#459), runtime_abi.rs `jvm`. */
Value cljn_jvm(Value opcode, Value subject, Value payload);

Value cljn_vec_empty(void);
Value cljn_vec_conj(Value vector, Value value);
Value cljn_nth(Value collection, Value index);
Value cljn_nth_or(Value collection, Value index, Value not_found);
Value cljn_assoc(Value collection, Value key, Value value);

Value cljn_map_alloc(Value count);
Value cljn_map_assoc(Value map, Value key, Value value);
Value cljn_map_dissoc(Value map, Value key);
Value cljn_map_keys(Value map);
Value cljn_map_vals(Value map);
Value cljn_get(Value collection, Value key);
Value cljn_get_or(Value collection, Value key, Value not_found);
Value cljn_get_keyword(Value collection, Value key);
Value cljn_get_keyword_or(Value collection, Value key, Value not_found);
Value cljn_contains(Value collection, Value key);

Value cljn_set_alloc(Value capacity);
Value cljn_set_conj(Value set, Value value);

Value cljn_sorted_map_empty(void);
Value cljn_sorted_assoc(Value map, Value key, Value value);
Value cljn_sorted_get(Value map, Value key);

Value cljn_make_record(Value type_name, Value map, Value field_keys);
Value cljn_record_type(Value record);
Value cljn_type_key(Value value);

Value cljn_make_fn(Value code, Value arity, Value capture_count);
void cljn_fn_set_free(Value function, Value index, Value value);
Value cljn_fn_free(Value function, Value index);
Value cljn_fn_code(Value function);
void cljn_register_method(Value method_id, Value key, Value implementation);
Value cljn_fnp(Value value);
Value cljn_sortedp(Value value);
Value cljn_setp(Value value);
Value cljn_satisfies(Value method_id, Value value);
Value cljn_gensym_next(void);
Value cljn_ref_new(Value kind, Value value);
Value cljn_ref_get(Value ref);
Value cljn_ref_put(Value ref, Value kind, Value value);
Value cljn_ref_kind(Value value);
Value cljn_ref_meta(Value ref);
Value cljn_ref_set_meta(Value ref, Value meta);
Value cljn_ref_watches(Value ref);
Value cljn_ref_set_watches(Value ref, Value watches);
Value cljn_lookup_method(Value method_id, Value key);
void cljn_multi_register(Value multimethod_id, Value dispatch_function);
Value cljn_multi_call(Value multimethod_id, Value argc, Value argv);

Value cljn_transient(Value collection);
Value cljn_conj_bang(Value transient, Value value);
Value cljn_assoc_bang(Value transient, Value key, Value value);
Value cljn_persistent_bang(Value transient);

Value cljn_add(Value left, Value right);
Value cljn_sub(Value left, Value right);
Value cljn_mul(Value left, Value right);
Value cljn_quot(Value left, Value right);
Value cljn_mod(Value left, Value right);
Value cljn_inc(Value value);
Value cljn_dec(Value value);
Value cljn_lt(Value left, Value right);
Value cljn_le(Value left, Value right);
Value cljn_gt(Value left, Value right);
Value cljn_ge(Value left, Value right);
Value cljn_max2(Value left, Value right);
Value cljn_min2(Value left, Value right);
Value cljn_float_from_bits(Value bits);
Value cljn_eq(Value left, Value right);
int cljn_equal_raw(Value left, Value right);
Value cljn_unchecked_byte(Value value);
Value cljn_bytes_of_vec(Value vector);
Value cljn_bget(Value bytes, Value index);
Value cljn_bset(Value bytes, Value index, Value octet);
Value cljn_emptyp(Value value);
Value cljn_lookup_protocol(Value method_id, Value key);
Value cljn_intp(Value value);
Value cljn_zerop(Value value);
Value cljn_int(Value value);
uint32_t cljn_hash(Value value);
int cljn_truthy(Value value);

typedef Value (*FnCode)(Value self, int64_t argc, Value *argv);

#define CHECK(condition)                                                        \
    do {                                                                        \
        if (!(condition)) {                                                     \
            fprintf(stderr, "CHECK falhou em %s:%d: %s\n", __FILE__, __LINE__, \
                    #condition);                                                \
            return 1;                                                           \
        }                                                                       \
    } while (0)

static int test_arithmetic_and_predicates(void) {
    CHECK(FIX(cljn_add(MK_FIX(20), MK_FIX(22))) == 42);
    CHECK(FIX(cljn_sub(MK_FIX(20), MK_FIX(22))) == -2);
    CHECK(FIX(cljn_mul(MK_FIX(-6), MK_FIX(7))) == -42);
    CHECK(FIX(cljn_quot(MK_FIX(-43), MK_FIX(10))) == -4);
    CHECK(FIX(cljn_mod(MK_FIX(-43), MK_FIX(10))) == 7);
    CHECK(FIX(cljn_mod(MK_FIX(43), MK_FIX(-10))) == -7);
    CHECK(FIX(cljn_inc(MK_FIX(41))) == 42);
    CHECK(FIX(cljn_dec(MK_FIX(43))) == 42);
    CHECK(cljn_lt(MK_FIX(1), MK_FIX(2)) == TRUEV);
    CHECK(cljn_le(MK_FIX(2), MK_FIX(2)) == TRUEV);
    CHECK(cljn_gt(MK_FIX(3), MK_FIX(2)) == TRUEV);
    CHECK(cljn_ge(MK_FIX(2), MK_FIX(3)) == FALSEV);
    CHECK(cljn_eq(MK_FIX(42), MK_FIX(42)) == TRUEV);
    CHECK(cljn_truthy(NIL) == 0);
    CHECK(cljn_truthy(FALSEV) == 0);
    CHECK(cljn_truthy(MK_FIX(0)) == 1);
    return 0;
}

/* Literal-key get distinguishes absent keys from present nil values. */
static int test_literal_keyword_lookup(void) {
    Value base = cljn_gc_enter(3);
    Value key = cljn_kw("a", 1);
    cljn_gc_set(base, key);
    Value missing = cljn_kw("missing", 7);
    cljn_gc_set(base + 1, missing);
    Value map = cljn_map_alloc(0);
    cljn_gc_set(base + 2, map);
    map = cljn_map_assoc(map, key, NIL);
    cljn_gc_set(base + 2, map);
    CHECK(cljn_get_keyword(map, key) == NIL);
    CHECK(cljn_get_keyword_or(map, key, MK_FIX(7)) == NIL);
    CHECK(cljn_get_keyword_or(map, missing, MK_FIX(7)) == MK_FIX(7));
    CHECK(cljn_get_keyword_or(NIL, key, MK_FIX(7)) == MK_FIX(7));
    cljn_gc_leave(base);
    return 0;
}

static int test_heap_values_and_collections(void) {
    Value base = cljn_gc_enter(26);

    Value hello = cljn_str_from("hello", 5);
    cljn_gc_set(base, hello);
    Value suffix = cljn_str_from(" runtime", 8);
    cljn_gc_set(base + 1, suffix);
    Value joined = cljn_str_concat(hello, suffix);
    cljn_gc_set(base + 2, joined);
    Value expected = cljn_str_from("hello runtime", 13);
    cljn_gc_set(base + 3, expected);
    CHECK(cljn_equal_raw(joined, expected));
    CHECK(FIX(cljn_count(joined)) == 13);
    Value triplet = cljn_str_concat3(hello, suffix, hello);
    cljn_gc_set(base + 2, triplet);
    CHECK(FIX(cljn_count(triplet)) == 18);

    Value number_string = cljn_to_str(MK_FIX(-42));
    cljn_gc_set(base + 4, number_string);
    Value expected_number = cljn_str_from("-42", 3);
    cljn_gc_set(base + 5, expected_number);
    CHECK(cljn_equal_raw(number_string, expected_number));

    Value vector = cljn_vec_empty();
    cljn_gc_set(base + 6, vector);
    for (int64_t i = 0; i < 70; i++) {
        vector = cljn_vec_conj(vector, MK_FIX(i));
        cljn_gc_set(base + 6, vector);
    }
    CHECK(FIX(cljn_count(vector)) == 70);
    CHECK(FIX(cljn_nth(vector, MK_FIX(0))) == 0);
    CHECK(FIX(cljn_nth(vector, MK_FIX(32))) == 32);
    CHECK(FIX(cljn_nth(vector, MK_FIX(69))) == 69);
    CHECK(FIX(cljn_nth_or(vector, MK_FIX(70), MK_FIX(777))) == 777);

    Value original_vector = vector;
    cljn_gc_set(base + 7, original_vector);
    Value changed_vector = cljn_assoc(vector, MK_FIX(32), MK_FIX(999));
    cljn_gc_set(base + 8, changed_vector);
    CHECK(FIX(cljn_nth(original_vector, MK_FIX(32))) == 32);
    CHECK(FIX(cljn_nth(changed_vector, MK_FIX(32))) == 999);

    Value list = cljn_empty();
    cljn_gc_set(base + 9, list);
    for (int64_t i = 5; i >= 0; i--) {
        list = cljn_cons(MK_FIX(i), list);
        cljn_gc_set(base + 9, list);
    }
    CHECK(FIX(cljn_count(list)) == 6);
    CHECK(cljn_seqp(list) == TRUEV);
    CHECK(cljn_seqp(cljn_empty()) == TRUEV);
    CHECK(cljn_seqp(NIL) == FALSEV);
    CHECK(cljn_seqp(vector) == FALSEV);
    CHECK(cljn_seqp(MK_FIX(1)) == FALSEV);
    Value short_vector = cljn_vec_conj(cljn_vec_empty(), MK_FIX(9));
    cljn_gc_set(base + 24, short_vector);
    CHECK(FIX(cljn_compare(short_vector, vector)) == -1);
    CHECK(FIX(cljn_compare(vector, short_vector)) == 1);
    CHECK(FIX(cljn_compare(vector, vector)) == 0);
    Value changed = cljn_assoc(vector, MK_FIX(69), MK_FIX(1000));
    cljn_gc_set(base + 25, changed);
    CHECK(FIX(cljn_compare(vector, changed)) == -1);
    CHECK(FIX(cljn_first(list)) == 0);
    CHECK(FIX(cljn_first(cljn_rest(list))) == 1);

    Value map = cljn_map_alloc(0);
    cljn_gc_set(base + 10, map);
    for (int64_t i = 0; i < 20; i++) {
        map = cljn_map_assoc(map, MK_FIX(i), MK_FIX(i * 10));
        cljn_gc_set(base + 10, map);
    }
    CHECK(FIX(cljn_count(map)) == 20);
    CHECK(FIX(cljn_get(map, MK_FIX(12))) == 120);
    CHECK(FIX(cljn_get_or(map, MK_FIX(12), MK_FIX(-1))) == 120);
    CHECK(FIX(cljn_get_or(map, MK_FIX(20), MK_FIX(-1))) == -1);
    CHECK(FIX(cljn_get_or(NIL, MK_FIX(0), MK_FIX(-2))) == -2);
    CHECK(FIX(cljn_get_or(MK_FIX(5), MK_FIX(0), MK_FIX(-3))) == -3);
    Value with_nil = cljn_map_assoc(map, MK_FIX(99), NIL);
    cljn_gc_set(base + 11, with_nil);
    CHECK(cljn_get_or(with_nil, MK_FIX(99), MK_FIX(-4)) == NIL);
    CHECK(cljn_contains(map, MK_FIX(19)) == TRUEV);
    CHECK(cljn_contains(map, MK_FIX(20)) == FALSEV);
    CHECK(cljn_map_keys(NIL) == NIL);
    CHECK(cljn_map_vals(NIL) == NIL);
    CHECK(cljn_map_dissoc(NIL, MK_FIX(1)) == NIL);
    Value empty_map = cljn_map_alloc(0);
    cljn_gc_set(base + 11, empty_map);
    CHECK(cljn_map_keys(empty_map) == NIL);
    CHECK(cljn_map_vals(empty_map) == NIL);
    CHECK(FIX(cljn_count(cljn_map_keys(map))) == 20);
    Value removed = cljn_map_dissoc(map, MK_FIX(12));
    cljn_gc_set(base + 11, removed);
    CHECK(FIX(cljn_count(removed)) == 19);
    CHECK(cljn_contains(removed, MK_FIX(12)) == FALSEV);
    CHECK(FIX(cljn_get(map, MK_FIX(12))) == 120);

    Value set = cljn_set_alloc(0);
    cljn_gc_set(base + 12, set);
    for (int64_t i = 0; i < 20; i++) {
        set = cljn_set_conj(set, MK_FIX(i));
        cljn_gc_set(base + 12, set);
    }
    set = cljn_set_conj(set, MK_FIX(10));
    cljn_gc_set(base + 12, set);
    CHECK(FIX(cljn_count(set)) == 20);
    CHECK(cljn_contains(set, MK_FIX(10)) == TRUEV);
    CHECK(cljn_contains(set, MK_FIX(30)) == FALSEV);
    CHECK(FIX(cljn_get_or(set, MK_FIX(10), MK_FIX(-5))) == 10);
    CHECK(FIX(cljn_get_or(set, MK_FIX(30), MK_FIX(-5))) == -5);

    Value sorted = cljn_sorted_map_empty();
    cljn_gc_set(base + 13, sorted);
    for (int64_t i = 9; i >= 0; i--) {
        sorted = cljn_sorted_assoc(sorted, MK_FIX(i), MK_FIX(i + 100));
        cljn_gc_set(base + 13, sorted);
    }
    CHECK(FIX(cljn_count(sorted)) == 10);
    CHECK(FIX(cljn_sorted_get(sorted, MK_FIX(4))) == 104);
    CHECK(FIX(cljn_get_or(sorted, MK_FIX(4), MK_FIX(-6))) == 104);
    CHECK(FIX(cljn_get_or(sorted, MK_FIX(40), MK_FIX(-6))) == -6);
    CHECK(FIX(cljn_get_or(vector, MK_FIX(69), MK_FIX(-7))) == 69);
    CHECK(FIX(cljn_get_or(vector, MK_FIX(70), MK_FIX(-7))) == -7);

    /* GC: every Value passed to an allocating symbol entry stays rooted. */
    Value qualified = cljn_sym("ns/n", 4);
    cljn_gc_set(base + 16, qualified);
    Value simple = cljn_sym("n", 1);
    cljn_gc_set(base + 17, simple);
    Value text = cljn_str_from("ns/n", 4);
    cljn_gc_set(base + 18, text);
    Value ns_text = cljn_str_from("ns", 2);
    cljn_gc_set(base + 19, ns_text);
    Value name_text = cljn_str_from("n", 1);
    cljn_gc_set(base + 20, name_text);
    Value keyword = cljn_kw("ns/n", 4);
    cljn_gc_set(base + 21, keyword);
    CHECK(cljn_symbolp(qualified) == TRUEV);
    CHECK(cljn_symbolp(keyword) == FALSEV);
    CHECK(cljn_eq(qualified, cljn_sym("ns/n", 4)) == TRUEV);
    CHECK(cljn_eq(qualified, keyword) == FALSEV);
    CHECK(cljn_eq(cljn_name(qualified), name_text) == TRUEV);
    CHECK(cljn_eq(cljn_namespace(qualified), ns_text) == TRUEV);
    CHECK(cljn_namespace(simple) == NIL);
    CHECK(cljn_eq(cljn_symbol(text), qualified) == TRUEV);
    CHECK(cljn_eq(cljn_symbol(keyword), qualified) == TRUEV);
    CHECK(cljn_symbol(qualified) == qualified);
    CHECK(cljn_eq(cljn_symbol2(ns_text, name_text), qualified) == TRUEV);
    CHECK(cljn_eq(cljn_symbol2(NIL, name_text), simple) == TRUEV);
    Value slash_name = cljn_sym("ns//", 4);
    cljn_gc_set(base + 22, slash_name);
    Value slash = cljn_name(slash_name);
    CHECK(FIX(cljn_count(slash)) == 1);
    CHECK(cljn_namespace(cljn_sym("/", 1)) == NIL);
    Value symbol_map = cljn_map_alloc(0);
    cljn_gc_set(base + 23, symbol_map);
    symbol_map = cljn_map_assoc(symbol_map, qualified, MK_FIX(7));
    cljn_gc_set(base + 23, symbol_map);
    CHECK(cljn_get(symbol_map, simple) == NIL);
    CHECK(FIX(cljn_get(symbol_map, cljn_sym("ns/n", 4))) == 7);
    CHECK(cljn_get(symbol_map, keyword) == NIL);

    Value record_type = cljn_kw("example/Point", 13);
    cljn_gc_set(base + 14, record_type);
    Value record = cljn_make_record(record_type, map, NIL);
    cljn_gc_set(base + 15, record);
    CHECK(cljn_equal_raw(cljn_record_type(record), record_type));
    CHECK(cljn_equal_raw(cljn_type_key(record), record_type));
    CHECK(FIX(cljn_get(record, MK_FIX(3))) == 30);

    cljn_gc_force();
    CHECK(FIX(cljn_nth(changed_vector, MK_FIX(32))) == 999);
    CHECK(FIX(cljn_get(map, MK_FIX(12))) == 120);
    CHECK(cljn_contains(set, MK_FIX(10)) == TRUEV);
    CHECK(FIX(cljn_sorted_get(sorted, MK_FIX(4))) == 104);
    cljn_gc_leave(base);
    return 0;
}

static int test_transient_round_trip(void) {
    Value base = cljn_gc_enter(3);
    Value vector = cljn_vec_empty();
    cljn_gc_set(base, vector);
    vector = cljn_vec_conj(vector, MK_FIX(1));
    cljn_gc_set(base, vector);
    vector = cljn_vec_conj(vector, MK_FIX(2));
    cljn_gc_set(base, vector);

    Value transient = cljn_transient(vector);
    cljn_gc_set(base + 1, transient);
    CHECK(cljn_conj_bang(transient, MK_FIX(3)) == transient);
    CHECK(cljn_assoc_bang(transient, MK_FIX(0), MK_FIX(10)) == transient);
    Value persistent = cljn_persistent_bang(transient);
    cljn_gc_set(base + 2, persistent);

    CHECK(FIX(cljn_count(persistent)) == 3);
    CHECK(FIX(cljn_nth(persistent, MK_FIX(0))) == 10);
    CHECK(FIX(cljn_nth(persistent, MK_FIX(2))) == 3);
    CHECK(FIX(cljn_count(vector)) == 2);
    CHECK(FIX(cljn_nth(vector, MK_FIX(0))) == 1);

    cljn_gc_force();
    CHECK(FIX(cljn_nth(persistent, MK_FIX(2))) == 3);
    cljn_gc_leave(base);
    return 0;
}

static Value captured_adder(Value self, int64_t argc, Value *argv) {
    if (argc != 1) return NIL;
    return cljn_add(cljn_fn_free(self, 0), argv[0]);
}

static Value identity_dispatch(Value self, int64_t argc, Value *argv) {
    (void)self;
    if (argc != 1) return NIL;
    return argv[0];
}

static Value multimethod_implementation(Value self, int64_t argc, Value *argv) {
    (void)self;
    if (argc != 1) return NIL;
    return cljn_add(MK_FIX(500), argv[0]);
}

static int test_functions_protocols_and_multimethods(void) {
    Value base = cljn_gc_enter(3);
    Value function =
        cljn_make_fn((Value)(intptr_t)&captured_adder, 1, 1);
    cljn_gc_set(base, function);
    cljn_fn_set_free(function, 0, MK_FIX(40));
    CHECK(cljn_fn_free(function, 0) == MK_FIX(40));
    CHECK(cljn_fn_code(function) == (Value)(intptr_t)&captured_adder);
    Value args[] = {MK_FIX(2)};
    FnCode code = (FnCode)(intptr_t)cljn_fn_code(function);
    CHECK(code(function, 1, args) == MK_FIX(42));

    Value fixnum_type = cljn_type_key(MK_FIX(1));
    cljn_register_method(700, fixnum_type, function);
    Value implementation = cljn_lookup_method(700, fixnum_type);
    CHECK(implementation == function);
    CHECK(cljn_lookup_method(700, cljn_type_key(NIL)) == NIL);
    /* Runtime type queries (issue #290); method ids reach satisfies as fixnums. */
    CHECK(cljn_fnp(function) == TRUEV);
    CHECK(cljn_fnp(MK_FIX(1)) == FALSEV);
    CHECK(cljn_sortedp(NIL) == FALSEV);
    CHECK(cljn_setp(NIL) == FALSEV);
    CHECK(cljn_setp(MK_FIX(1)) == FALSEV);
    CHECK(cljn_satisfies(MK_FIX(700), MK_FIX(9)) == TRUEV);
    CHECK(cljn_satisfies(MK_FIX(700), NIL) == FALSEV);
    Value first_number = cljn_gensym_next();
    CHECK(FIX(cljn_gensym_next()) == FIX(first_number) + 1);
    CHECK(((FnCode)(intptr_t)cljn_fn_code(implementation))(
              implementation, 1, args) == MK_FIX(42));

    Value dispatch =
        cljn_make_fn((Value)(intptr_t)&identity_dispatch, 1, 0);
    cljn_gc_set(base + 1, dispatch);
    Value method =
        cljn_make_fn((Value)(intptr_t)&multimethod_implementation, 1, 0);
    cljn_gc_set(base + 2, method);
    cljn_multi_register(800, dispatch);
    cljn_register_method(800, MK_FIX(7), method);
    Value dispatch_args[] = {MK_FIX(7)};
    CHECK(cljn_multi_call(800, 1, (Value)(intptr_t)dispatch_args) ==
          MK_FIX(507));

    cljn_gc_force();
    CHECK(cljn_lookup_method(700, fixnum_type) == function);
    CHECK(cljn_multi_call(800, 1, (Value)(intptr_t)dispatch_args) ==
          MK_FIX(507));
    cljn_gc_leave(base);
    return 0;
}

/* Mutable references keep their value reachable across collections (#280). */
static int test_mutable_references(void) {
    Value base = cljn_gc_enter(3);
    Value text = cljn_str_from("held", 4);
    cljn_gc_set(base + 0, text);
    Value ref = cljn_ref_new(MK_FIX(0), text);
    cljn_gc_set(base + 1, ref);
    cljn_gc_set(base + 0, NIL); /* only the reference keeps `text` alive now */
    cljn_gc_force();
    CHECK(FIX(cljn_count(cljn_ref_get(ref))) == 4);
    CHECK(FIX(cljn_ref_kind(ref)) == 0);
    CHECK(FIX(cljn_ref_kind(MK_FIX(1))) == -1);
    Value replacement = cljn_str_from("new", 3);
    cljn_gc_set(base + 2, replacement);
    CHECK(cljn_ref_put(ref, MK_FIX(3), replacement) == replacement);
    CHECK(FIX(cljn_ref_kind(ref)) == 3);
    cljn_gc_set(base + 2, NIL);
    cljn_gc_force();
    CHECK(FIX(cljn_count(cljn_ref_get(ref))) == 3);
    cljn_gc_leave(base);
    return 0;
}

/* A reference starts without metadata and keeps a stored metadata value
 * reachable across collections, independently of its value (#903). */
static int test_reference_metadata(void) {
    Value base = cljn_gc_enter(2);
    Value ref = cljn_ref_new(MK_FIX(0), MK_FIX(1));
    cljn_gc_set(base + 0, ref);
    CHECK(cljn_ref_meta(ref) == NIL);
    Value text = cljn_str_from("meta", 4);
    cljn_gc_set(base + 1, text);
    CHECK(cljn_ref_set_meta(ref, text) == text);
    cljn_gc_set(base + 1, NIL); /* only the reference keeps `text` alive now */
    cljn_gc_force();
    CHECK(FIX(cljn_count(cljn_ref_meta(ref))) == 4);
    CHECK(cljn_ref_put(ref, MK_FIX(0), MK_FIX(2)) == MK_FIX(2));
    CHECK(FIX(cljn_count(cljn_ref_meta(ref))) == 4);
    CHECK(cljn_ref_set_meta(ref, NIL) == NIL);
    CHECK(cljn_ref_meta(ref) == NIL);
    cljn_gc_leave(base);
    return 0;
}

/* A reference starts without watches and keeps a stored watch map reachable
 * across collections, independently of its value and metadata (#1129). */
static int test_reference_watches(void) {
    Value base = cljn_gc_enter(2);
    Value ref = cljn_ref_new(MK_FIX(0), MK_FIX(1));
    cljn_gc_set(base + 0, ref);
    CHECK(cljn_ref_watches(ref) == NIL);
    CHECK(cljn_ref_watches(MK_FIX(3)) == NIL); /* not a reference */
    Value watches = cljn_str_from("watches", 7);
    cljn_gc_set(base + 1, watches);
    CHECK(cljn_ref_set_watches(ref, watches) == watches);
    cljn_gc_set(base + 1, NIL); /* only the reference keeps `watches` alive now */
    cljn_gc_force();
    CHECK(FIX(cljn_count(cljn_ref_watches(ref))) == 7);
    CHECK(cljn_ref_put(ref, MK_FIX(0), MK_FIX(2)) == MK_FIX(2));
    CHECK(cljn_ref_meta(ref) == NIL);
    CHECK(FIX(cljn_count(cljn_ref_watches(ref))) == 7);
    CHECK(cljn_ref_set_watches(ref, NIL) == NIL);
    CHECK(cljn_ref_watches(ref) == NIL);
    cljn_gc_leave(base);
    return 0;
}

/* `cons` onto a vector turns the tail into its seq (issue #287). */
static int test_cons_onto_collection_tail(void) {
    Value base = cljn_gc_enter(4);
    /* GC: the vector and every intermediate result stay rooted in slots. */
    Value vector = cljn_vec_empty();
    cljn_gc_set(base + 0, vector);
    vector = cljn_vec_conj(vector, MK_FIX(3));
    cljn_gc_set(base + 0, vector);
    vector = cljn_vec_conj(vector, MK_FIX(4));
    cljn_gc_set(base + 0, vector);
    Value cell = cljn_cons(MK_FIX(2), vector);
    cljn_gc_set(base + 1, cell);
    cljn_gc_force();
    CHECK(FIX(cljn_count(cell)) == 3);
    Value rest = cljn_rest(cell);
    cljn_gc_set(base + 2, rest);
    CHECK(cljn_seqp(rest) == TRUEV);
    CHECK(FIX(cljn_first(rest)) == 3);
    CHECK(FIX(cljn_nth(cell, MK_FIX(2))) == 4);
    Value empty_vector = cljn_vec_empty();
    cljn_gc_set(base + 3, empty_vector);
    CHECK(FIX(cljn_count(cljn_cons(MK_FIX(1), empty_vector))) == 1);
    cljn_gc_leave(base);
    return 0;
}

/* Keywords from text and the substring/capitalize string entries (issue #229). */
static int test_keywords_and_substrings(void) {
    Value base = cljn_gc_enter(12);
    /* GC: inputs and expected values are rooted before any call; each CHECK
     * performs at most one allocation and compares it with rooted values. */
    Value text = cljn_str_from("h\xc3\xa9llo", 6);
    cljn_gc_set(base + 0, text);
    Value ns_text = cljn_str_from("ns", 2);
    cljn_gc_set(base + 1, ns_text);
    Value name_text = cljn_str_from("a", 1);
    cljn_gc_set(base + 2, name_text);
    Value qualified = cljn_kw("ns/a", 4);
    cljn_gc_set(base + 3, qualified);
    Value simple = cljn_kw("a", 1);
    cljn_gc_set(base + 4, simple);
    Value llo = cljn_str_from("llo", 3);
    cljn_gc_set(base + 5, llo);
    Value mixed = cljn_str_from("hELLO", 5);
    cljn_gc_set(base + 6, mixed);
    Value hello = cljn_str_from("Hello", 5);
    cljn_gc_set(base + 7, hello);
    Value empty = cljn_str_from("", 0);
    cljn_gc_set(base + 8, empty);
    CHECK(cljn_eq(cljn_keyword(name_text), simple) == TRUEV);
    CHECK(cljn_keyword(qualified) == qualified);
    CHECK(cljn_keyword(NIL) == NIL);
    CHECK(cljn_eq(cljn_keyword2(ns_text, name_text), qualified) == TRUEV);
    CHECK(cljn_eq(cljn_keyword2(NIL, name_text), simple) == TRUEV);
    /* Character indices (#216): "héllo" has 5 characters in 6 bytes. */
    Value tail = cljn_str_sub(text, MK_FIX(2), MK_FIX(5));
    cljn_gc_set(base + 9, tail);
    CHECK(cljn_eq(tail, llo) == TRUEV);
    CHECK(cljn_eq(cljn_str_sub(text, MK_FIX(0), MK_FIX(5)), text) == TRUEV);
    CHECK(FIX(cljn_count(cljn_str_sub(text, MK_FIX(5), MK_FIX(5)))) == 0);
    CHECK(cljn_eq(cljn_str_capitalize(mixed), hello) == TRUEV);
    CHECK(FIX(cljn_count(cljn_str_capitalize(empty))) == 0);
    cljn_gc_force();
    CHECK(cljn_eq(tail, llo) == TRUEV);
    cljn_gc_leave(base);
    return 0;
}

/* Strings are seqs of characters (#216); maps and records of [k v] entries (#316). */
static int test_strings_as_character_seqs(void) {
    Value base = cljn_gc_enter(5);
    Value text = cljn_str_from("\xce\xbb\xc3\xa9x", 5); /* "λéx" */
    cljn_gc_set(base, text);
    CHECK(FIX(cljn_count(text)) == 3);
    CHECK(cljn_nth(text, MK_FIX(1)) == MK_CHAR(0xE9));
    CHECK(cljn_nth_or(text, MK_FIX(3), NIL) == NIL);
    CHECK(cljn_get(text, MK_FIX(2)) == MK_CHAR('x'));
    CHECK(cljn_get_or(text, MK_FIX(3), MK_FIX(-1)) == MK_FIX(-1));
    CHECK(cljn_first(text) == MK_CHAR(0x3BB));
    Value rest = cljn_rest(text);
    cljn_gc_set(base + 1, rest);
    cljn_gc_force();
    CHECK(FIX(cljn_count(rest)) == 2);
    CHECK(cljn_first(rest) == MK_CHAR(0xE9));
    Value tail = cljn_str_sub(text, MK_FIX(1), MK_FIX(3));
    cljn_gc_set(base + 2, tail);
    CHECK(FIX(cljn_count(tail)) == 2);
    CHECK(cljn_first(tail) == MK_CHAR(0xE9));
    Value x = cljn_str_from("x", 1);
    cljn_gc_set(base + 3, x);
    CHECK(FIX(cljn_str_index_of(text, x, MK_FIX(0))) == 2);
    CHECK(FIX(cljn_str_index_of(text, x, MK_FIX(-5))) == 2);
    CHECK(cljn_str_index_of(text, x, MK_FIX(4)) == NIL);
    Value empty = cljn_str_from("", 0);
    cljn_gc_set(base + 4, empty);
    CHECK(cljn_first(empty) == NIL);
    CHECK(cljn_rest(empty) == EMPTY);
    CHECK(FIX(cljn_count(empty)) == 0);
    cljn_gc_leave(base);
    return 0;
}

static int test_maps_and_records_as_entry_seqs(void) {
    Value base = cljn_gc_enter(5);
    Value map = cljn_map_alloc(0);
    cljn_gc_set(base, map);
    for (int64_t i = 0; i < 20; i++) {
        map = cljn_map_assoc(map, MK_FIX(i), MK_FIX(i * 10));
        cljn_gc_set(base, map);
    }
    Value entries = cljn_rest(map);
    cljn_gc_set(base + 1, entries);
    cljn_gc_force();
    CHECK(FIX(cljn_count(entries)) == 19);
    Value entry = cljn_first(entries);
    CHECK(FIX(cljn_nth(entry, MK_FIX(1))) == 10 * FIX(cljn_nth(entry, MK_FIX(0))));
    Value small = cljn_map_alloc(0);
    cljn_gc_set(base + 2, small);
    small = cljn_map_assoc(small, MK_FIX(7), MK_FIX(8));
    cljn_gc_set(base + 2, small);
    Value pair = cljn_first(small);
    cljn_gc_set(base + 3, pair);
    cljn_gc_force();
    CHECK(FIX(cljn_nth(pair, MK_FIX(0))) == 7 && FIX(cljn_nth(pair, MK_FIX(1))) == 8);
    CHECK(cljn_rest(small) == EMPTY);
    Value empty = cljn_map_alloc(0);
    cljn_gc_set(base + 3, empty);
    CHECK(cljn_first(empty) == NIL);
    CHECK(cljn_rest(empty) == EMPTY);
    Value record = cljn_make_record(cljn_kw("P", 1), small, NIL);
    cljn_gc_set(base + 4, record);
    CHECK(FIX(cljn_nth(cljn_first(record), MK_FIX(1))) == 8);
    cljn_gc_leave(base);
    return 0;
}

/* Calls the function object `callable` with `argc` arguments from `argv`. */
static Value call_entry(Value callable, int64_t argc, Value *argv) {
    Entry entry = (Entry)cljn_fn_code(callable);
    return entry(callable, argc, argv);
}

/* Keywords, symbols, maps, sets and vectors are callable through cljn_as_fn (#317). */
static int test_callable_keys_and_collections(void) {
    Value base = cljn_gc_enter(6);
    Value key = cljn_kw("k", 1);
    cljn_gc_set(base, key);
    Value map = cljn_map_alloc(0);
    cljn_gc_set(base + 1, map);
    map = cljn_map_assoc(map, key, MK_FIX(5));
    cljn_gc_set(base + 1, map);
    Value by_key = cljn_as_fn(key);
    cljn_gc_set(base + 2, by_key);
    CHECK(cljn_as_fn(by_key) == by_key);
    Value args[2] = {map, MK_FIX(-1)};
    CHECK(FIX(call_entry(by_key, 1, args)) == 5);
    args[0] = NIL;
    CHECK(call_entry(by_key, 1, args) == NIL);
    CHECK(FIX(call_entry(by_key, 2, args)) == -1);
    Value by_map = cljn_as_fn(map);
    cljn_gc_set(base + 3, by_map);
    args[0] = key;
    CHECK(FIX(call_entry(by_map, 1, args)) == 5);
    args[0] = MK_FIX(9);
    CHECK(FIX(call_entry(by_map, 2, args)) == -1);
    Value set = cljn_set_alloc(0);
    cljn_gc_set(base + 4, set);
    set = cljn_set_conj(set, MK_FIX(3));
    cljn_gc_set(base + 4, set);
    Value by_set = cljn_as_fn(set);
    cljn_gc_set(base + 5, by_set);
    cljn_gc_force();
    args[0] = MK_FIX(3);
    CHECK(FIX(call_entry(by_set, 1, args)) == 3);
    args[0] = MK_FIX(4);
    CHECK(call_entry(by_set, 1, args) == NIL);
    Value vector = cljn_vec_empty();
    cljn_gc_set(base + 4, vector);
    vector = cljn_vec_conj(vector, MK_FIX(10));
    cljn_gc_set(base + 4, vector);
    Value by_index = cljn_as_fn(vector);
    args[0] = MK_FIX(0);
    CHECK(FIX(call_entry(by_index, 1, args)) == 10);
    cljn_gc_leave(base);
    return 0;
}

/* Without the bridge fragment, the handle tests answer natively: no native
 * value is a Java handle, so `catch` and guarded calls never need the JVM. */
static int test_jvm_handle_tests_without_bridge(void) {
    Value text = cljn_str_from("x", 1);
    CHECK(cljn_jvm(MK_FIX(5), text, NIL) == FALSEV);
    CHECK(cljn_jvm(MK_FIX(5), MK_FIX(1), NIL) == FALSEV);
    Value payload = cljn_vec_conj(cljn_vec_empty(), text);
    CHECK(cljn_jvm(MK_FIX(6), cljn_str_from("java.lang.Exception", 19), payload) == FALSEV);
    return 0;
}

/* Bytes (#461) are immediates that widen to the Long of the same value in
 * arithmetic, equality, hashing, ordering, map lookup and printing. */
static int test_byte_values(void) {
    Value b = cljn_unchecked_byte(MK_FIX(-61));
    CHECK(b == cljn_unchecked_byte(MK_FIX(195)));
    CHECK(b != MK_FIX(-61));
    CHECK(FIX(cljn_int(b)) == -61);
    CHECK(FIX(cljn_int(cljn_unchecked_byte(MK_FIX(256)))) == 0);
    CHECK(FIX(cljn_int(cljn_unchecked_byte(MK_FIX(-129)))) == 127);
    CHECK(cljn_add(b, MK_FIX(1)) == MK_FIX(-60));
    CHECK(cljn_inc(cljn_unchecked_byte(MK_FIX(127))) == MK_FIX(128));
    CHECK(cljn_quot(b, MK_FIX(2)) == MK_FIX(-30));
    CHECK(cljn_lt(b, MK_FIX(0)) == TRUEV);
    CHECK(FIX(cljn_compare(b, MK_FIX(0))) == -1);
    CHECK(cljn_equal_raw(b, MK_FIX(-61)) && cljn_equal_raw(MK_FIX(-61), b));
    CHECK(!cljn_equal_raw(b, MK_FIX(61)));
    CHECK(cljn_hash(b) == cljn_hash(MK_FIX(-61)));
    CHECK(cljn_intp(b) == TRUEV);
    CHECK(FIX(cljn_type_key(b)) == 1019);
    Value map = cljn_assoc(cljn_map_alloc(0), MK_FIX(-61), MK_FIX(1));
    CHECK(cljn_get(map, b) == MK_FIX(1));
    Value text = cljn_to_str(b);
    CHECK(cljn_equal_raw(text, cljn_str_from("-61", 3)));
    return 0;
}

/* Byte arrays (#452) are mutable through cljn_bset and read as seqs of signed
 * Byte immediates, while cljn_bget keeps returning octets 0..255. */
static int test_byte_arrays(void) {
    Value base = cljn_gc_enter(3);
    Value vector = cljn_vec_conj(cljn_vec_empty(), MK_FIX(1));
    cljn_gc_set(base, vector);
    vector = cljn_vec_conj(vector, MK_FIX(255));
    cljn_gc_set(base, vector);
    vector = cljn_vec_conj(vector, MK_FIX(0));
    cljn_gc_set(base, vector);
    Value bytes = cljn_bytes_of_vec(vector);
    cljn_gc_set(base + 1, bytes);
    CHECK(cljn_emptyp(bytes) == FALSEV);
    CHECK(cljn_first(bytes) == cljn_unchecked_byte(MK_FIX(1)));
    Value rest = cljn_rest(bytes);
    cljn_gc_set(base + 2, rest);
    CHECK(FIX(cljn_count(rest)) == 2);
    CHECK(cljn_first(rest) == cljn_unchecked_byte(MK_FIX(-1)));
    CHECK(cljn_bset(bytes, MK_FIX(2), MK_FIX(200)) == NIL);
    CHECK(cljn_bget(bytes, MK_FIX(2)) == MK_FIX(200));
    rest = cljn_rest(bytes);
    cljn_gc_set(base + 2, rest);
    CHECK(cljn_first(cljn_rest(rest)) == cljn_unchecked_byte(MK_FIX(-56)));
    Value empty = cljn_bytes_of_vec(cljn_vec_empty());
    cljn_gc_set(base, empty);
    CHECK(cljn_emptyp(empty) == TRUEV);
    CHECK(cljn_first(empty) == NIL);
    CHECK(cljn_rest(empty) == EMPTY);
    cljn_gc_leave(base);
    return 0;
}

/* Protocol lookup (#462) falls back from a record to `java.util.Map` (1006) and
 * from any non-nil key to `Object` (1020); the exact lookup has no fallback. */
static int test_protocol_fallbacks(void) {
    Value mid = (Value)9001;
    Value record = cljn_kw("Point", 5);
    cljn_register_method(mid, MK_FIX(1020), MK_FIX(1));
    CHECK(cljn_lookup_protocol(mid, MK_FIX(1000)) == MK_FIX(1));
    CHECK(cljn_lookup_protocol(mid, record) == MK_FIX(1));
    CHECK(cljn_lookup_protocol(mid, MK_FIX(1010)) == NIL);
    CHECK(cljn_lookup_method(mid, MK_FIX(1000)) == NIL);
    cljn_register_method(mid, MK_FIX(1006), MK_FIX(2));
    CHECK(cljn_lookup_protocol(mid, record) == MK_FIX(2));
    CHECK(cljn_lookup_protocol(mid, MK_FIX(1006)) == MK_FIX(2));
    cljn_register_method(mid, record, MK_FIX(3));
    CHECK(cljn_lookup_protocol(mid, record) == MK_FIX(3));
    CHECK(cljn_lookup_protocol(mid, MK_FIX(1001)) == MK_FIX(1));
    CHECK(cljn_lookup_protocol((Value)9002, MK_FIX(1000)) == NIL);
    return 0;
}

/* The native seq classes (#977) are clojure.lang.ISeq on the JVM: their class
 * name keys fall back to the seq key (1002) before `Object`, while an exact
 * class extension still wins and another host class skips the seq key. */
static int test_protocol_seq_class_fallback(void) {
    Value base = cljn_gc_enter(2);
    Value mid = (Value)9003;
    Value lazy = cljn_sym("clojure.lang.LazySeq", 20);
    cljn_gc_set(base, lazy);
    Value other = cljn_sym("java.util.UUID", 14);
    cljn_gc_set(base + 1, other);
    cljn_register_method(mid, MK_FIX(1020), MK_FIX(1));
    CHECK(cljn_lookup_protocol(mid, lazy) == MK_FIX(1));
    cljn_register_method(mid, MK_FIX(1002), MK_FIX(2));
    CHECK(cljn_lookup_protocol(mid, lazy) == MK_FIX(2));
    CHECK(cljn_lookup_protocol(mid, cljn_sym("clojure.lang.Iterate", 20)) == MK_FIX(2));
    CHECK(cljn_lookup_protocol(mid, cljn_sym("clojure.lang.Repeat", 19)) == MK_FIX(2));
    CHECK(cljn_lookup_protocol(mid, other) == MK_FIX(1));
    cljn_register_method(mid, lazy, MK_FIX(3));
    CHECK(cljn_lookup_protocol(mid, lazy) == MK_FIX(3));
    cljn_gc_leave(base);
    return 0;
}

/* Check the public native predicate and sequence-conversion signatures. */
static int test_native_seq_and_zero_abi(void) {
    CHECK(cljn_zerop(MK_FIX(0)) == TRUEV);
    CHECK(cljn_zerop(NIL) == FALSEV);
    CHECK(cljn_seq(NIL) == NIL);
    Value base = cljn_gc_enter(1);
    Value list = cljn_cons(MK_FIX(9), cljn_empty());
    cljn_gc_set(base, list);
    CHECK(cljn_seq(list) == list);
    cljn_gc_leave(base);
    return 0;
}

/* max/min slow paths follow JVM Numbers.max/min(Object, Object) (#471). */
static int test_numeric_extremes(void) {
    Value base = cljn_gc_enter(2);
    Value half = cljn_float_from_bits((Value)0x4004000000000000LL); /* 2.5 */
    cljn_gc_set(base, half);
    Value nan = cljn_float_from_bits((Value)0x7FF8000000000000LL);
    cljn_gc_set(base + 1, nan);
    CHECK(cljn_max2(MK_FIX(3), half) == MK_FIX(3));
    CHECK(cljn_max2(MK_FIX(1), half) == half);
    CHECK(FIX(cljn_type_key(half)) == 1028); /* java.lang.Double (#1260) */
    CHECK(cljn_min2(MK_FIX(3), half) == half);
    CHECK(cljn_min2(MK_FIX(1), half) == MK_FIX(1));
    CHECK(cljn_max2(MK_FIX(4), MK_FIX(4)) == MK_FIX(4));
    CHECK(cljn_max2(nan, MK_FIX(1)) == nan);
    CHECK(cljn_max2(MK_FIX(1), nan) == nan);
    CHECK(cljn_min2(nan, half) == nan);
    CHECK(cljn_min2(half, nan) == nan);
    cljn_gc_leave(base);
    return 0;
}

int main(void) {
    CHECK(test_arithmetic_and_predicates() == 0);
    CHECK(test_heap_values_and_collections() == 0);
    CHECK(test_literal_keyword_lookup() == 0);
    CHECK(test_transient_round_trip() == 0);
    CHECK(test_functions_protocols_and_multimethods() == 0);
    CHECK(test_keywords_and_substrings() == 0);
    CHECK(test_cons_onto_collection_tail() == 0);
    CHECK(test_mutable_references() == 0);
    CHECK(test_reference_metadata() == 0);
    CHECK(test_reference_watches() == 0);
    CHECK(test_strings_as_character_seqs() == 0);
    CHECK(test_maps_and_records_as_entry_seqs() == 0);
    CHECK(test_callable_keys_and_collections() == 0);
    CHECK(test_jvm_handle_tests_without_bridge() == 0);
    CHECK(test_byte_values() == 0);
    CHECK(test_byte_arrays() == 0);
    CHECK(test_protocol_fallbacks() == 0);
    CHECK(test_protocol_seq_class_fallback() == 0);
    CHECK(test_numeric_extremes() == 0);
    CHECK(test_native_seq_and_zero_abi() == 0);
    puts("runtime C ABI integration: ok");
    return 0;
}
