/* Runtime POSIX declarations: see 00_types.c. */
#define _DEFAULT_SOURCE
#include <stdint.h>
#include <locale.h>
#include <stdio.h>
#ifdef __GLIBC__
#include <malloc.h>
#endif

#include <sys/epoll.h>

/* Counts the runtime's epoll_ctl calls, so HTTP tests can assert when a
 * connection is (re)registered (#1053). Defined before the macro below, so it
 * calls the real function. */
static int epoll_ctl_calls;
static int counted_epoll_ctl(int epfd, int op, int fd, struct epoll_event *event) {
    epoll_ctl_calls++;
    return epoll_ctl(epfd, op, fd, event);
}
#define epoll_ctl counted_epoll_ctl

/*
 * Unidade de tradução única: permite testar invariantes internos estáticos sem
 * expô-los na ABI de produção.
 */
#include "../../runtime.c"

#define CHECK(condition)                                                        \
    do {                                                                        \
        if (!(condition)) {                                                     \
            fprintf(stderr, "CHECK falhou em %s:%d: %s\n", __FILE__, __LINE__, \
                    #condition);                                                \
            return 1;                                                           \
        }                                                                       \
    } while (0)

static int test_tagged_values_and_truthiness(void) {
    Value minimum = MK_FIX(FIXNUM_MIN);
    Value maximum = MK_FIX(FIXNUM_MAX);

    CHECK(IS_FIX(minimum));
    CHECK(IS_FIX(maximum));
    CHECK(FIX(minimum) == FIXNUM_MIN);
    CHECK(FIX(maximum) == FIXNUM_MAX);
    CHECK(FIX(MK_FIX(-42)) == -42);
    CHECK(cljn_truthy(NIL) == 0);
    CHECK(cljn_truthy(FALSEV) == 0);
    CHECK(cljn_truthy(TRUEV) == 1);
    CHECK(cljn_truthy(MK_FIX(0)) == 1);
    CHECK(cljn_not(NIL) == TRUEV);
    CHECK(cljn_nilp(NIL) == TRUEV);
    CHECK(cljn_nilp(FALSEV) == FALSEV);
    return 0;
}

static int test_shadow_stack_frames(void) {
    int64_t before = gc_sp;
    Value base = cljn_gc_enter(3);

    CHECK((int64_t)base == before);
    CHECK(gc_sp == before + 3);
    CHECK(gc_stack[base] == NIL);
    CHECK(gc_stack[base + 1] == NIL);
    CHECK(gc_stack[base + 2] == NIL);

    cljn_gc_set(base + 1, MK_FIX(42));
    CHECK(gc_stack[base + 1] == MK_FIX(42));
    cljn_gc_push(TRUEV);
    CHECK(gc_sp == before + 4);
    CHECK(gc_stack[gc_sp - 1] == TRUEV);
    cljn_gc_popn(1);
    CHECK(gc_sp == before + 3);
    cljn_gc_leave(base);
    CHECK(gc_sp == before);
    return 0;
}

static int test_allocator_reuses_swept_small_objects(void) {
    cljn_gc_force();
    long baseline = cljn_gc_live_objects();

    Value base = cljn_gc_enter(1);
    Value first = cljn_str_from("first", 5);
    cljn_gc_set(base, first);
    CHECK(cljn_gc_live_objects() == baseline + 1);
    cljn_gc_leave(base);
    cljn_gc_force();
    CHECK(cljn_gc_live_objects() == baseline);

    base = cljn_gc_enter(1);
    Value second = cljn_str_from("other", 5);
    cljn_gc_set(base, second);
    CHECK((void *)first == (void *)second);
    cljn_gc_leave(base);
    cljn_gc_force();
    CHECK(cljn_gc_live_objects() == baseline);
    return 0;
}

/* Whether the allocation bit of granule `g` of `s` is set. Pure. */
static int heap_alloc_bit(HeapSlab *s, size_t g) {
    return (int)((*heap_alloc_word(s, g / 64) >> (g % 64)) & 1u);
}
/* Count the entries of class `c`'s free list equal to `o`. O(list length). */
static int freelist_count(unsigned c, const Obj *o) {
    int listed = 0;
    for (Obj *e = freelist[c]; e; e = e->next_all) {
        listed += e == o;
    }
    return listed;
}

/* #1316, #1372: a collection marks in the slab's bitmap, frees exactly the
 * unmarked objects and puts each freed slot on its class's free list once. A
 * heap this small makes the next collection major, so the sweep leaves no
 * mark set (ADR-0035, #1173); when a minor collection follows, as under
 * CLJN_GC_STRESS, the survivors stay marked (runtime_gc_generations.c). */
static int test_heap_bitmaps_mark_and_free_the_right_objects(void) {
    cljn_gc_force();
    long baseline = cljn_gc_live_objects();
    Value base = cljn_gc_enter(2);
    gc_disabled++; /* No collection between the three allocations. */
    Value kept = cljn_cons(MK_FIX(1), EMPTY);
    cljn_gc_set(base, kept);
    Value dead = cljn_cons(MK_FIX(2), EMPTY);
    Value other = cljn_cons(MK_FIX(3), EMPTY);
    cljn_gc_set(base + 1, other);
    gc_disabled--;
    gc_collect();
    CHECK(heap_is_marked((Obj *)kept) == !heap_marks_clear);
    CHECK(heap_is_marked((Obj *)other) == !heap_marks_clear);
    CHECK(gc_stress > 0 || heap_marks_clear); /* under stress, minors follow */
    HeapSlab *slab = heap_slab_of((Obj *)dead);
    CHECK(!heap_alloc_bit(slab, heap_granule_of((Obj *)dead)));
    CHECK(heap_alloc_bit(slab, heap_granule_of((Obj *)kept)));
    CHECK(heap_alloc_bit(slab, heap_granule_of((Obj *)other)));
    CHECK(cljn_gc_live_objects() == baseline + 2);
    unsigned c = ((Obj *)kept)->szc;
    CHECK(freelist_count(c, (Obj *)dead) == 1);
    CHECK(freelist_count(c, (Obj *)kept) == 0 && freelist_count(c, (Obj *)other) == 0);
    gc_collect(); /* A slot freed earlier stays listed once. */
    CHECK(freelist_count(c, (Obj *)dead) == 1);
    cljn_gc_leave(base);
    cljn_gc_force();
    CHECK(cljn_gc_live_objects() == baseline);
    return 0;
}

/* #1372: a collection returns each dead slot to the free list of its own size
 * class, and the next allocation of that class reuses the list's head. */
static int test_collection_frees_dead_slots_into_their_class(void) {
    Value base = cljn_gc_enter(2);
    gc_disabled++;
    Value cell = cljn_cons(MK_FIX(0), EMPTY);
    cljn_gc_set(base, cell);
    Value text = cljn_str_from("garbage text, a longer one", 26);
    cljn_gc_set(base + 1, text);
    Value dead_cell = cljn_cons(MK_FIX(1), EMPTY);
    Value dead_text = cljn_str_from("garbage text, a longer one", 26);
    gc_disabled--;
    unsigned cell_class = ((Obj *)cell)->szc;
    unsigned text_class = ((Obj *)text)->szc;
    CHECK(cell_class != text_class);
    gc_collect();
    CHECK(freelist_count(cell_class, (Obj *)dead_cell) == 1);
    CHECK(freelist_count(text_class, (Obj *)dead_text) == 1);
    CHECK(freelist_count(text_class, (Obj *)dead_cell) == 0);
    CHECK(freelist_count(cell_class, (Obj *)dead_text) == 0);
    Obj *head = freelist[cell_class];
    gc_disabled++;
    Value again = cljn_cons(MK_FIX(9), EMPTY);
    gc_disabled--;
    CHECK((Obj *)again == head);
    cljn_gc_leave(base);
    cljn_gc_force();
    return 0;
}

static int counted_releases;
/* jvm_hooks.release for #1316: counts the released references. */
static void counting_release(void *ref) {
    (void)ref;
    counted_releases++;
}

/* #1316: a dead object that owns a native resource is finalized by the
 * collection that finds it dead, and only once. */
static int test_dead_finalizable_object_is_finalized_by_next_collection(void) {
    JvmBridgeHooks saved = jvm_hooks;
    jvm_hooks.release = counting_release;
    counted_releases = 0;
    JavaHandle *handle = (JavaHandle *)obj_alloc(sizeof(JavaHandle), T_JAVA);
    handle->ref = NULL;
    gc_collect();
    CHECK(counted_releases == 1);
    gc_collect();
    CHECK(counted_releases == 1);
    jvm_hooks = saved;
    return 0;
}

/* Build a rooted {:status s :headers h :body b} response in frame slot `slot`. */
static Value http_test_response(Value frame, int64_t slot, int64_t status, Value headers, Value body) {
    gc_disabled++; /* `headers`, `body` and the keys are unrooted until stored. */
    Value m = cljn_map_alloc(3);
    cljn_gc_set(frame + (Value)slot, m);
    cljn_map_set(m, 0, cljn_kw("status", 6), MK_FIX(status));
    cljn_map_set(m, 1, cljn_kw("headers", 7), headers);
    cljn_map_set(m, 2, cljn_kw("body", 4), body);
    gc_disabled--;
    return m;
}

/* Render `resp` and compare it with `expected`; the size is exact (#476). */
static int http_test_render(Value resp, const char *expected, size_t expected_len) {
    HttpResp r;
    http_resp_read(resp, &r);
    size_t size = http_resp_size(&r);
    SB b;
    sb_init(&b);
    http_resp_write(&r, &b);
    CHECK(size == expected_len);
    CHECK(b.len == expected_len);
    CHECK(memcmp(b.p, expected, expected_len) == 0);
    free(b.p);
    return 0;
}

/* #676: status and content-length digits match printf at every digit-count
 * boundary, up to the widest 64-bit value, without calling it in production. */
static int test_http_decimal_digits_match_printf(void) {
    static const uint64_t values[] = {0, 9, 10, 99, 100, 599, 999, 1000, 65535, 999999999,
                                      1000000000, 9999999999999999999ULL, UINT64_MAX};
    for (size_t k = 0; k < sizeof values / sizeof values[0]; k++) {
        char got[HTTP_DECIMAL_MAX], want[24];
        size_t n = http_decimal_digits(got, values[k]);
        int m = snprintf(want, sizeof want, "%llu", (unsigned long long)values[k]);
        CHECK(n == (size_t)m);
        CHECK(n == http_decimal_width(values[k]));
        CHECK(memcmp(got, want, n) == 0);
    }
    return 0;
}

static int test_http_response_render_has_exact_size(void) {
    Value frame = cljn_gc_enter(4);
    gc_disabled++; /* Unrooted values below live in a no-GC region. */
    Value headers = cljn_map_alloc(2);
    cljn_gc_set(frame, headers);
    cljn_map_set(headers, 0, cljn_kw("x-b", 3), cljn_str_from("2", 1));
    cljn_map_set(headers, 1, cljn_kw("x-a", 3), cljn_str_from("1", 1));
    Value ok = http_test_response(frame, 1, 200, headers, cljn_str_from("xyz", 3));
    Value bytes = bytes_alloc(2);
    static const char ok_text[] = "HTTP/1.1 200 OK\r\nx-a: 1\r\nx-b: 2\r\n"
                                  "content-length: 3\r\nconnection: close\r\n\r\nxyz";
    CHECK(http_test_render(ok, ok_text, sizeof ok_text - 1) == 0);
    Value unknown = http_test_response(frame, 2, 599, NIL, NIL);
    static const char unknown_text[] = "HTTP/1.1 599 \r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
    CHECK(http_test_render(unknown, unknown_text, sizeof unknown_text - 1) == 0);
    ((Bytes *)bytes)->data[0] = 'h';
    ((Bytes *)bytes)->data[1] = 'i';
    Value raw = http_test_response(frame, 3, 404, NIL, bytes);
    static const char raw_text[] = "HTTP/1.1 404 Not Found\r\ncontent-length: 2\r\n"
                                   "connection: close\r\n\r\nhi";
    CHECK(http_test_render(raw, raw_text, sizeof raw_text - 1) == 0);
    gc_disabled--;
    cljn_gc_leave(frame);
    return 0;
}

/* Serializing allocates only the result string, no lookup keywords (#476). */
static int test_http_serialize_allocates_only_its_result(void) {
    Value frame = cljn_gc_enter(1);
    Value resp = http_test_response(frame, 0, 204, NIL, NIL);
    cljn_gc_force();
    long baseline = cljn_gc_live_objects();
    Value text = cljn_serialize_http_response(resp);
    CHECK(obj_type(text) == T_STR);
    CHECK(cljn_gc_live_objects() == baseline + 1);
    cljn_gc_leave(frame);
    return 0;
}

/* SB appends whole blocks and reserves capacity once (#475). */
static int test_string_buffer_appends_blocks(void) {
    static char block[3000];
    memset(block, 'b', sizeof block);
    SB b;
    sb_init(&b);
    sb_reserve(&b, 1000);
    CHECK(b.cap >= 1000);
    CHECK(b.len == 0);
    sb_write(&b, block, 0);
    CHECK(b.len == 0);
    sb_str(&b, "head:");
    sb_write(&b, block, sizeof block);
    sb_putc(&b, '!');
    CHECK(b.len == 5 + sizeof block + 1);
    CHECK(b.cap >= b.len);
    CHECK(memcmp(b.p, "head:", 5) == 0);
    CHECK(b.p[5] == 'b' && b.p[5 + sizeof block - 1] == 'b');
    CHECK(b.p[b.len - 1] == '!');
    free(b.p);
    return 0;
}

/* Either budget alone triggers a collection; neither does below its limit (#474). */
static int test_gc_budget_is_spent_by_objects_or_bytes(void) {
    GcBudget budget = gc_budget_after(0, 0);
    CHECK(!gc_budget_spent(GC_OBJECT_BUDGET - 1, GC_BYTE_BUDGET - 1, budget));
    CHECK(gc_budget_spent(GC_OBJECT_BUDGET, 0, budget));
    CHECK(gc_budget_spent(0, GC_BYTE_BUDGET, budget));
    return 0;
}

/* Each budget scales with its own measure of the live heap (#1105): the
 * object budget with the surviving objects, the byte budget with their bytes,
 * so a heap of objects larger than the byte budget per object allows (31 bytes)
 * waits for as many allocated bytes as survived. */
static int test_gc_budgets_scale_with_live_objects_and_bytes(void) {
    GcBudget base = gc_budget_after(0, 0);
    CHECK(base.objects == GC_OBJECT_BUDGET && base.bytes == GC_BYTE_BUDGET);
    GcBudget objects_only = gc_budget_after(GC_OBJECT_BUDGET, 0);
    CHECK(objects_only.objects == 2 * GC_OBJECT_BUDGET && objects_only.bytes == GC_BYTE_BUDGET);
    GcBudget bytes_only = gc_budget_after(0, 10 * GC_BYTE_BUDGET + 5);
    CHECK(bytes_only.objects == GC_OBJECT_BUDGET && bytes_only.bytes == 11 * GC_BYTE_BUDGET);
    GcBudget both = gc_budget_after(14 * GC_OBJECT_BUDGET, 22 * GC_BYTE_BUDGET);
    CHECK(both.objects == 15 * GC_OBJECT_BUDGET && both.bytes == 23 * GC_BYTE_BUDGET);
    return 0;
}

/* A collection that keeps fewer objects than the object budget but more bytes
 * of small objects than the byte budget raises the byte budget by the marked
 * bytes, where scaling by the object count kept it at the base, and leaves the
 * mark counter at zero for the next collection (#1105). */
static int test_gc_marked_bytes_scale_the_byte_budget(void) {
    int saved_stress = gc_stress;
    gc_stress = 0; /* 60 000 collections of a growing list would be quadratic. */
    char text[400];
    memset(text, 'x', sizeof text);
    Value base = cljn_gc_enter(1);
    cljn_gc_set(base, NIL);
    for (int i = 0; i < 30000; i++) {
        Value item = cljn_str_from(text, (long)sizeof text);
        cljn_gc_set(base, cljn_cons(item, gc_stack[base]));
    }
    cljn_gc_force();
    CHECK(gc_marked_granules == 0);
    /* The room under the heap limit: a minor collection's young budget is a
     * share of it (gc_gen_young_budget). */
    CHECK(gc_gen.limit.objects - gc_gen.old.objects == GC_OBJECT_BUDGET);
    CHECK(gc_gen.limit.bytes - gc_gen.old.bytes >= 4 * GC_BYTE_BUDGET);
    cljn_gc_set(base, NIL);
    cljn_gc_force();
    CHECK(gc_budget.bytes < 2 * GC_BYTE_BUDGET);
    cljn_gc_leave(base);
    gc_stress = saved_stress;
    return 0;
}

/* The double-first fast path of the runtime arithmetic (#1181) computes what the
 * general path does: a fixnum operand converts, two fixnums stay exact, an
 * ordered comparison is false on NaN, and -0.0 keeps its sign. */
static int test_runtime_double_fast_path(void) {
    /* GC: the frame roots the three doubles across the allocations of the results. */
    Value base = cljn_gc_enter(3);
    cljn_gc_set(base, mk_float(0.5));
    cljn_gc_set(base + 1, mk_float(0.0 / 0.0));
    cljn_gc_set(base + 2, mk_float(-0.0));
    Value half = gc_stack[base], nan = gc_stack[base + 1];
    CHECK(((Float *)cljn_add(MK_FIX(1), half))->d == 1.5);
    CHECK(((Float *)cljn_sub(half, MK_FIX(2)))->d == -1.5);
    CHECK(((Float *)cljn_mul(MK_FIX(3), half))->d == 1.5);
    CHECK(((Float *)cljn_div(MK_FIX(1), half))->d == 2.0);
    CHECK(cljn_add(MK_FIX(1), MK_FIX(2)) == MK_FIX(3));
    CHECK(cljn_lt(MK_FIX(1), half) == FALSEV && cljn_gt(MK_FIX(1), half) == TRUEV);
    CHECK(cljn_le(nan, half) == FALSEV && cljn_ge(nan, nan) == FALSEV);
    double product = ((Float *)cljn_mul(gc_stack[base + 2], MK_FIX(1)))->d;
    CHECK(product == 0.0 && 1.0 / product < 0.0);
    cljn_gc_leave(base);
    return 0;
}

/* The budget generated code checks before an inline allocation (#1172): the
 * policy's under normal collection, zero under CLJN_GC_STRESS so every
 * allocation calls the runtime and collects, and unbounded under CLJN_GC_OFF. */
static int test_gc_mode_budget_routes_inline_allocation(void) {
    int saved_stress = gc_stress, saved_off = gc_off;
    GcBudget policy = {7, 9};
    gc_stress = 0;
    gc_off = 0;
    CHECK(gc_mode_budget(policy).objects == 7 && gc_mode_budget(policy).bytes == 9);
    gc_stress = 1;
    CHECK(gc_mode_budget(policy).objects == 0 && gc_mode_budget(policy).bytes == 0);
    gc_off = 1;
    CHECK(gc_mode_budget(policy).objects == SIZE_MAX && gc_mode_budget(policy).bytes == SIZE_MAX);
    gc_stress = saved_stress;
    gc_off = saved_off;
    CHECK(offsetof(CljnAllocState, budget) == 16 && &cljn_alloc_state.budget == &gc_budget);
    return 0;
}

/* A small live heap keeps the base budgets; a live heap of k base budgets of
 * objects and bytes scales both budgets by k + 1, so the next collection waits for at least as
 * many allocations as survived (#1010). */
static int test_gc_budget_scales_with_the_live_heap(void) {
    CHECK(gc_budget_scale_after(0) == 1);
    CHECK(gc_budget_scale_after(GC_OBJECT_BUDGET - 1) == 1);
    CHECK(gc_budget_scale_after(GC_OBJECT_BUDGET) == 2);
    CHECK(gc_budget_scale_after(10 * GC_OBJECT_BUDGET + 5) == 11);
    GcBudget budget = gc_budget_after(GC_OBJECT_BUDGET, GC_BYTE_BUDGET);
    CHECK(budget.objects == 2 * GC_OBJECT_BUDGET);
    CHECK(budget.bytes == 2 * GC_BYTE_BUDGET);
    CHECK(!gc_budget_spent(2 * GC_OBJECT_BUDGET - 1, 2 * GC_BYTE_BUDGET - 1, budget));
    CHECK(gc_budget_spent(2 * GC_OBJECT_BUDGET, 0, budget));
    CHECK(gc_budget_spent(0, 2 * GC_BYTE_BUDGET, budget));
    GcBudget saturated = gc_budget_after(SIZE_MAX, SIZE_MAX);
    CHECK(saturated.objects == SIZE_MAX && saturated.bytes == SIZE_MAX);
    return 0;
}

/* Few large unrooted strings exhaust the byte budget long before the object
 * budget, so the collector must run and reclaim some of them (#474). */
static int test_large_garbage_triggers_collection_by_bytes(void) {
    static char text[64 * 1024];
    memset(text, 'x', sizeof text);
    cljn_gc_force();
    long baseline = cljn_gc_live_objects();
    for (int i = 0; i < 200; i++) {
        (void)cljn_str_from(text, (long)sizeof text);
    }
    CHECK(cljn_gc_live_objects() < baseline + 200);
    cljn_gc_force();
    CHECK(cljn_gc_live_objects() == baseline);
    return 0;
}

static int test_gc_marks_cycles_and_reclaims_them(void) {
    cljn_gc_force();
    long baseline = cljn_gc_live_objects();
    Value base = cljn_gc_enter(1);

    Value first = cljn_cons(MK_FIX(1), EMPTY);
    cljn_gc_set(base, first);
    Value second = cljn_cons(MK_FIX(2), first);
    GC_WRITE(first, ((Cons *)first)->tail, second);

    cljn_gc_force();
    CHECK(cljn_gc_live_objects() == baseline + 2);
    CHECK(((Cons *)((Cons *)first)->tail)->tail == first);

    cljn_gc_leave(base);
    cljn_gc_force();
    CHECK(cljn_gc_live_objects() == baseline);
    return 0;
}

static int test_vector_trie_boundaries_and_persistence(void) {
    Value base = cljn_gc_enter(4);
    Value vector = cljn_vec_empty();
    cljn_gc_set(base, vector);
    Value at_32 = NIL;
    Value at_33 = NIL;

    for (int64_t i = 0; i < 1057; i++) {
        vector = cljn_vec_conj(vector, MK_FIX(i));
        cljn_gc_set(base, vector);
        if (i == 31) {
            at_32 = vector;
            cljn_gc_set(base + 1, at_32);
        } else if (i == 32) {
            at_33 = vector;
            cljn_gc_set(base + 2, at_33);
        }
    }

    CHECK(obj_type(vector) == T_VEC);
    CHECK(((PVec *)vector)->count == 1057);
    CHECK(((PVec *)vector)->shift == 10);
    CHECK(((PVec *)at_32)->tail_len == 32);
    CHECK(((PVec *)at_33)->tail_len == 1);
    CHECK(FIX(pv_nth((PVec *)vector, 0)) == 0);
    CHECK(FIX(pv_nth((PVec *)vector, 31)) == 31);
    CHECK(FIX(pv_nth((PVec *)vector, 32)) == 32);
    CHECK(FIX(pv_nth((PVec *)vector, 1023)) == 1023);
    CHECK(FIX(pv_nth((PVec *)vector, 1024)) == 1024);
    CHECK(FIX(pv_nth((PVec *)vector, 1056)) == 1056);

    Value changed = cljn_vec_assoc(vector, MK_FIX(32), MK_FIX(9001));
    cljn_gc_set(base + 3, changed);
    CHECK(FIX(pv_nth((PVec *)vector, 32)) == 32);
    CHECK(FIX(pv_nth((PVec *)changed, 32)) == 9001);
    CHECK(((PVec *)vector)->root != ((PVec *)changed)->root);
    CHECK(((PVec *)vector)->tail == ((PVec *)changed)->tail);

    cljn_gc_force();
    CHECK(FIX(pv_nth((PVec *)vector, 1056)) == 1056);
    CHECK(FIX(pv_nth((PVec *)changed, 32)) == 9001);
    cljn_gc_leave(base);
    cljn_gc_force();
    return 0;
}

/* The slabs of class `c`. Test helper. */
static size_t heap_class_slabs(unsigned c) {
    size_t n = 0;
    for (HeapSlab *s = heap_slabs[c]; s; s = s->next) n++;
    return n;
}
/* Whether every free slot of class `c` lies in one of its slabs. Test helper. */
static int heap_freelist_in_slabs(unsigned c) {
    for (Obj *o = freelist[c]; o; o = o->next_all) {
        HeapSlab *s = heap_slabs[c];
        while (s && s != heap_slab_of(o)) s = s->next;
        if (!s) return 0;
    }
    return 1;
}

/* The idle slabs of every class, and every slab in `*all`. Test helper. */
static size_t heap_idle_total(size_t *all) {
    size_t idle = 0;
    *all = 0;
    for (unsigned c = 1; c < NSZC; c++) idle += heap_idle_slabs(c, all);
    return idle;
}

/* When the idle slabs outnumber those in use by more than HEAP_IDLE_SPARE,
 * the surplus goes back to the system (#1170); the slab of a live object and
 * the class's newest slab stay, and the free list keeps only slots of the
 * remaining slabs. */
static int test_empty_slabs_return_to_the_system(void) {
    static char text[400];
    memset(text, 'x', sizeof text);
    unsigned c = (unsigned)((sizeof(Str) + sizeof text + SZC_GRAN - 1) / SZC_GRAN);
    cljn_gc_force();
    size_t released = heap_released_slabs;
    Value base = cljn_gc_enter(1);
    cljn_gc_set(base, cljn_str_from(text, (long)sizeof text));
    gc_disabled++; /* fill 47 slabs before any collection recycles them */
    for (int i = 0; i < 112000; i++) cljn_str_from(text, (long)sizeof text);
    gc_disabled--;
    CHECK(heap_class_slabs(c) >= 45);
    size_t all = 0;
    for (int i = 0; i < HEAP_RELEASE_AFTER + 1; i++) cljn_gc_force();
    size_t idle = heap_idle_total(&all);
    CHECK(heap_released_slabs > released && idle <= all - idle + HEAP_IDLE_SPARE);
    CHECK(heap_class_slabs(c) >= 2 && heap_freelist_in_slabs(c));
    CHECK(memcmp(((Str *)gc_stack[(size_t)base])->data, text, sizeof text) == 0);
    cljn_gc_leave(base);
    return 0;
}

/* A program that fills slabs and drops them at every phase reuses the slabs
 * that went empty instead of mapping new ones (#1170): after the first
 * phase, the later phases map no slab. */
static int test_recycled_slabs_are_not_remapped(void) {
    static char text[400];
    memset(text, 'y', sizeof text);
    size_t mapped = 0;
    for (int round = 0; round < 5; round++) {
        if (round == 1) mapped = heap_mapped_slabs;
        gc_disabled++; /* four slabs of garbage per phase */
        for (int i = 0; i < 9600; i++) cljn_str_from(text, (long)sizeof text);
        gc_disabled--;
        for (int i = 0; i < HEAP_RELEASE_AFTER + 1; i++) cljn_gc_force();
    }
    CHECK(heap_mapped_slabs - mapped <= 1);
    return 0;
}

/* A slab whose objects all die before the next collection is in use, not
 * idle (#1170): phases that refill the same slabs between collections keep
 * them, with their slots on the class's free list. */
static int test_slabs_of_young_garbage_stay_in_their_class(void) {
    static char text[400];
    memset(text, 'z', sizeof text);
    unsigned c = (unsigned)((sizeof(Str) + sizeof text + SZC_GRAN - 1) / SZC_GRAN);
    for (int round = 0; round < 6; round++) {
        gc_disabled++; /* four slabs of garbage per phase */
        for (int i = 0; i < 9600; i++) cljn_str_from(text, (long)sizeof text);
        gc_disabled--;
        cljn_gc_force();
    }
    size_t all = 0;
    size_t idle = heap_idle_slabs(c, &all); /* earlier tests may leave spares */
    CHECK(all - idle >= 4);
    return 0;
}

/* A full HAMT node, 32 pairs in a bitmap node, lives in a slab size class
 * rather than a malloc'd direct allocation (#1175), so filling and dropping
 * maps reuses slab slots without malloc and free. */
static int test_full_hamt_nodes_live_in_slabs(void) {
    Value base = cljn_gc_enter(1);
    Obj *full = obj_alloc(sizeof(MNode) + 64 * sizeof(Value), T_MNODE);
    ((MNode *)full)->bitmap = 0; /* no slots for a collector to trace */
    CHECK(full->szc != 0);
    Value m = cljn_map_alloc(0);
    for (int64_t i = 0; i < 2000; i++) {
        cljn_gc_set(base, m);
        m = cljn_assoc(m, MK_FIX(i), MK_FIX(2 * i));
    }
    cljn_gc_set(base, m);
    MNode *root = (MNode *)((HMap *)m)->root;
    CHECK(__builtin_popcount(root->bitmap) == 32 && root->h.szc != 0);
    CHECK(FIX(cljn_get(m, MK_FIX(1999))) == 3998);
    cljn_gc_leave(base);
    return 0;
}

/* A plain symbol caches its hasheq in `h.hash` on the first hash (#1477), so a
 * catch's class set is not rehashed per throw; a symbol with metadata keeps its
 * flag and hashes as the plain one. */
static int test_symbol_hash_is_cached(void) {
    Value base = cljn_gc_enter(3);
    Value sym = cljn_sym("clojure.lang.ExceptionInfo", 26);
    cljn_gc_set(base, sym);
    uint32_t first = cljn_hash(sym);
    CHECK(((Obj *)sym)->hash == first && first > SYM_META_FLAG);
    CHECK(cljn_hash(sym) == first);
    Value meta = cljn_map_alloc(0);
    cljn_gc_set(base + 1, meta);
    Value decorated = sym_with_meta(sym, meta);
    cljn_gc_set(base + 2, decorated);
    CHECK(cljn_hash(decorated) == first && sym_meta_p((Obj *)decorated));
    CHECK(cljn_hash(cljn_sym("clojure.lang.ExceptionInfo", 26)) == first);
    cljn_gc_leave(base);
    return 0;
}

/* Slots of test_records_keep_their_fields_in_slots: the record type and
 * field keywords, rooted for the whole test. */
enum { REC_P = 6, REC_X, REC_Y, REC_Z, REC_SLOTS };

/* A fresh record `#P{:x x, :y y}` built as generated code builds it
 * (ADR-0036), with the keys vector at gc_stack[keys], built on first use.
 * GC: the caller roots the keywords at base + REC_P.. and the slot `keys`. */
static Value record_xy(Value base, Value keys, Value x, Value y) {
    if (gc_stack[keys] == NIL) {
        cljn_gc_set(keys, cljn_vec_conj(cljn_vec_empty(), gc_stack[base + REC_X]));
        cljn_gc_set(keys, cljn_vec_conj(gc_stack[keys], gc_stack[base + REC_Y]));
    }
    Value record = cljn_record_alloc(gc_stack[base + REC_P], gc_stack[keys]);
    cljn_record_set_field(record, 0, x);
    cljn_record_set_field(record, 1, y);
    return record;
}

/* Whether `v` prints as `text`. GC: the caller roots `v`. */
static int prints_as(Value v, const char *text) {
    const Str *s = (const Str *)cljn_to_str(v);
    return strlen(text) == s->len && memcmp(s->data, text, s->len) == 0;
}

/* A record keeps one slot per declared field (ADR-0036, #1177): keyword reads
 * and counts read the slots; assoc of a field copies the record, assoc of
 * another key extends it; dissoc of a field gives a plain map; entries list
 * the fields first; and records of two key vectors compare equal. */
static int test_records_keep_their_fields_in_slots(void) {
    Value base = cljn_gc_enter(REC_SLOTS);
    const char *names[] = {"P", "x", "y", "z"};
    for (int i = 0; i < 4; i++) cljn_gc_set(base + REC_P + i, cljn_kw(names[i], 1));
    cljn_gc_set(base + 1, record_xy(base, base, MK_FIX(1), MK_FIX(2)));
    cljn_gc_force();
    Value p = gc_stack[base + 1], x = gc_stack[base + REC_X], z = gc_stack[base + REC_Z];
    CHECK(FIX(cljn_get_keyword(p, x)) == 1 && FIX(cljn_count(p)) == 2);
    CHECK(((Record *)p)->map == NIL && cljn_get_keyword_or(p, z, MK_FIX(9)) == MK_FIX(9));
    cljn_gc_set(base + 2, cljn_assoc(p, x, MK_FIX(5)));
    CHECK(FIX(cljn_get(gc_stack[base + 2], x)) == 5 && FIX(cljn_get(p, x)) == 1);
    cljn_gc_set(base + 3, cljn_assoc(p, z, MK_FIX(3)));
    cljn_gc_force();
    Value extended = gc_stack[base + 3];
    CHECK(FIX(cljn_count(extended)) == 3 && cljn_contains(extended, z) == TRUEV);
    CHECK(prints_as(extended, "#P{:x 1, :y 2, :z 3}"));
    CHECK(obj_type(cljn_map_dissoc(extended, z)) == T_RECORD);
    CHECK(cljn_map_dissoc(p, z) == p);
    Value without_x = cljn_map_dissoc(extended, x);
    cljn_gc_set(base + 4, without_x);
    CHECK(obj_type(without_x) == T_MAP && FIX(cljn_count(without_x)) == 2);
    CHECK(cljn_first(cljn_map_keys(extended)) == x);
    cljn_gc_set(base + 5, NIL);
    cljn_gc_set(base + 4, record_xy(base, base + 5, MK_FIX(1), MK_FIX(2)));
    CHECK(gc_stack[base + 5] != gc_stack[base]);
    CHECK(cljn_equal_raw(gc_stack[base + 4], p) && !cljn_equal_raw(gc_stack[base + 2], p));
    cljn_gc_leave(base);
    return 0;
}

/* Whether `got` holds the fixnums start..end-1 of the source `0, 1, ...`. */
static int subvec_holds(Value got, int64_t start, int64_t end) {
    if (obj_type(got) != T_VEC || ((PVec *)got)->count != end - start) return 0;
    for (int64_t i = start; i < end; i++) {
        if (FIX(pv_nth((PVec *)got, i - start)) != i) return 0;
    }
    return cljn_vec_meta(got) == NIL;
}

/* subvec copies the range (#1478): an empty, a one-tail and a multi-level
 * range, across the tail and trie boundaries, survive a collection, and the
 * source keeps its elements. A range of at most 32 items allocates only the
 * wrapper, root and tail of cljn_vec_of. */
static int test_subvec_copies_the_range(void) {
    Value base = cljn_gc_enter(5);
    Value source = cljn_vec_empty();
    for (int64_t i = 0; i < 1100; i++) {
        cljn_gc_set(base, source);
        source = cljn_vec_conj(source, MK_FIX(i));
    }
    cljn_gc_set(base, source);
    gc_disabled++;
    size_t before = alloc_since_gc;
    Value small = cljn_subvec(source, MK_FIX(1020), MK_FIX(1052));
    CHECK(alloc_since_gc - before == 3);
    gc_disabled--;
    cljn_gc_set(base + 1, small);
    cljn_gc_set(base + 2, cljn_subvec(source, MK_FIX(7), MK_FIX(7)));
    cljn_gc_set(base + 3, cljn_subvec(source, MK_FIX(5), MK_FIX(1090)));
    cljn_gc_set(base + 4, cljn_subvec(source, MK_FIX(0), MK_FIX(1100)));
    cljn_gc_force();
    CHECK(subvec_holds(small, 1020, 1052));
    CHECK(subvec_holds(gc_stack[(size_t)base + 2], 7, 7));
    CHECK(subvec_holds(gc_stack[(size_t)base + 3], 5, 1090));
    CHECK(subvec_holds(gc_stack[(size_t)base + 4], 0, 1100));
    CHECK(subvec_holds(source, 0, 1100));
    cljn_gc_leave(base);
    return 0;
}

/* The metadata map stays alive through the vector and survives updates. */
static int test_persistent_vector_metadata(void) {
    Value base = cljn_gc_enter(3);
    Value original = cljn_vec_empty();
    cljn_gc_set(base, original);
    Value metadata = cljn_map_alloc(0);
    cljn_gc_set(base + 1, metadata);
    Value decorated = cljn_vec_with_meta(original, metadata);
    cljn_gc_set(base + 2, decorated);
    cljn_gc_set(base + 1, NIL);
    cljn_gc_force();
    CHECK(original != decorated && cljn_equal_raw(original, decorated));
    CHECK(cljn_vec_meta(original) == NIL && cljn_vec_meta(decorated) == metadata);
    Value grown = cljn_vec_conj(decorated, MK_FIX(42));
    cljn_gc_set(base + 2, grown);
    Value changed = cljn_vec_assoc(grown, MK_FIX(0), MK_FIX(43));
    CHECK(cljn_vec_meta(changed) == metadata);
    cljn_gc_leave(base);
    return 0;
}

/* A short literal is one wrapper, root and tail (#654); it behaves as the
 * vector built by conj, at the 0, 1, 3 and 32 boundaries and when extended. */
static int test_vec_of_fills_one_tail(void) {
    Value base = cljn_gc_enter(36);
    for (int64_t i = 0; i < 32; i++) {
        cljn_gc_set(base + i, MK_FIX(i * 10));
    }
    Value *items = &gc_stack[(size_t)base];
    gc_disabled++;
    size_t before = alloc_since_gc;
    Value three = cljn_vec_of(items, 3);
    CHECK(alloc_since_gc - before == 3);
    gc_disabled--;
    cljn_gc_set(base + 32, three);
    CHECK(((PVec *)three)->count == 3 && ((PVec *)three)->tail_len == 3);
    CHECK(FIX(pv_nth((PVec *)three, 2)) == 20);
    CHECK(((PVec *)cljn_vec_of(items, 0))->count == 0);
    CHECK(FIX(pv_nth((PVec *)cljn_vec_of(items, 1), 0)) == 0);
    Value full = cljn_vec_of(items, 32);
    cljn_gc_set(base + 33, full);
    Value extended = cljn_vec_conj(full, MK_FIX(320));
    cljn_gc_set(base + 34, extended);
    cljn_gc_force();
    CHECK(((PVec *)full)->count == 32 && FIX(pv_nth((PVec *)full, 31)) == 310);
    CHECK(((PVec *)extended)->count == 33 && ((PVec *)extended)->tail_len == 1);
    CHECK(FIX(pv_nth((PVec *)extended, 31)) == 310 && FIX(pv_nth((PVec *)extended, 32)) == 320);
    Value chain = cljn_vec_empty();
    for (int i = 0; i < 3; i++) {
        cljn_gc_set(base + 35, chain);
        chain = cljn_vec_conj(chain, items[i]);
    }
    CHECK(cljn_equal_raw(three, chain));
    cljn_gc_leave(base);
    return 0;
}

static int test_hamt_promotion_update_and_removal(void) {
    Value base = cljn_gc_enter(4);
    Value map = cljn_map_alloc(0);
    cljn_gc_set(base, map);
    Value map_at_eight = NIL;

    for (int64_t i = 0; i < 9; i++) {
        map = cljn_map_assoc(map, MK_FIX(i), MK_FIX(i * 10));
        cljn_gc_set(base, map);
        if (i == 7) {
            map_at_eight = map;
            cljn_gc_set(base + 1, map_at_eight);
        }
    }

    CHECK(obj_type(map_at_eight) == T_MAP);
    CHECK(((Map *)map_at_eight)->n == 8);
    CHECK(obj_type(map) == T_HMAP);
    CHECK(((HMap *)map)->count == 9);
    CHECK(FIX(cljn_map_get(map, MK_FIX(8))) == 80);

    Value changed = cljn_map_assoc(map_at_eight, MK_FIX(0), MK_FIX(999));
    cljn_gc_set(base + 2, changed);
    CHECK(FIX(cljn_map_get(map_at_eight, MK_FIX(0))) == 0);
    CHECK(FIX(cljn_map_get(changed, MK_FIX(0))) == 999);

    /* A hash map stays one after a removal, as on the JVM (#1112). */
    Value removed = cljn_map_dissoc(map, MK_FIX(4));
    cljn_gc_set(base + 3, removed);
    CHECK(obj_type(removed) == T_HMAP);
    CHECK(((HMap *)removed)->count == 8);
    CHECK(cljn_map_contains(removed, MK_FIX(4)) == FALSEV);
    CHECK(FIX(cljn_map_get(removed, MK_FIX(5))) == 50);
    CHECK(cljn_map_dissoc(removed, MK_FIX(4)) == removed);
    for (int64_t i = 0; i < 9; i++) {
        cljn_gc_set(base + 3, cljn_map_dissoc(gc_stack[base + 3], MK_FIX(i)));
    }
    CHECK(obj_type(gc_stack[base + 3]) == T_HMAP && ((HMap *)gc_stack[base + 3])->count == 0);
    CHECK(cljn_equal_raw(gc_stack[base + 3], cljn_map_alloc(0)));

    cljn_gc_force();
    CHECK(FIX(cljn_map_get(map, MK_FIX(8))) == 80);
    CHECK(FIX(cljn_map_get(changed, MK_FIX(0))) == 999);
    cljn_gc_leave(base);
    cljn_gc_force();
    return 0;
}

static int llrb_black_height(Value node, Value *previous, int *seen) {
    if (node == NIL) return 1;
    TNode *current = (TNode *)node;

    if (tn_red(current->right)) return -1;
    if (current->red && (tn_red(current->left) || tn_red(current->right))) return -1;

    int left = llrb_black_height(current->left, previous, seen);
    if (left < 0) return -1;
    if (*seen && compare_raw(*previous, current->key) >= 0) return -1;
    *previous = current->key;
    *seen = 1;
    int right = llrb_black_height(current->right, previous, seen);
    if (right < 0 || left != right) return -1;
    return left + (current->red ? 0 : 1);
}

static int test_sorted_map_llrb_invariants(void) {
    Value base = cljn_gc_enter(1);
    Value map = cljn_sorted_map_empty();
    cljn_gc_set(base, map);

    for (int64_t i = 0; i < 128; i++) {
        int64_t key = (i * 37) % 128;
        map = cljn_sorted_assoc(map, MK_FIX(key), MK_FIX(key * 2));
        cljn_gc_set(base, map);
    }
    CHECK(((Sorted *)map)->count == 128);
    CHECK(!tn_red(((Sorted *)map)->root));
    Value previous = NIL;
    int seen = 0;
    CHECK(llrb_black_height(((Sorted *)map)->root, &previous, &seen) > 0);

    for (int64_t key = 0; key < 128; key += 3) {
        map = cljn_sorted_dissoc(map, MK_FIX(key));
        cljn_gc_set(base, map);
    }
    CHECK(((Sorted *)map)->count == 85);
    CHECK(!tn_red(((Sorted *)map)->root));
    previous = NIL;
    seen = 0;
    CHECK(llrb_black_height(((Sorted *)map)->root, &previous, &seen) > 0);

    cljn_gc_force();
    CHECK(FIX(cljn_sorted_get(map, MK_FIX(127))) == 254);
    CHECK(cljn_sorted_contains(map, MK_FIX(126)) == FALSEV);
    cljn_gc_leave(base);
    cljn_gc_force();
    return 0;
}

static int finally_calls = 0;

static Value throwing_body(Value self, int64_t argc, Value *argv) {
    (void)self;
    (void)argc;
    (void)argv;
    return cljn_throw(MK_FIX(41));
}

static Value catching_handler(Value self, int64_t argc, Value *argv) {
    (void)self;
    CHECK(argc == 1);
    return cljn_inc(argv[0]);
}

static Value finally_handler(Value self, int64_t argc, Value *argv) {
    (void)self;
    (void)argc;
    (void)argv;
    finally_calls++;
    return NIL;
}

static int test_exception_unwind_restores_runtime_state(void) {
    Value base = cljn_gc_enter(3);
    Value body = cljn_make_fn((Value)(intptr_t)&throwing_body, 0, 0);
    cljn_gc_set(base, body);
    Value catcher = cljn_make_fn((Value)(intptr_t)&catching_handler, 1, 0);
    cljn_gc_set(base + 1, catcher);
    Value finalizer = cljn_make_fn((Value)(intptr_t)&finally_handler, 0, 0);
    cljn_gc_set(base + 2, finalizer);

    int64_t expected_sp = gc_sp;
    int expected_disabled = gc_disabled;
    finally_calls = 0;
    Value result = cljn_try(body, catcher, finalizer);

    CHECK(result == MK_FIX(42));
    CHECK(finally_calls == 1);
    CHECK(gc_sp == expected_sp);
    CHECK(gc_disabled == expected_disabled);
    cljn_gc_leave(base);
    cljn_gc_force();
    return 0;
}

/* Java String.trim and clojure.string/trim use different whitespace rules. */
static int test_string_trim_rules(void) {
    Value base = cljn_gc_enter(2);
    Value input = cljn_str_from("\x00\x08 x \x1f", 6);
    cljn_gc_set(base, input);
    Value java = cljn_str_trim(input, MK_FIX(STR_TRIM_LEFT | STR_TRIM_RIGHT | STR_TRIM_JAVA));
    cljn_gc_set(base + 1, java);
    Str *trimmed = str_require(java, "test: expected string");
    CHECK(trimmed->len == 1 && trimmed->data[0] == 'x');
    CHECK(cljn_str_trim(java, MK_FIX(STR_TRIM_LEFT | STR_TRIM_RIGHT | STR_TRIM_JAVA)) == java);
    Value spaces = cljn_str_trim(input, MK_FIX(STR_TRIM_LEFT | STR_TRIM_RIGHT));
    trimmed = str_require(spaces, "test: expected string");
    CHECK(trimmed->len == 4 && memcmp(trimmed->data, "\x00\x08 x", 4) == 0);
    cljn_gc_leave(base);
    return 0;
}


/* The UTF-16 unit cache of a string (#1099): the first query records the unit
 * count and whether the text is ASCII in `h.hash`; ASCII text then maps unit i
 * to byte i without scanning. Keywords keep their interned text hash. */
static int test_string_unit_cache(void) {
    Value base = cljn_gc_enter(3);
    Value ascii = cljn_str_from("hello", 5);
    cljn_gc_set(base, ascii);
    const Str *s = (const Str *)ascii;
    int low = 1;
    CHECK(s->h.hash == 0);
    CHECK(str_unit_cache(s) == (STR_UNITS_KNOWN | STR_UNITS_ASCII | 5));
    CHECK(s->h.hash == (STR_UNITS_KNOWN | STR_UNITS_ASCII | 5));
    CHECK(str_units_before(s, 3) == 3 && str_units_before(s, s->len) == 5);
    CHECK(str_unit_offset(s, 2, &low) == 2 && !low);
    CHECK(str_unit_offset(s, 5, &low) == s->len);
    CHECK(str_unit_offset(s, 6, &low) == s->len + 1);
    CHECK(str_unit_at(s, 4) == MK_CHAR('o') && str_unit_at(s, 5) == MNOTFOUND);

    Value wide = cljn_str_from("a\xce\xbb\xc3\xa9", 5);
    cljn_gc_set(base + 1, wide);
    const Str *w = (const Str *)wide;
    CHECK(str_unit_cache(w) == (STR_UNITS_KNOWN | 3));
    CHECK(str_units_before(w, w->len) == 3 && str_units_before(w, 3) == 2);
    CHECK(str_unit_offset(w, 2, &low) == 3 && !low);
    Value stray = cljn_str_from("\xa9z", 2);
    cljn_gc_set(base + 1, stray);
    CHECK(str_unit_cache((const Str *)stray) == (STR_UNITS_KNOWN | 1));
    Value empty = cljn_str_from("", 0);
    cljn_gc_set(base + 1, empty);
    CHECK(str_unit_cache((const Str *)empty) == (STR_UNITS_KNOWN | STR_UNITS_ASCII));

    Value kw = cljn_kw("unit-cache", 10);
    cljn_gc_set(base + 2, kw);
    uint32_t text_hash = ((const Str *)kw)->h.hash;
    CHECK(str_units_before((const Str *)kw, 10) == 10);
    CHECK(((const Str *)kw)->h.hash == text_hash);
    cljn_gc_leave(base);
    return 0;
}

/* UTF-16 unit indexing over WTF-8 strings (#216, #322): "aλé" is 1 + 2 + 2 bytes and
 * "a😀b" is 1 + 4 + 1 bytes, the emoji counting two units (D83D DE00). */
static int test_string_utf16_units(void) {
    Value base = cljn_gc_enter(3);
    Value text = cljn_str_from("a\xce\xbb\xc3\xa9", 5);
    cljn_gc_set(base, text);
    const Str *s = (const Str *)text;
    int low;
    CHECK(str_units_before(s, s->len) == 3);
    CHECK(str_units_before(s, 3) == 2);
    CHECK(str_unit_offset(s, 2, &low) == 3 && !low);
    CHECK(str_unit_offset(s, 3, &low) == s->len);
    CHECK(str_unit_offset(s, 4, &low) == s->len + 1);
    CHECK(str_unit_at(s, 1) == MK_CHAR(0x3BB));
    CHECK(str_unit_at(s, 3) == MNOTFOUND);
    CHECK(str_unit_at(s, -1) == MNOTFOUND);
    Value stray = cljn_str_from("\xa9z", 2);
    cljn_gc_set(base + 1, stray);
    CHECK(str_units_before((const Str *)stray, 2) == 1);

    Value astral = cljn_str_from("a\xf0\x9f\x98\x80" "b", 6);
    cljn_gc_set(base + 1, astral);
    const Str *e = (const Str *)astral;
    CHECK(str_units_before(e, e->len) == 4);
    CHECK(str_unit_offset(e, 2, &low) == 1 && low);
    CHECK(str_unit_offset(e, 3, &low) == 5 && !low);
    CHECK(str_unit_at(e, 1) == MK_CHAR(0xD83D));
    CHECK(str_unit_at(e, 2) == MK_CHAR(0xDE00));
    Value seq = str_unit_seq(astral, 2);
    cljn_gc_set(base + 2, seq);
    cljn_gc_force();
    CHECK(((Cons *)seq)->head == MK_CHAR(0xDE00));
    CHECK(((Cons *)((Cons *)seq)->tail)->head == MK_CHAR('b'));
    CHECK(str_unit_seq(astral, 4) == EMPTY);

    char joined[] = "x\xed\xa0\xbd\xed\xb8\x80y\xed\xa0\xbd";
    CHECK(str_join_surrogates(joined, 11) == 9);
    CHECK(memcmp(joined, "x\xf0\x9f\x98\x80y\xed\xa0\xbd", 9) == 0);
    char reversed[] = "\xed\xb8\x80\xed\xa0\xbd";
    CHECK(str_join_surrogates(reversed, 6) == 6);
    Value pair = cljn_str_from("\xed\xa0\xbd\xed\xb8\x80", 6);
    cljn_gc_set(base + 2, pair);
    Value emoji = cljn_str_from("\xf0\x9f\x98\x80", 4);
    CHECK(((Str *)pair)->len == 4 && cljn_equal_raw(pair, emoji));
    cljn_gc_leave(base);
    return 0;
}

/* `str` of a string is that string, as `String.toString` on the JVM (#653);
 * other values still format into a new string. */
static int test_to_str_reuses_an_existing_string(void) {
    Value base = cljn_gc_enter(2);
    Value text = cljn_str_from("a\0b", 3);
    cljn_gc_set(base, text);
    CHECK(cljn_to_str(text) == text);
    Value number = cljn_to_str(MK_FIX(42));
    cljn_gc_set(base + 1, number);
    CHECK(obj_type(number) == T_STR && ((Str *)number)->len == 2);
    CHECK(memcmp(((Str *)number)->data, "42", 2) == 0);
    Value empty = cljn_to_str(NIL);
    CHECK(obj_type(empty) == T_STR && ((Str *)empty)->len == 0);
    cljn_gc_leave(base);
    return 0;
}

/* Concatenating canonical strings joins a high surrogate ending the left operand
 * with a low surrogate starting the right one, and leaves every other byte,
 * embedded NUL included, unchanged (#322, #653). */
static int test_str_concat_joins_surrogates_at_the_seam(void) {
    Value base = cljn_gc_enter(4);
    Value high = cljn_str_from("a\0\xed\xa0\xbd", 5);
    cljn_gc_set(base, high);
    Value low = cljn_str_from("\xed\xb8\x80z", 4);
    cljn_gc_set(base + 1, low);
    Value joined = cljn_str_concat(high, low);
    cljn_gc_set(base + 2, joined);
    CHECK(((Str *)joined)->len == 7);
    CHECK(memcmp(((Str *)joined)->data, "a\0\xf0\x9f\x98\x80z", 7) == 0);
    Value reversed = cljn_str_concat(low, high);
    cljn_gc_set(base + 2, reversed);
    CHECK(((Str *)reversed)->len == 9);
    CHECK(memcmp(((Str *)reversed)->data, "\xed\xb8\x80za\0\xed\xa0\xbd", 9) == 0);
    Value lone = cljn_str_concat(high, high);
    CHECK(((Str *)lone)->len == 10);
    Value empty = cljn_str_from("", 0);
    cljn_gc_set(base + 3, empty);
    Value triplet = cljn_str_concat3(high, empty, low);
    cljn_gc_set(base + 2, triplet);
    CHECK(((Str *)triplet)->len == 7);
    CHECK(memcmp(((Str *)triplet)->data, "a\0\xf0\x9f\x98\x80z", 7) == 0);
    Value with_null = cljn_str_concat3(high, NIL, low);
    CHECK(((Str *)with_null)->len == 13);
    cljn_gc_leave(base);
    return 0;
}

/* Count connections accepted from `fd` (non-blocking) until `want` or ~300 ms. */
static int drain_accept_queue(int fd, int want) {
    int accepted = 0;
    for (int tries = 0; tries < 30 && accepted < want; tries++) {
        int c;
        while ((c = accept(fd, NULL, NULL)) >= 0) { close(c); accepted++; }
        poll(NULL, 0, 10);
    }
    return accepted;
}

/* #344: handshakes that arrive while the single-threaded server is busy must wait
 * in the accept queue. With `listen(fd, 16)` Linux dropped the final ACK of the
 * 18th and later clients, which then stalled for a TCP retransmission. */
static int test_listener_queues_more_than_sixteen_handshakes(void) {
    enum { CLIENTS = 64 };
    int64_t base = (int64_t)cljn_gc_enter(MK_FIX(1));
    Value server = cljn_http_server_open(MK_FIX(0));
    cljn_gc_set(base, server);
    HttpServer *s = (HttpServer *)server;
    struct sockaddr_in addr;
    memset(&addr, 0, sizeof addr);
    addr.sin_family = AF_INET;
    addr.sin_port = htons((uint16_t)FIX(cljn_http_server_port(server)));
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    int clients[CLIENTS];
    for (int i = 0; i < CLIENTS; i++) {
        clients[i] = socket(AF_INET, SOCK_STREAM | SOCK_NONBLOCK, 0);
        CHECK(clients[i] >= 0);
        connect(clients[i], (struct sockaddr *)&addr, sizeof addr);
    }
    fcntl(s->listen_fd, F_SETFL, fcntl(s->listen_fd, F_GETFL) | O_NONBLOCK);
    int accepted = drain_accept_queue(s->listen_fd, CLIENTS);
    for (int i = 0; i < CLIENTS; i++) close(clients[i]);
    cljn_http_server_close(server);
    cljn_gc_leave(base);
    CHECK(accepted == CLIENTS);
    return 0;
}

/* Connect a blocking client to `server` and send one complete GET request. */
static int http_test_client(Value server) {
    struct sockaddr_in addr;
    memset(&addr, 0, sizeof addr);
    addr.sin_family = AF_INET;
    addr.sin_port = htons((uint16_t)FIX(cljn_http_server_port(server)));
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    int fd = socket(AF_INET, SOCK_STREAM, 0);
    if (fd < 0 || connect(fd, (struct sockaddr *)&addr, sizeof addr) != 0) return -1;
    static const char req[] = "GET /a HTTP/1.1\r\nHost: x\r\n\r\n";
    if (send(fd, req, sizeof req - 1, 0) != (ssize_t)(sizeof req - 1)) return -1;
    return fd;
}

/* Send `text` on the connected client `fd`; returns 0 when every byte left. */
static int http_test_send(int fd, const char *text) {
    size_t n = strlen(text);
    return send(fd, text, n, 0) == (ssize_t)n ? 0 : -1;
}

/* Receive one response on `fd` into `out` (NUL-terminated) until its header
 * block and `content-length` body have arrived or the peer closed. Returns the
 * byte count. */
static long http_test_recv_response(int fd, char *out, size_t cap) {
    size_t len = 0;
    for (;;) {
        int64_t need = http_request_end(out, (int64_t)len);
        if (need >= 0 && (int64_t)len >= need) break;
        ssize_t r = recv(fd, out + len, cap - 1 - len, 0);
        if (r <= 0) break;
        len += (size_t)r;
    }
    out[len] = 0;
    return (long)len;
}

/* Answer the current request of `server` with 200 "ok" from frame slot `slot`. */
static void http_test_answer(Value server, Value frame, int64_t slot) {
    Value body = cljn_str_from("ok", 2);
    cljn_gc_set(frame + (Value)slot, body);
    Value resp = http_test_response(frame, slot, 200, NIL, body);
    cljn_http_server_respond(server, resp);
}

/* ADR-0025 §3: the persistence rules read the request line and Connection. */
static int test_http_keep_alive_rules(void) {
    static const char v11[] = "GET / HTTP/1.1\r\nHost: x\r\n\r\n";
    static const char v10[] = "GET / HTTP/1.0\r\nHost: x\r\n\r\n";
    static const char closing[] = "GET / HTTP/1.1\r\nCONNECTION:  Close\r\n\r\n";
    static const char other[] = "GET / HTTP/1.1\r\nConnection: upgrade\r\n\r\n";
    static const char body[] = "POST / HTTP/1.1\r\ncontent-length: 3\r\n\r\nabcGET";
    CHECK(http_request_keeps_alive(v11, (int64_t)sizeof v11 - 1));
    CHECK(!http_request_keeps_alive(v10, (int64_t)sizeof v10 - 1));
    CHECK(!http_request_keeps_alive(closing, (int64_t)sizeof closing - 1));
    CHECK(http_request_keeps_alive(other, (int64_t)sizeof other - 1));
    CHECK(http_request_end(body, (int64_t)sizeof body - 1) == (int64_t)sizeof body - 1 - 3);
    CHECK(http_request_end(v11, 10) == -1);
    return 0;
}

/* #1053: a persistent client joins the epoll set once. Answering a request
 * and waiting for the next one on the same connection cost no epoll_ctl. */
static int test_http_conns_register_clients_once(void) {
    static const char request[] = "GET / HTTP/1.1\r\nHost: x\r\n\r\n";
    const size_t n = sizeof request - 1;
    HttpConns *cs = http_conns_new();
    CHECK(cs != NULL);
    int sv[2];
    CHECK(socketpair(AF_UNIX, SOCK_STREAM, 0, sv) == 0);
    int i = http_conns_add(cs, sv[0], 0);
    epoll_ctl_calls = 0;
    http_conn_receive(cs, i, 0); /* nothing received yet: joins the set */
    CHECK(epoll_ctl_calls == 1);
    for (int round = 0; round < 3; round++) {
        CHECK(write(sv[1], request, n) == (ssize_t)n);
        struct epoll_event event;
        CHECK(epoll_wait(cs->epfd, &event, 1, 1000) == 1);
        CHECK(event.data.u64 == (uint64_t)i);
        http_conn_receive(cs, i, 0);
        CHECK(http_conns_dequeue(cs) == i);
        cs->conn[i].state = HTTP_CONN_CURRENT;
        http_conn_consume(&cs->conn[i], n);
        http_conn_continue(cs, i); /* answered: reading again */
        CHECK(cs->conn[i].state == HTTP_CONN_READING);
    }
    CHECK(epoll_ctl_calls == 1);
    close(sv[1]);
    http_conns_free(cs);
    return 0;
}

/* Render `resp` into the server-owned output buffer of `cs` and compare it with
 * `expected`. Releases the buffer for the next response afterwards. */
static int http_test_render_owned(HttpConns *cs, Value resp, const char *expected, size_t len) {
    HttpResp r;
    http_resp_read(resp, &r);
    const SB *out = http_conns_render(cs, &r);
    CHECK(out == &cs->out);
    CHECK(out->len == len);
    CHECK(memcmp(out->p, expected, len) == 0);
    http_conns_release_out(cs);
    CHECK(cs->out.len == 0);
    return 0;
}

/* #672: repeated responses reuse the server's output buffer without growing it;
 * an unusually large response is not retained, and a new server starts empty. */
static int test_http_conns_reuse_the_response_buffer(void) {
    Value frame = cljn_gc_enter(2);
    static const char text[] = "HTTP/1.1 200 OK\r\ncontent-length: 3\r\nconnection: close\r\n\r\nxyz";
    Value small = http_test_response(frame, 0, 200, NIL, cljn_str_from("xyz", 3));
    HttpConns *cs = http_conns_new();
    CHECK(cs != NULL && cs->out.p == NULL && cs->out.cap == 0);
    CHECK(http_test_render_owned(cs, small, text, sizeof text - 1) == 0);
    const char *storage = cs->out.p;
    size_t cap = cs->out.cap;
    for (int round = 0; round < 3; round++) {
        CHECK(http_test_render_owned(cs, small, text, sizeof text - 1) == 0);
        CHECK(cs->out.p == storage && cs->out.cap == cap);
    }
    char *big = malloc(HTTP_RESP_RETAIN_MAX + 1);
    CHECK(big != NULL);
    memset(big, 'b', HTTP_RESP_RETAIN_MAX + 1);
    Value large = http_test_response(frame, 1, 200, NIL, cljn_str_from(big, HTTP_RESP_RETAIN_MAX + 1));
    free(big);
    HttpResp r;
    http_resp_read(large, &r);
    CHECK(http_conns_render(cs, &r)->len > HTTP_RESP_RETAIN_MAX);
    http_conns_release_out(cs);
    CHECK(cs->out.p == NULL && cs->out.cap == 0 && cs->out.len == 0);
    CHECK(http_test_render_owned(cs, small, text, sizeof text - 1) == 0);
    http_conns_free(cs);
    cs = http_conns_new();
    CHECK(cs != NULL && cs->out.p == NULL);
    http_conns_free(cs);
    cljn_gc_leave(frame);
    return 0;
}

/* ADR-0025: one connection serves several requests, keeping its own buffer; a
 * keep-alive response omits `connection: close` and `Connection: close` ends it. */
static int test_server_keeps_connections_open(void) {
    Value base = cljn_gc_enter(3);
    Value server = cljn_http_server_open(MK_FIX(0));
    cljn_gc_set(base, server);
    HttpServer *s = (HttpServer *)server;
    CHECK((fcntl(s->listen_fd, F_GETFL) & O_NONBLOCK) != 0);
    int client = http_test_client(server);
    CHECK(client >= 0);
    char reply[512];
    for (int round = 0; round < 3; round++) {
        if (round > 0) CHECK(http_test_send(client, "GET /b HTTP/1.1\r\nHost: x\r\n\r\n") == 0);
        CHECK(obj_type(cljn_http_server_accept(server)) == T_MAP);
        CHECK(s->conns->count == 1 && s->conn_fd >= 0);
        http_test_answer(server, base, 1);
        CHECK(http_test_recv_response(client, reply, sizeof reply) > 0);
        CHECK(strstr(reply, "HTTP/1.1 200 OK\r\n") == reply && strstr(reply, "connection") == NULL);
        CHECK(s->conns->count == 1 && s->conn_fd == -1);
    }
    CHECK(http_test_send(client, "GET /c HTTP/1.1\r\nConnection: close\r\n\r\n") == 0);
    CHECK(obj_type(cljn_http_server_accept(server)) == T_MAP);
    http_test_answer(server, base, 1);
    CHECK(http_test_recv_response(client, reply, sizeof reply) > 0);
    CHECK(strstr(reply, "connection: close\r\n") != NULL);
    CHECK(s->conns->count == 0);
    CHECK(recv(client, reply, sizeof reply, 0) == 0); /* the server closed it */
    close(client);
    cljn_http_server_close(server);
    CHECK(s->conns == NULL && s->listen_fd == -1);
    cljn_gc_leave(base);
    return 0;
}

/* #577: opening the server collects the garbage left by program startup, so it
 * does not share the first collection cycle with the first requests; rooted
 * values survive. GC stress is paused so the budget counters are observable. */
static int test_server_open_collects_startup_garbage(void) {
    int saved_stress = gc_stress;
    gc_stress = 0;
    int64_t base = (int64_t)cljn_gc_enter(MK_FIX(2));
    cljn_gc_set(base, cljn_str_from("kept", 4));
    for (int i = 0; i < 64; i++) {
        (void)cljn_str_from("startup garbage", 15);
    }
    CHECK(alloc_since_gc >= 64);
    Value server = cljn_http_server_open(MK_FIX(0));
    cljn_gc_set(base + 1, server);
    CHECK(alloc_since_gc == 1); /* only the server handle since the collection */
    CHECK(alloc_bytes_since_gc < 4096);
    Str *kept = (Str *)gc_stack[base];
    CHECK(kept->len == 4 && memcmp(kept->data, "kept", 4) == 0);
    CHECK(obj_type(server) == T_HTTP_SERVER);
    CHECK(gc_module_finalizers[T_HTTP_SERVER] == http_server_finalize); /* #1208 */
    cljn_http_server_close(server);
    cljn_gc_leave(base);
    gc_stress = saved_stress;
    return 0;
}

/* #480: compile-time slot ids are sparse, so most slots below the highest
 * registered one stay empty. A collection skips the empty slots and keeps every
 * registered value, including one registered again. */
static int test_const_cache_keeps_sparse_registered_constants(void) {
    int saved_stress = gc_stress;
    gc_stress = 0;
    int64_t far = CONST_MAX - 1, near = CONST_MAX - 3;
    cljn_const_register((Value)far, cljn_str_from("far", 3));
    cljn_const_register((Value)near, cljn_str_from("near", 4));
    cljn_const_register((Value)far, cljn_const_cache[far]);
    CHECK(cljn_const_cache[CONST_MAX - 2] == 0);
    gc_collect();
    Str *kept_far = (Str *)cljn_const_cache[far];
    Str *kept_near = (Str *)cljn_const_cache[near];
    CHECK(kept_far->len == 3 && memcmp(kept_far->data, "far", 3) == 0);
    CHECK(kept_near->len == 4 && memcmp(kept_near->data, "near", 4) == 0);
    gc_stress = saved_stress;
    return 0;
}

/* Connect a client to `server` that sends only a request line and then closes its
 * write side, so the server reads a truncated request. */
static int http_test_truncated_client(Value server) {
    struct sockaddr_in addr;
    memset(&addr, 0, sizeof addr);
    addr.sin_family = AF_INET;
    addr.sin_port = htons((uint16_t)FIX(cljn_http_server_port(server)));
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    int fd = socket(AF_INET, SOCK_STREAM, 0);
    if (fd < 0 || connect(fd, (struct sockaddr *)&addr, sizeof addr) != 0) return -1;
    static const char part[] = "GET /a HTTP/1.1\r\n";
    if (send(fd, part, sizeof part - 1, 0) != (ssize_t)(sizeof part - 1)) return -1;
    shutdown(fd, SHUT_WR);
    return fd;
}

/* Run http-server-accept under a test handler; returns the thrown value, or NIL
 * when accept returned normally. */
static Value http_test_accept_error(Value server) {
    Handler h;
    h.prev = handler_top;
    h.saved_sp = gc_sp;
    h.saved_gc_disabled = gc_disabled;
    if (setjmp(h.env) != 0) {
        try_restore(&h);
        return exception_value;
    }
    handler_top = &h;
    (void)cljn_http_server_accept(server);
    handler_top = h.prev;
    return NIL;
}

/* ADR-0025 §4: a client that closes mid-request is dropped without an error, and
 * an idle client does not delay a ready one. */
static int test_server_drops_truncated_and_skips_idle_clients(void) {
    Value base = cljn_gc_enter(2);
    Value server = cljn_http_server_open(MK_FIX(0));
    cljn_gc_set(base, server);
    HttpServer *s = (HttpServer *)server;
    int disabled = gc_disabled;
    int idle = http_test_client(server); /* answered below, then left idle */
    CHECK(idle >= 0);
    CHECK(obj_type(cljn_http_server_accept(server)) == T_MAP);
    http_test_answer(server, base, 1);
    int truncated = http_test_truncated_client(server);
    CHECK(truncated >= 0);
    int client = http_test_client(server);
    CHECK(client >= 0);
    CHECK(http_test_accept_error(server) == NIL);
    CHECK(s->conn_fd >= 0);
    http_test_answer(server, base, 1);
    char reply[512];
    CHECK(http_test_recv_response(client, reply, sizeof reply) > 0);
    CHECK(strstr(reply, "HTTP/1.1 200 OK\r\n") == reply);
    CHECK(gc_disabled == disabled);
    close(truncated);
    close(client);
    close(idle);
    cljn_http_server_close(server);
    cljn_gc_leave(base);
    return 0;
}

/* Bound IPv4 address of `server`, in host byte order. */
static uint32_t http_test_bound_address(Value server) {
    struct sockaddr_in addr;
    socklen_t len = sizeof addr;
    memset(&addr, 0, sizeof addr);
    getsockname(((HttpServer *)server)->listen_fd, (struct sockaddr *)&addr, &len);
    return ntohl(addr.sin_addr.s_addr);
}

/* Run http-server-open with `host` under a test handler; returns the thrown value,
 * or NIL after closing the server when the open succeeded. */
static Value http_test_open_host_error(Value host) {
    Handler h;
    h.prev = handler_top;
    h.saved_sp = gc_sp;
    h.saved_gc_disabled = gc_disabled;
    if (setjmp(h.env) != 0) {
        try_restore(&h);
        return exception_value;
    }
    handler_top = &h;
    Value server = cljn_http_server_open_host(MK_FIX(0), host);
    handler_top = h.prev;
    cljn_http_server_close(server);
    return NIL;
}

/* Kind keyword text of the categorized error `err`, or "" when it has none. */
static const char *http_test_error_kind(Value err) {
    if (obj_type(err) != T_MAP) return "";
    Value kind = cljn_map_get(err, cljn_kw("kind", 4));
    return obj_type(kind) == T_KW ? ((Str *)kind)->data : "";
}

/* #645: http-server-open with a host binds that IPv4 address; an invalid or
 * non-string host throws :invalid-host before any socket is created. */
static int test_server_open_host_binds_the_requested_address(void) {
    Value base = cljn_gc_enter(3);
    cljn_gc_set(base, cljn_str_from("0.0.0.0", 7));
    Value any = cljn_http_server_open_host(MK_FIX(0), gc_stack[base]);
    cljn_gc_set(base + 1, any);
    CHECK(http_test_bound_address(any) == INADDR_ANY);
    int client = http_test_client(any);
    CHECK(client >= 0);
    CHECK(obj_type(cljn_http_server_accept(any)) == T_MAP);
    close(client);
    cljn_http_server_close(any);
    cljn_gc_set(base, cljn_str_from("127.0.0.1", 9));
    Value loop = cljn_http_server_open_host(MK_FIX(0), gc_stack[base]);
    CHECK(http_test_bound_address(loop) == INADDR_LOOPBACK);
    cljn_http_server_close(loop);
    static const char *invalid[] = {"", "localhost", "256.0.0.1", "0.0.0.0 ", "::1"};
    for (size_t i = 0; i < sizeof invalid / sizeof invalid[0]; i++) {
        cljn_gc_set(base, cljn_str_from(invalid[i], (long)strlen(invalid[i])));
        cljn_gc_set(base + 2, http_test_open_host_error(gc_stack[base]));
        CHECK(strncmp(http_test_error_kind(gc_stack[base + 2]), "invalid-host", 12) == 0);
    }
    cljn_gc_set(base + 2, http_test_open_host_error(MK_FIX(1)));
    CHECK(strncmp(http_test_error_kind(gc_stack[base + 2]), "invalid-host", 12) == 0);
    cljn_gc_leave(base);
    return 0;
}

/* Run serialize-http-response on `resp` under a test handler; returns the thrown
 * value, or NIL when serializing succeeded. */
static Value http_test_serialize_error(Value resp) {
    Handler h;
    h.prev = handler_top;
    h.saved_sp = gc_sp;
    h.saved_gc_disabled = gc_disabled;
    if (setjmp(h.env) != 0) {
        try_restore(&h);
        return exception_value;
    }
    handler_top = &h;
    (void)cljn_serialize_http_response(resp);
    handler_top = h.prev;
    return NIL;
}

/* True when serializing {:status 200 :headers {name value}} throws `kind`.
 * Runs inside the caller's no-GC region. */
static int http_test_header_throws(Value frame, const char *name, Value value, const char *kind) {
    Value headers = cljn_map_alloc(1);
    cljn_map_set(headers, 0, cljn_kw(name, (long)strlen(name)), value);
    Value resp = http_test_response(frame, 2, 200, headers, NIL);
    Value err = http_test_serialize_error(resp);
    if (obj_type(err) != T_MAP) return 0;
    Value got = cljn_map_get(err, cljn_kw("kind", 4));
    size_t n = strlen(kind);
    return obj_type(got) == T_KW && ((Str *)got)->len == n && memcmp(((Str *)got)->data, kind, n) == 0;
}

/* Vector of `n` strings "c<i>", built inside the caller's no-GC region. */
static Value http_test_cookie_vector(int n) {
    Value v = cljn_vec_empty();
    for (int i = 0; i < n; i++) {
        char text[16];
        int len = snprintf(text, sizeof text, "c%d", i);
        v = cljn_vec_conj(v, cljn_str_from(text, len));
    }
    return v;
}

/* #646: a vector header value emits one `name: value` line per element, in
 * vector order and at the name's lexical position; the size stays exact. */
static int test_http_response_multi_value_headers(void) {
    Value frame = cljn_gc_enter(3);
    gc_disabled++; /* Unrooted values below live in a no-GC region. */
    Value headers = cljn_map_alloc(2);
    cljn_gc_set(frame, headers);
    cljn_map_set(headers, 0, cljn_kw("x-a", 3), cljn_str_from("1", 1));
    Value pair = cljn_vec_conj(cljn_vec_conj(cljn_vec_empty(), cljn_str_from("b=2", 3)), cljn_str_from("a=1", 3));
    cljn_map_set(headers, 1, cljn_kw("set-cookie", 10), pair);
    Value ok = http_test_response(frame, 1, 200, headers, cljn_str_from("x", 1));
    static const char ok_text[] = "HTTP/1.1 200 OK\r\nset-cookie: b=2\r\nset-cookie: a=1\r\nx-a: 1\r\n"
                                  "content-length: 1\r\nconnection: close\r\n\r\nx";
    CHECK(http_test_render(ok, ok_text, sizeof ok_text - 1) == 0);
    /* 40 elements reach past the vector tail into its trie. */
    Value many = cljn_map_alloc(1);
    cljn_map_set(many, 0, cljn_kw("set-cookie", 10), http_test_cookie_vector(40));
    Value resp = http_test_response(frame, 1, 200, many, NIL);
    SB want;
    sb_init(&want);
    sb_str(&want, "HTTP/1.1 200 OK\r\n");
    for (int i = 0; i < 40; i++) {
        char line[32];
        sb_write(&want, line, (size_t)snprintf(line, sizeof line, "set-cookie: c%d\r\n", i));
    }
    sb_str(&want, "content-length: 0\r\nconnection: close\r\n\r\n");
    CHECK(http_test_render(resp, want.p, want.len) == 0);
    free(want.p);
    gc_disabled--;
    cljn_gc_leave(frame);
    return 0;
}

/* #646: an empty vector, a non-string element or an element with CR, LF or NUL
 * throws :invalid-header; a reserved name stays reserved with a vector value. */
static int test_http_response_rejects_invalid_multi_value_headers(void) {
    Value frame = cljn_gc_enter(3);
    gc_disabled++; /* Unrooted values below live in a no-GC region. */
    Value one = cljn_vec_conj(cljn_vec_empty(), cljn_str_from("a=1", 3));
    CHECK(http_test_header_throws(frame, "set-cookie", cljn_vec_empty(), "invalid-header"));
    CHECK(http_test_header_throws(frame, "set-cookie", cljn_vec_conj(one, MK_FIX(1)), "invalid-header"));
    CHECK(http_test_header_throws(frame, "set-cookie", cljn_vec_conj(one, NIL), "invalid-header"));
    static const char *bad[] = {"a\r\nb", "a\nb", "a\rb"};
    for (size_t i = 0; i < sizeof bad / sizeof bad[0]; i++) {
        Value v = cljn_vec_conj(one, cljn_str_from(bad[i], (long)strlen(bad[i])));
        CHECK(http_test_header_throws(frame, "set-cookie", v, "invalid-header"));
    }
    CHECK(http_test_header_throws(frame, "set-cookie", cljn_vec_conj(one, cljn_str_from("a\0b", 3)),
                                  "invalid-header"));
    CHECK(http_test_header_throws(frame, "content-length", one, "reserved-header"));
    CHECK(http_test_header_throws(frame, "transfer-encoding", one, "reserved-header"));
    CHECK(http_test_header_throws(frame, "x-a", cljn_kw("a", 1), "invalid-header"));
    gc_disabled--;
    cljn_gc_leave(frame);
    return 0;
}

/* Clear a stop request left by a test so later server tests can accept: reset
 * the flag and drain the non-blocking self-pipe. */
static void process_test_clear_stop(void) {
    g_http_stop = 0;
    char drain[16];
    while (g_http_stop_pipe[0] >= 0 && read(g_http_stop_pipe[0], drain, sizeof drain) > 0) {
    }
}

/* #647: after process-stop-handler!, SIGTERM and SIGINT set the stop request
 * instead of terminating the process; installing twice is harmless. */
static int test_process_stop_handler_records_signals(void) {
    CHECK(cljn_process_stop_requested() == FALSEV);
    CHECK(cljn_process_stop_handler() == NIL);
    CHECK(cljn_process_stop_handler() == NIL);
    CHECK(cljn_process_stop_requested() == FALSEV);
    CHECK(raise(SIGTERM) == 0);
    CHECK(cljn_process_stop_requested() == TRUEV);
    process_test_clear_stop();
    CHECK(raise(SIGINT) == 0);
    CHECK(cljn_process_stop_requested() == TRUEV);
    process_test_clear_stop();
    CHECK(cljn_process_stop_requested() == FALSEV);
    return 0;
}

/* Text of `(__cljn-str-format-float conversion precision d)` compared with `want`. */
static int float_text_is(const char *conversion, long precision, double d, const char *want) {
    Value frame = cljn_gc_enter(2);
    cljn_gc_set(frame, cljn_str_from(conversion, 1));
    cljn_gc_set(frame + 1, mk_float(d));
    Value text = cljn_str_format_float(gc_stack[frame], MK_FIX(precision), gc_stack[frame + 1]);
    Str *got = (Str *)text;
    int same = got->len == strlen(want) && memcmp(got->data, want, got->len) == 0;
    if (!same) fprintf(stderr, "format %s %.17g: \"%.*s\"\n", conversion, d, (int)got->len, got->data);
    cljn_gc_leave(frame);
    return same;
}

/* #649: %f/%e round half up over the shortest digits, carry across a decade,
 * and do not follow LC_NUMERIC. */
static int test_format_float_rounds_shortest_digits_half_up(void) {
    CHECK(float_text_is("f", 2, 2.675, "2.68"));
    CHECK(float_text_is("f", 2, -1.005, "-1.01"));
    CHECK(float_text_is("f", 0, 0.5, "1"));
    CHECK(float_text_is("f", 2, 999.995, "1000.00"));
    CHECK(float_text_is("f", 3, 1e-10, "0.000"));
    CHECK(float_text_is("f", 1, -0.04, "-0.0"));
    CHECK(float_text_is("f", 20, 0.1 + 0.2, "0.30000000000000004000"));
    CHECK(float_text_is("e", 1, 9.96, "1.0e+01"));
    CHECK(float_text_is("e", 6, 0.0, "0.000000e+00"));
    CHECK(float_text_is("e", 2, 1.5e-300, "1.50e-300"));
    if (setlocale(LC_NUMERIC, "pt_BR.UTF-8")) {
        CHECK(float_text_is("f", 2, 2.675, "2.68"));
        CHECK(float_text_is("e", 3, 12.5, "1.250e+01"));
        setlocale(LC_NUMERIC, "C");
    }
    return 0;
}

/* Collected keywords release their text buffer, like strings and symbols (#223).
 * Measured through glibc's allocator statistics; other libcs skip the check. */
static int test_collected_keywords_release_their_text(void) {
#ifdef __GLIBC__
    cljn_gc_force();
    size_t before = mallinfo2().uordblks;
    for (int i = 0; i < 20000; i++) {
        (void)cljn_kw("keyword-text-that-must-be-released", 34);
    }
    cljn_gc_force();
    size_t after = mallinfo2().uordblks;
    /* 20000 leaked buffers would hold at least 680000 bytes. */
    CHECK(after < before + 65536);
#endif
    return 0;
}

/* Keywords are interned (#478): one object per text, found again without
 * allocating, and dropped from the weak table once collected. */
static int test_keywords_are_interned_weakly(void) {
    Value base = cljn_gc_enter(2);
    Value a = cljn_kw("interned-a", 10);
    cljn_gc_set(base, a);
    CHECK(cljn_kw("interned-a", 10) == a);
    Value text = cljn_str_from("interned-a", 10);
    cljn_gc_set(base + 1, text);
    CHECK(cljn_keyword(text) == a);
    CHECK(cljn_kw("interned-b", 10) != a);
    CHECK(kw_intern_find("interned-b", 10) != 0);
    cljn_gc_force();
    CHECK(kw_intern_find("interned-b", 10) == 0);
    CHECK(kw_intern_find("interned-a", 10) == a);
    CHECK(cljn_equal_raw(a, cljn_kw("interned-a", 10)));
    cljn_gc_leave(base);
    return 0;
}

/* The intern table grows with live keywords and reuses the slots of collected
 * ones, so names that churn through it do not grow it without bound (#478). */
static int test_keyword_table_reuses_collected_slots(void) {
    char name[32];
    gc_disabled++;
    for (int i = 0; i < 3000; i++) {
        int n = snprintf(name, sizeof name, "grow-%d", i);
        (void)cljn_kw(name, n);
    }
    for (int i = 0; i < 3000; i++) {
        int n = snprintf(name, sizeof name, "grow-%d", i);
        CHECK(kw_intern_find(name, (size_t)n) != 0);
    }
    gc_disabled--;
    cljn_gc_force();
    size_t settled = kw_table.cap;
    for (int round = 0; round < 20; round++) {
        gc_disabled++;
        for (int i = 0; i < 3000; i++) {
            int n = snprintf(name, sizeof name, "churn-%d-%d", round, i);
            (void)cljn_kw(name, n);
        }
        gc_disabled--;
        cljn_gc_force();
    }
    CHECK(kw_intern_find("grow-0", 6) == 0);
    CHECK(kw_table.cap <= settled);
    return 0;
}

/* Short text lives inside the object (#479): up to STR_INLINE_MAX bytes need no
 * separate buffer, longer text keeps one, and the sweep reclaims both. */
static int test_short_text_is_stored_inline(void) {
    static char text[STR_INLINE_MAX + 1];
    memset(text, 'x', sizeof text);
    CHECK(STR_INLINE_MAX + sizeof(Str) == 512 && 512 <= SZC_MAX);
    Value base = cljn_gc_enter(5);
    Value fit = cljn_str_from(text, STR_INLINE_MAX);
    cljn_gc_set(base, fit);
    Value big = cljn_str_from(text, STR_INLINE_MAX + 1);
    cljn_gc_set(base + 1, big);
    Value sym = cljn_sym("ns/name", 7);
    cljn_gc_set(base + 2, sym);
    Value kw = cljn_kw("inline-kw", 9);
    cljn_gc_set(base + 3, kw);
    Value empty = cljn_str_from("", 0);
    cljn_gc_set(base + 4, empty);
    CHECK(str_text_inline((Str *)fit));
    CHECK(!str_text_inline((Str *)big));
    CHECK(str_text_inline((Str *)sym));
    CHECK(str_text_inline((Str *)kw));
    CHECK(((Str *)empty)->len == 0);
    cljn_gc_force();
    CHECK(((Str *)fit)->len == STR_INLINE_MAX && memcmp(((Str *)fit)->data, text, STR_INLINE_MAX) == 0);
    CHECK(((Str *)big)->len == STR_INLINE_MAX + 1 && memcmp(((Str *)big)->data, text, STR_INLINE_MAX + 1) == 0);
    CHECK(memcmp(((Str *)sym)->data, "ns/name", 7) == 0);
    cljn_gc_leave(base);
    cljn_gc_force();
    return 0;
}

/* A symbol with metadata is a MetaSym copy (#987): equal to the plain symbol,
 * which keeps no metadata, with its text inline or, past the largest size
 * class, in an owned buffer; both survive a collection with their metadata, and
 * an object recycled after a dead MetaSym is a plain symbol again. */
static int test_symbol_metadata_copies_the_symbol(void) {
    static char text[SZC_MAX];
    memset(text, 'y', sizeof text);
    Value base = cljn_gc_enter(5);
    cljn_gc_set(base, cljn_sym("ns/name", 7));
    cljn_gc_set(base + 1, cljn_kw("m", 1));
    cljn_gc_set(base + 2, sym_with_meta(gc_stack[base], gc_stack[base + 1]));
    cljn_gc_set(base + 3, cljn_sym(text, (long)sizeof text));
    cljn_gc_set(base + 4, sym_with_meta(gc_stack[base + 3], gc_stack[base + 1]));
    Value plain = gc_stack[base], tagged = gc_stack[base + 2], long_tagged = gc_stack[base + 4];
    CHECK(sym_meta_p((Obj *)tagged) && !sym_meta_p((Obj *)plain));
    CHECK(coll_meta(tagged) == gc_stack[base + 1] && coll_meta(plain) == NIL);
    CHECK(cljn_equal_raw(plain, tagged) && tagged != plain);
    CHECK(str_text_inline((Str *)tagged) && !str_text_inline((Str *)long_tagged));
    cljn_gc_force();
    CHECK(coll_meta(long_tagged) == gc_stack[base + 1]);
    CHECK(cljn_equal_raw(gc_stack[base + 3], long_tagged));
    cljn_gc_leave(base);
    cljn_gc_force();
    CHECK(!sym_meta_p((Obj *)cljn_sym("ns/name", 7)));
    return 0;
}

/* A boolean comparator, as `>`: true when the first fixnum is greater. */
static Value greater_comparator(Value self, int64_t argc, Value *argv) {
    (void)self;
    CHECK(argc == 2);
    return FIX(argv[0]) > FIX(argv[1]) ? TRUEV : FALSEV;
}

/* A numeric comparator, as `(fn [a b] (compare b a))`: descending order. */
static Value reverse_comparator(Value self, int64_t argc, Value *argv) {
    (void)self;
    CHECK(argc == 2);
    return MK_FIX(FIX(argv[1]) - FIX(argv[0]));
}

/* Sorted collections built with a comparator (#1103) order, find and update
 * entries through it, and every copy keeps it: assoc, conj, with-meta and
 * dissoc. A boolean comparator follows AFunction.compare. */
static int test_sorted_comparator(void) {
    Value base = cljn_gc_enter(5);
    cljn_gc_set(base, cljn_make_fn((Value)(intptr_t)&greater_comparator, 2, 0));
    cljn_gc_set(base + 1, cljn_make_fn((Value)(intptr_t)&reverse_comparator, 2, 0));
    CHECK(sorted_cmp(NIL, MK_FIX(1), MK_FIX(2)) == -1);
    CHECK(sorted_cmp(gc_stack[base], MK_FIX(3), MK_FIX(2)) == -1);
    CHECK(sorted_cmp(gc_stack[base], MK_FIX(2), MK_FIX(3)) == 1);
    CHECK(sorted_cmp(gc_stack[base], MK_FIX(2), MK_FIX(2)) == 0);
    CHECK(sorted_cmp(gc_stack[base + 1], MK_FIX(9), MK_FIX(4)) == -1);

    cljn_gc_set(base + 2, cljn_sorted_empty_by(MK_FIX(1), gc_stack[base]));
    CHECK(obj_type(gc_stack[base + 2]) == T_SSET && ((Sorted *)gc_stack[base + 2])->cmp == gc_stack[base]);
    for (int64_t i = 1; i <= 5; i++) {
        cljn_gc_set(base + 2, cljn_sorted_set_conj(gc_stack[base + 2], MK_FIX(i)));
    }
    cljn_gc_force();
    CHECK(cljn_sorted_first(gc_stack[base + 2]) == MK_FIX(5));
    CHECK(cljn_sorted_contains(gc_stack[base + 2], MK_FIX(3)) == TRUEV);
    CHECK(((Sorted *)gc_stack[base + 2])->cmp == gc_stack[base]);
    cljn_gc_set(base + 3, coll_with_meta(gc_stack[base + 2], cljn_kw("m", 1)));
    CHECK(((Sorted *)gc_stack[base + 3])->cmp == gc_stack[base]);

    cljn_gc_set(base + 4, cljn_sorted_empty_by(MK_FIX(0), gc_stack[base + 1]));
    cljn_gc_set(base + 4, cljn_sorted_assoc(gc_stack[base + 4], MK_FIX(1), MK_FIX(10)));
    cljn_gc_set(base + 4, cljn_sorted_assoc(gc_stack[base + 4], MK_FIX(7), MK_FIX(70)));
    cljn_gc_set(base + 4, cljn_sorted_assoc(gc_stack[base + 4], MK_FIX(4), MK_FIX(40)));
    CHECK(cljn_sorted_get(gc_stack[base + 4], MK_FIX(7)) == MK_FIX(70));
    cljn_gc_set(base + 4, cljn_sorted_dissoc(gc_stack[base + 4], MK_FIX(7)));
    CHECK(obj_type(gc_stack[base + 4]) == T_SMAP && ((Sorted *)gc_stack[base + 4])->count == 2);
    CHECK(((Sorted *)gc_stack[base + 4])->cmp == gc_stack[base + 1]);
    CHECK(cljn_sorted_get(gc_stack[base + 4], MK_FIX(7)) == NIL);
    CHECK(cljn_sorted_get(gc_stack[base + 4], MK_FIX(4)) == MK_FIX(40));
    /* `.comparator` reads the comparator back (#1132); natural order is NIL. */
    CHECK(cljn_sorted_comparator(gc_stack[base + 4]) == gc_stack[base + 1]);
    CHECK(cljn_sorted_comparator(gc_stack[base + 3]) == gc_stack[base]);
    CHECK(cljn_sorted_comparator(cljn_sorted_map_empty()) == NIL);
    CHECK(cljn_sorted_comparator(MK_FIX(3)) == NIL);
    cljn_gc_leave(base);
    return 0;
}

/* Sets carry metadata (#1101): a flat set becomes a hash set with the same
 * members, a hash or sorted set gets a copy sharing its tree, and conj keeps
 * the metadata of a hash or sorted set. Equality ignores metadata. */
static int test_set_metadata(void) {
    Value base = cljn_gc_enter(6);
    cljn_gc_set(base, cljn_kw("m", 1));
    cljn_gc_set(base + 1, cljn_set_alloc((Value)3));
    for (int64_t i = 1; i <= 3; i++) {
        cljn_set_add(gc_stack[base + 1], MK_FIX(i));
    }
    cljn_gc_set(base + 2, coll_with_meta(gc_stack[base + 1], gc_stack[base]));
    Value flat = gc_stack[base + 1], tagged = gc_stack[base + 2];
    CHECK(obj_type(tagged) == T_HSET && ((HMap *)tagged)->count == 3);
    CHECK(coll_meta(tagged) == gc_stack[base] && coll_meta(flat) == NIL);
    CHECK(cljn_equal_raw(flat, tagged) && cljn_equal_raw(tagged, flat));
    CHECK(cljn_set_contains(tagged, MK_FIX(2)) == TRUEV);
    cljn_gc_set(base + 3, cljn_set_conj(tagged, MK_FIX(4)));
    CHECK(coll_meta(gc_stack[base + 3]) == gc_stack[base]);
    CHECK(coll_with_meta(tagged, gc_stack[base]) == tagged);
    cljn_gc_set(base + 3, coll_with_meta(tagged, NIL));
    CHECK(obj_type(gc_stack[base + 3]) == T_HSET && coll_meta(gc_stack[base + 3]) == NIL);

    cljn_gc_set(base + 4, cljn_sorted_set_conj(cljn_sorted_set_empty(), MK_FIX(5)));
    cljn_gc_set(base + 5, coll_with_meta(gc_stack[base + 4], gc_stack[base]));
    CHECK(obj_type(gc_stack[base + 5]) == T_SSET && coll_meta(gc_stack[base + 5]) == gc_stack[base]);
    CHECK(((Sorted *)gc_stack[base + 5])->root == ((Sorted *)gc_stack[base + 4])->root);
    cljn_gc_set(base + 4, cljn_sorted_set_conj(gc_stack[base + 5], MK_FIX(6)));
    cljn_gc_force();
    CHECK(coll_meta(gc_stack[base + 4]) == gc_stack[base] && ((Sorted *)gc_stack[base + 4])->count == 2);
    cljn_gc_leave(base);
    return 0;
}

/* A list or cons cell with metadata is a MetaCons copy of its first cell (#978):
 * equal to the plain list, which keeps no metadata, sharing its head and tail;
 * the metadata survives a collection through the copy alone. The empty list
 * has no metadata and returns itself. */
static int test_list_metadata_copies_the_first_cell(void) {
    Value base = cljn_gc_enter(3);
    cljn_gc_set(base, cljn_cons(MK_FIX(1), cljn_cons(MK_FIX(2), EMPTY)));
    cljn_gc_set(base + 1, cljn_vec_conj(cljn_vec_empty(), MK_FIX(7)));
    cljn_gc_set(base + 2, cljn_vec_with_meta(gc_stack[base], gc_stack[base + 1]));
    Value plain = gc_stack[base], tagged = gc_stack[base + 2];
    CHECK(obj_type(tagged) == T_CONS && cons_meta_p((Obj *)tagged) && !cons_meta_p((Obj *)plain));
    CHECK(cljn_vec_meta(tagged) == gc_stack[base + 1] && cljn_vec_meta(plain) == NIL);
    CHECK(cljn_equal_raw(plain, tagged) && tagged != plain);
    CHECK(((Cons *)tagged)->head == MK_FIX(1) && ((Cons *)tagged)->tail == ((Cons *)plain)->tail);
    cljn_gc_set(base + 1, NIL);
    cljn_gc_force();
    CHECK(cljn_equal_raw(cljn_first(cljn_vec_meta(tagged)), MK_FIX(7)));
    CHECK(cljn_vec_with_meta(EMPTY, cljn_vec_meta(tagged)) == EMPTY);
    CHECK(cljn_vec_meta(EMPTY) == NIL);
    cljn_gc_leave(base);
    return 0;
}

/* The sweep runs a finalizer only for types that own an external resource (#479):
 * the core's own, and those a module registered (the HTTP server, #1208). */
static int test_sweep_finalizes_only_owning_types(void) {
    static const int owning[] = {T_STR, T_SYM, T_KW, T_WRITER, T_READER, T_BYTES,
                                 T_SBUILDER, T_JAVA};
    static const int leaves[] = {T_CONS, T_FN, T_VEC, T_MAP, T_VNODE, T_FLOAT, T_HMAP, T_REF};
    for (size_t i = 0; i < sizeof owning / sizeof owning[0]; i++) CHECK(gc_type_needs_finalizer(owning[i]));
    for (size_t i = 0; i < sizeof leaves / sizeof leaves[0]; i++) CHECK(!gc_type_needs_finalizer(leaves[i]));
    return 0;
}

/* #1372: a dead string whose text is in line owns nothing outside the heap,
 * so the sweep skips gc_finalize; one with an owned buffer, and any other
 * finalizer type, still needs it, and a leaf type never does. */
static int test_sweep_skips_finalize_for_inline_text(void) {
    static char longtext[STR_INLINE_MAX + 8];
    memset(longtext, 'x', sizeof longtext);
    Value base = cljn_gc_enter(3);
    Value inline_text = cljn_str_from("short", 5);
    cljn_gc_set(base, inline_text);
    Value owned_text = cljn_str_from(longtext, sizeof longtext);
    cljn_gc_set(base + 1, owned_text);
    Value cell = cljn_cons(MK_FIX(1), EMPTY);
    cljn_gc_set(base + 2, cell);
    CHECK(!gc_needs_finalize((Obj *)inline_text));
    CHECK(gc_needs_finalize((Obj *)owned_text));
    CHECK(!gc_needs_finalize((Obj *)cell));
    cljn_gc_leave(base);
    return 0;
}

/* Before any optional module runs, the collector holds no module roots or
 * finalizers (#1208): a program without servers or multimethods registers
 * nothing. Run first. */
static int test_runtime_starts_without_module_registrations(void) {
    CHECK(gc_root_marker_count == 0);
    for (int type = 0; type < T_TYPE_END; type++) CHECK(gc_module_finalizers[type] == NULL);
    CHECK(!gc_type_needs_finalizer(T_HTTP_SERVER));
    return 0;
}

static int counted_root_marks = 0;
/* Root marker of the registry test: counts its calls. */
static void count_root_marks(void) { counted_root_marks++; }

/* A root marker registers once, however often its module asks, and runs on
 * every following collection (#1208). */
static int test_gc_root_markers_register_once_and_run_each_collection(void) {
    int before = gc_root_marker_count;
    gc_register_roots(count_root_marks);
    gc_register_roots(count_root_marks);
    CHECK(gc_root_marker_count == before + 1);
    counted_root_marks = 0;
    cljn_gc_force();
    cljn_gc_force();
    CHECK(counted_root_marks == 2);
    return 0;
}

/* The first multimethod registers the dispatch-table marker, and its dispatch
 * function survives collections as a root (#1208). */
static int test_multimethods_register_their_roots(void) {
    Value base = cljn_gc_enter(1);
    cljn_gc_set(base, cljn_kw("shape", 5));
    cljn_multi_register((Value)9001, gc_stack[base]); /* raw method id */
    cljn_gc_leave(base);
    int registered = 0;
    for (int i = 0; i < gc_root_marker_count; i++) registered |= gc_root_markers[i] == gc_mark_multi;
    CHECK(registered);
    cljn_gc_force();
    Value fn = multi_dispatch_fn(9001);
    CHECK(fn != NIL && obj_type(fn) == T_FN);
    return 0;
}

/* An isa hook that checks its multimethod ID and dispatch value and chooses
 * the oldest dispatch value, the last of the newest-first vector. */
static Value last_key_isa_hook(Value self, int64_t argc, Value *argv) {
    (void)self;
    CHECK(argc == 3);
    CHECK(argv[0] == MK_FIX(9002));
    CHECK(obj_type(argv[1]) == T_KW);
    PVec *keys = (PVec *)argv[2];
    CHECK(obj_type(argv[2]) == T_VEC && keys->count == 2);
    return pv_nth(keys, 1);
}

/* Without an exact or class method, a multimethod call takes the method of
 * the dispatch value the installed isa hook chooses, and none without a hook
 * (#1272). */
static int test_multimethods_without_an_exact_method_ask_the_isa_hook(void) {
    Value base = cljn_gc_enter(3);
    cljn_gc_set(base, cljn_kw("a", 1));
    cljn_gc_set(base + 1, cljn_kw("b", 1));
    cljn_gc_set(base + 2, cljn_kw("zzz", 3));
    Value a_impl = cljn_make_fn((Value)(intptr_t)&last_key_isa_hook, 3, 0);
    cljn_register_method((Value)9002, gc_stack[base], a_impl);
    cljn_register_method((Value)9002, gc_stack[base + 1], cljn_make_fn((Value)(intptr_t)&last_key_isa_hook, 3, 0));
    CHECK(multi_isa_method(9002, gc_stack[base + 2]) == NIL);
    CHECK(cljn_set_multi_isa_hook(cljn_make_fn((Value)(intptr_t)&last_key_isa_hook, 3, 0)) == NIL);
    cljn_gc_force();
    CHECK(multi_isa_method(9002, gc_stack[base + 2]) == cljn_lookup_method((Value)9002, gc_stack[base]));
    multi_isa_hook = 0;
    cljn_gc_leave(base);
    return 0;
}

/* Editing can form a surrogate pair across the deletion boundary, then split
 * it at a UTF-16 index on truncation. Growth adds zero bytes and keeps identity. */
static int test_string_builder_edits_utf16(void) {
    Value base = cljn_gc_enter(2);
    Value sb = cljn_sb_new(MK_FIX(1));
    cljn_gc_set(base, sb);
    Value text = cljn_str_from("\xed\xa0\xbd!\xed\xb8\x80", 7);
    cljn_gc_set(base + 1, text);
    cljn_sb_append(sb, text);
    CHECK(cljn_sb_delete(sb, MK_FIX(1)) == sb);
    StrBuilder *builder = sbuilder_require(sb);
    CHECK(builder->units == 2 && builder->len == 4);
    CHECK(memcmp(builder->buf, "\xf0\x9f\x98\x80", 4) == 0);
    CHECK(cljn_sb_resize(sb, MK_FIX(1)) == NIL);
    CHECK(builder->units == 1 && builder->len == 3);
    CHECK(memcmp(builder->buf, "\xed\xa0\xbd", 3) == 0);
    CHECK(cljn_sb_resize(sb, MK_FIX(5)) == NIL);
    CHECK(builder->units == 5 && builder->len == 7);
    CHECK(memcmp(builder->buf + 3, "\0\0\0\0", 4) == 0);
    CHECK(cljn_sb_resize(sb, MK_FIX(0)) == NIL);
    CHECK(builder->units == 0 && builder->len == 0 && builder->capacity == 10);
    cljn_gc_leave(base);
    return 0;
}

/* java.lang.StringBuilder (#324): UTF-16 length, the JVM capacity rule, a surrogate
 * pair joined across appends, str/toString copies, and buffers freed by the sweep. */
static int test_string_builder_appends_and_grows(void) {
    CHECK(sbuilder_next_capacity(16, 16) == 16);
    CHECK(sbuilder_next_capacity(16, 17) == 34);
    CHECK(sbuilder_next_capacity(16, 100) == 100);
    CHECK(sbuilder_next_capacity(INT64_MAX - 1, INT64_MAX) == INT64_MAX);
    Value base = cljn_gc_enter(3);
    Value sb = cljn_sb_new(MK_FIX(16));
    cljn_gc_set(base, sb);
    Value text = cljn_str_from("0123456789abcdefg", 17);
    cljn_gc_set(base + 1, text);
    CHECK(cljn_sb_append(sb, text) == sb);
    CHECK(cljn_sb_length(sb) == MK_FIX(17) && cljn_sb_capacity(sb) == MK_FIX(34));
    Value high = cljn_str_from("\xed\xa0\xbd", 3);
    cljn_gc_set(base + 1, high);
    cljn_sb_append(sb, high);
    Value low = cljn_str_from("\xed\xb8\x80", 3);
    cljn_gc_set(base + 1, low);
    cljn_sb_append(sb, low);
    CHECK(cljn_sb_length(sb) == MK_FIX(19) && ((StrBuilder *)sb)->len == 21);
    Value copy = cljn_sb_to_string(sb);
    cljn_gc_set(base + 2, copy);
    cljn_gc_force();
    CHECK(memcmp(((Str *)copy)->data, "0123456789abcdefg\xf0\x9f\x98\x80", 21) == 0);
    Value shown = cljn_to_str(sb);
    cljn_gc_set(base + 1, shown);
    CHECK(cljn_equal_raw(shown, copy));
    SB printed;
    sb_init(&printed);
    write_val(&printed, sb, 0);
    CHECK(printed.len == 56 && memcmp(printed.p, "#object[java.lang.StringBuilder \"0123", 37) == 0);
    free(printed.p);
    CHECK(cljn_sbp(sb) == TRUEV && cljn_sbp(copy) == FALSEV);
    /* GC: `copy` stays rooted in base + 2 while the loop below allocates. */
#ifdef __GLIBC__
    cljn_gc_force();
    size_t before = mallinfo2().uordblks;
    for (int i = 0; i < 2000; i++) {
        (void)cljn_sb_append(cljn_sb_new(MK_FIX(0)), copy);
    }
    cljn_gc_force();
    /* 2000 leaked 32-byte buffers would hold at least 64000 bytes. */
    CHECK(mallinfo2().uordblks < before + 16384);
#endif
    cljn_gc_leave(base);
    return 0;
}

static Value rethrowing_handler(Value self, int64_t argc, Value *argv) {
    (void)self;
    CHECK(argc == 1);
    return cljn_throw(cljn_inc(argv[0]));
}

static Value returning_handler(Value self, int64_t argc, Value *argv) {
    (void)self;
    CHECK(argc == 1);
    return argv[0];
}

/* A throwing catch still runs finally before the new exception leaves (#325). */
static int test_throwing_catch_runs_finally(void) {
    Value base = cljn_gc_enter(4);
    cljn_gc_set(base, cljn_make_fn((Value)(intptr_t)&throwing_body, 0, 0));
    cljn_gc_set(base + 1, cljn_make_fn((Value)(intptr_t)&rethrowing_handler, 1, 0));
    cljn_gc_set(base + 2, cljn_make_fn((Value)(intptr_t)&finally_handler, 0, 0));
    cljn_gc_set(base + 3, cljn_make_fn((Value)(intptr_t)&returning_handler, 1, 0));
    Handler outer;
    outer.prev = handler_top;
    outer.saved_sp = gc_sp;
    outer.saved_gc_disabled = gc_disabled;
    finally_calls = 0;
    Value caught = NIL;
    if (setjmp(outer.env) == 0) {
        handler_top = &outer;
        (void)cljn_try(gc_stack[base], gc_stack[base + 1], gc_stack[base + 2]);
        CHECK(0);
    } else {
        try_restore(&outer);
        caught = exception_value;
    }
    CHECK(caught == MK_FIX(42));
    CHECK(finally_calls == 1);
    CHECK(cljn_try(gc_stack[base], gc_stack[base + 3], gc_stack[base + 2]) == MK_FIX(41));
    CHECK(finally_calls == 2);
    CHECK((size_t)gc_sp == outer.saved_sp);
    cljn_gc_leave(base);
    return 0;
}

/* Map metadata (#962) survives collections, assoc past the array-map limit,
 * dissoc back below it, where the map stays a hash map as on the JVM (#1112),
 * and sorted updates, and never affects equality. */
static int test_map_metadata_follows_updates(void) {
    Value base = cljn_gc_enter(3);
    cljn_gc_set(base, cljn_map_alloc(0));
    cljn_gc_set(base + 1, cljn_map_alloc(0));
    cljn_gc_set(base + 2, cljn_kw("m", 1));
    cljn_gc_set(base + 1, cljn_map_assoc(gc_stack[base + 1], gc_stack[base + 2], TRUEV));
    cljn_gc_set(base, cljn_vec_with_meta(gc_stack[base], gc_stack[base + 1]));
    for (int64_t i = 0; i < 12; i++) {
        cljn_gc_set(base, cljn_map_assoc(gc_stack[base], MK_FIX(i), MK_FIX(i)));
        cljn_gc_force();
    }
    CHECK(obj_type(gc_stack[base]) == T_HMAP);
    CHECK(cljn_vec_meta(gc_stack[base]) == gc_stack[base + 1]);
    for (int64_t i = 0; i < 10; i++) {
        cljn_gc_set(base, cljn_map_dissoc(gc_stack[base], MK_FIX(i)));
    }
    cljn_gc_force();
    CHECK(obj_type(gc_stack[base]) == T_HMAP && ((HMap *)gc_stack[base])->count == 2);
    CHECK(cljn_vec_meta(gc_stack[base]) == gc_stack[base + 1]);
    cljn_gc_set(base + 2, cljn_vec_with_meta(gc_stack[base], NIL));
    CHECK(cljn_vec_meta(gc_stack[base + 2]) == NIL);
    CHECK(cljn_equal_raw(gc_stack[base], gc_stack[base + 2]));
    cljn_gc_set(base + 2, cljn_sorted_map_empty());
    cljn_gc_set(base + 2, cljn_vec_with_meta(gc_stack[base + 2], gc_stack[base + 1]));
    cljn_gc_set(base + 2, cljn_sorted_assoc(gc_stack[base + 2], MK_FIX(1), MK_FIX(2)));
    cljn_gc_force();
    CHECK(cljn_vec_meta(gc_stack[base + 2]) == gc_stack[base + 1]);
    cljn_gc_leave(base);
    return 0;
}

/* A not-function hook that throws the value it receives. */
static Value throwing_not_fn_hook(Value self, int64_t argc, Value *argv) {
    (void)self;
    CHECK(argc == 1);
    return cljn_throw(argv[0]);
}

/* cljn_as_fn throws through the installed hook for a non-callable value, and the
 * hook survives a collection as a root (#963). */
static int test_non_function_calls_throw_through_the_hook(void) {
    Value base = cljn_gc_enter(1);
    CHECK(cljn_set_not_fn_hook(cljn_make_fn((Value)(intptr_t)&throwing_not_fn_hook, 1, 0)) == NIL);
    cljn_gc_force();
    for (int64_t n = 7; n <= 8; n++) {
        Handler outer;
        outer.prev = handler_top;
        outer.saved_sp = gc_sp;
        outer.saved_gc_disabled = gc_disabled;
        Value caught = NIL;
        if (setjmp(outer.env) == 0) {
            handler_top = &outer;
            cljn_gc_set(base, MK_FIX(n));
            (void)cljn_as_fn(gc_stack[base]);
            CHECK(0);
        } else {
            try_restore(&outer);
            caught = exception_value;
        }
        CHECK(caught == MK_FIX(n));
        CHECK((size_t)gc_sp == outer.saved_sp);
    }
    not_fn_hook = 0;
    cljn_gc_leave(base);
    return 0;
}

/* A missing-method hook that throws the message prefix it receives. */
static Value throwing_no_method_hook(Value self, int64_t argc, Value *argv) {
    (void)self;
    CHECK(argc == 2);
    CHECK(argv[1] == MK_FIX(5));
    return cljn_throw(argv[0]);
}

/* cljn_no_method passes the message prefix and the receiver to the installed
 * hook, which survives a collection as a root, and the throw restores the
 * shadow stack (#1057). */
static int test_missing_protocol_methods_throw_through_the_hook(void) {
    Value base = cljn_gc_enter(1);
    CHECK(cljn_set_no_method_hook(cljn_make_fn((Value)(intptr_t)&throwing_no_method_hook, 2, 0)) == NIL);
    cljn_gc_force();
    cljn_gc_set(base, cljn_str_from("No implementation", 17));
    Handler outer;
    outer.prev = handler_top;
    outer.saved_sp = gc_sp;
    outer.saved_gc_disabled = gc_disabled;
    Value caught = NIL;
    if (setjmp(outer.env) == 0) {
        handler_top = &outer;
        cljn_no_method(gc_stack[base], MK_FIX(5));
        CHECK(0);
    } else {
        try_restore(&outer);
        caught = exception_value;
    }
    CHECK(caught == gc_stack[base]);
    CHECK((size_t)gc_sp == outer.saved_sp);
    no_method_hook = 0;
    cljn_gc_leave(base);
    return 0;
}

/* A type-error hook that throws the message prefix it receives, checking that
 * the receiver is the fixnum 5. */
static Value throwing_type_error_hook(Value self, int64_t argc, Value *argv) {
    (void)self;
    CHECK(argc == 2);
    CHECK(argv[1] == MK_FIX(5));
    return cljn_throw(argv[0]);
}

/* The exception value `operation` throws for `operand`, with the shadow stack
 * restored. */
static Value thrown_for(Value (*operation)(Value), Value operand) {
    Handler outer;
    outer.prev = handler_top;
    outer.saved_sp = gc_sp;
    outer.saved_gc_disabled = gc_disabled;
    if (setjmp(outer.env) == 0) {
        handler_top = &outer;
        operation(operand);
        return NIL;
    }
    try_restore(&outer);
    CHECK((size_t)gc_sp == outer.saved_sp);
    return exception_value;
}

/* `(nth 5 0)` as a one-argument operation. */
static Value nth_zero(Value coll) {
    return cljn_nth(coll, MK_FIX(0));
}

/* True when `v` is a string with exactly the NUL-terminated bytes `text`. */
static int str_is(Value v, const char *text) {
    const Str *s = (const Str *)v;
    return obj_type(v) == T_STR && s->len == strlen(text) && memcmp(s->data, text, s->len) == 0;
}

/* first, rest and nth of a value that is neither seqable nor indexed throw
 * through the type-error hook with the JVM message prefix, instead of
 * terminating (#1061). */
static int test_seq_coercion_of_a_non_seqable_throws_through_the_hook(void) {
    CHECK(cljn_set_no_method_hook(cljn_make_fn((Value)(intptr_t)&throwing_type_error_hook, 2, 0)) == NIL);
    cljn_gc_force();
    CHECK(str_is(thrown_for(cljn_first, MK_FIX(5)), "Don't know how to create ISeq from: "));
    CHECK(str_is(thrown_for(cljn_rest, MK_FIX(5)), "Don't know how to create ISeq from: "));
    CHECK(str_is(thrown_for(cljn_seq, MK_FIX(5)), "Don't know how to create ISeq from: "));
    CHECK(str_is(thrown_for(nth_zero, MK_FIX(5)), "nth not supported on this type: "));
    no_method_hook = 0;
    return 0;
}

/* apply spreads a string, which is not a cons chain, through seq: its UTF-16
 * units become the pushed argument roots, and nil pushes nothing (#1061). */
static int test_apply_spreads_a_string_through_seq(void) {
    Value base = cljn_gc_enter(1);
    cljn_gc_set(base, cljn_str_from("ab", 2));
    Value s = gc_stack[base];
    int64_t sp = gc_sp;
    cljn_gc_force();
    CHECK((int64_t)cljn_spread_args((Value)1, s) == 3);
    CHECK(gc_sp == sp + 2);
    CHECK(gc_stack[sp] == MK_CHAR('a') && gc_stack[sp + 1] == MK_CHAR('b'));
    cljn_gc_popn(2);
    CHECK((int64_t)cljn_spread_args((Value)0, NIL) == 0 && gc_sp == sp);
    cljn_gc_leave(base);
    return 0;
}

/* A cast hook that throws a vector of the class name and the operand. */
static Value throwing_cast_hook(Value self, int64_t argc, Value *argv) {
    (void)self;
    CHECK(argc == 2);
    Value pair = cljn_vec_empty();
    cljn_gc_push(pair);
    gc_stack[gc_sp - 1] = cljn_conj(gc_stack[gc_sp - 1], argv[0]);
    gc_stack[gc_sp - 1] = cljn_conj(gc_stack[gc_sp - 1], argv[1]);
    return cljn_throw(gc_stack[gc_sp - 1]);
}

/* `(+ 1 kw)` with a keyword operand. */
static Value add_to_one(Value operand) {
    return cljn_add(MK_FIX(1), operand);
}

/* `(< 1 x)` as a one-argument operation. */
static Value less_than_one(Value operand) {
    return cljn_lt(MK_FIX(1), operand);
}

/* A non-number operand of arithmetic and comparison reaches the installed
 * cast hook with the class name java.lang.Number, or for nil the JVM's
 * NullPointerException message, and the operand, instead of terminating
 * (#1062). */
static int test_non_number_operands_throw_through_the_cast_hook(void) {
    Value base = cljn_gc_enter(1);
    CHECK(cljn_set_cast_hook(cljn_make_fn((Value)(intptr_t)&throwing_cast_hook, 2, 0)) == NIL);
    cljn_gc_force();
    cljn_gc_set(base, cljn_kw("k", 1));
    Value thrown = thrown_for(add_to_one, gc_stack[base]);
    CHECK(obj_type(thrown) == T_VEC && ((PVec *)thrown)->count == 2);
    CHECK(str_is(pv_nth((PVec *)thrown, 0), "java.lang.Number"));
    CHECK(pv_nth((PVec *)thrown, 1) == gc_stack[base]);
    thrown = thrown_for(less_than_one, NIL);
    CHECK(obj_type(thrown) == T_VEC && pv_nth((PVec *)thrown, 1) == NIL);
    CHECK(str_is(pv_nth((PVec *)thrown, 0), "Cannot invoke \"Object.getClass()\" because \"x\" is null"));
    cast_hook = 0;
    cljn_gc_leave(base);
    return 0;
}

/* Call target `f` with no arguments through its callable wrapper. */
static Value call_without_args(Value f) {
    Value wrapper = cljn_as_fn(f);
    return ((FnCode)((Fn *)wrapper)->code)(wrapper, 0, &gc_stack[gc_sp]);
}

/* A wrong-arity call to a generated entry named `user/f`, with 3 arguments. */
static Value entry_with_three_args(Value name) {
    (void)name;
    cljn_throw_arity((Value)3, (Value)(intptr_t)"user/f", (Value)6);
    return NIL;
}

/* A wrong-arity call reaches the installed arity hook with the argument count
 * and the target: the called keyword or collection, or the function's name
 * string from a generated entry (#1064). The hook survives a collection. */
static int test_wrong_arity_calls_throw_through_the_arity_hook(void) {
    Value base = cljn_gc_enter(1);
    CHECK(cljn_set_arity_hook(cljn_make_fn((Value)(intptr_t)&throwing_cast_hook, 2, 0)) == NIL);
    cljn_gc_force();
    cljn_gc_set(base, cljn_kw("k", 1));
    Value thrown = thrown_for(call_without_args, gc_stack[base]);
    CHECK(obj_type(thrown) == T_VEC && ((PVec *)thrown)->count == 2);
    CHECK(pv_nth((PVec *)thrown, 0) == MK_FIX(0));
    CHECK(pv_nth((PVec *)thrown, 1) == gc_stack[base]);
    cljn_gc_set(base, cljn_vec_empty());
    thrown = thrown_for(call_without_args, gc_stack[base]);
    CHECK(pv_nth((PVec *)thrown, 1) == gc_stack[base]);
    thrown = thrown_for(entry_with_three_args, NIL);
    CHECK(pv_nth((PVec *)thrown, 0) == MK_FIX(3));
    CHECK(str_is(pv_nth((PVec *)thrown, 1), "user/f"));
    arity_hook = 0;
    cljn_gc_leave(base);
    return 0;
}

/* A flat map of the pairs (1 :a) (1 :b) (2 :c), filled as generated code
 * does. GC: the map is rooted while the keywords are built; the result is
 * not rooted. */
static Value map_with_repeated_key(void) {
    cljn_gc_push(cljn_map_alloc(3));
    cljn_map_set(gc_stack[gc_sp - 1], 0, MK_FIX(1), cljn_kw("a", 1));
    cljn_map_set(gc_stack[gc_sp - 1], 1, MK_FIX(1), cljn_kw("b", 1));
    cljn_map_set(gc_stack[gc_sp - 1], 2, MK_FIX(2), cljn_kw("c", 1));
    Value m = gc_stack[gc_sp - 1];
    cljn_gc_popn(1);
    return m;
}

/* `{1 :a 1 :b 2 :c}` as a literal, ignoring its argument. */
static Value unique_literal_map(Value unused) {
    (void)unused;
    return cljn_map_unique(map_with_repeated_key(), 1);
}

/* A flat set of the members 1 1 2, filled as generated code does. */
static Value set_with_repeated_member(void) {
    Value s = cljn_set_alloc(3);
    cljn_set_push(s, MK_FIX(1));
    cljn_set_push(s, MK_FIX(1));
    cljn_set_push(s, MK_FIX(2));
    return s;
}

/* `#{1 1 2}` as a literal, ignoring its argument. */
static Value unique_literal_set(Value unused) {
    (void)unused;
    return cljn_set_unique(set_with_repeated_member(), 1);
}

/* Construction keeps one entry per run-time key, the last value winning, or
 * for a literal throws IllegalArgumentException `Duplicate key: 1` (#1082). */
static int test_construction_makes_keys_unique(void) {
    Value base = cljn_gc_enter(1);
    cljn_gc_set(base, cljn_map_unique(map_with_repeated_key(), 0));
    Map *m = (Map *)gc_stack[base];
    CHECK(m->n == 2 && m->kv[0] == MK_FIX(1) && m->kv[2] == MK_FIX(2));
    CHECK(m->kv[1] == cljn_kw("b", 1) && m->kv[4] == NIL);
    cljn_gc_set(base, cljn_set_unique(set_with_repeated_member(), 0));
    Vec *s = (Vec *)gc_stack[base];
    CHECK(s->len == 2 && s->items[0] == MK_FIX(1) && s->items[1] == MK_FIX(2));
    Value thrown = thrown_for(unique_literal_map, NIL);
    CHECK(str_is(cljn_to_str(((HostObject *)thrown)->cls), "java.lang.IllegalArgumentException"));
    CHECK(str_is(((HostObject *)thrown)->slots[0], "Duplicate key: 1"));
    thrown = thrown_for(unique_literal_set, NIL);
    CHECK(str_is(((HostObject *)thrown)->slots[0], "Duplicate key: 1"));
    cljn_gc_leave(base);
    return 0;
}

/* True when `v` is the symbol named by NUL-terminated `text`. */
static int sym_is(Value v, const char *text) {
    return obj_type(v) == T_SYM && cljn_equal_raw(v, cljn_sym(text, (long)strlen(text)));
}

/* Native character readers carry the JVM class that cljn_type_key reports:
 * a file reader is a BufferedReader, a string reader a
 * LineNumberingPushbackReader, cljn_reader_class replaces it, and a byte
 * stream keeps the generic key (#1085). */
static int test_readers_report_their_jvm_class(void) {
    Value base = cljn_gc_enter(1);
    cljn_gc_set(base, cljn_reader(cljn_str_from("/dev/null", 9)));
    CHECK(sym_is(cljn_type_key(gc_stack[base]), "java.io.BufferedReader"));
    cljn_close(gc_stack[base]);
    cljn_gc_set(base, cljn_string_reader(cljn_str_from("x", 1)));
    CHECK(sym_is(cljn_type_key(gc_stack[base]), "clojure.lang.LineNumberingPushbackReader"));
    Value cls = cljn_sym("java.io.InputStreamReader", 25);
    CHECK(cljn_reader_class(gc_stack[base], cls) == gc_stack[base]);
    CHECK(cljn_type_key(gc_stack[base]) == cls);
    cljn_gc_force();
    CHECK(sym_is(cljn_type_key(gc_stack[base]), "java.io.InputStreamReader"));
    CHECK(cljn_reader_class(MK_FIX(1), cls) == MK_FIX(1));
    cljn_gc_set(base, cljn_byte_input_stream(cljn_bytes(cljn_str_from("", 0))));
    CHECK(cljn_type_key(gc_stack[base]) == MK_FIX(1099));
    cljn_gc_leave(base);
    return 0;
}

/* `cljn_hasheq` gives the JVM's hasheq of scalars, Murmur3 over UTF-16 text
 * (a supplementary character as two units), the collection steps with int
 * wraparound and an identity hash of 0 for nil (#1074, #1078). The expected
 * values are Clojure 1.12.5's. */
static int test_hasheq_matches_the_jvm(void) {
    Value scalar = MK_FIX(0);
    CHECK(cljn_hasheq(scalar, MK_FIX(1), NIL) == MK_FIX(1392991556));
    CHECK(cljn_hasheq(scalar, MK_FIX(-1), NIL) == MK_FIX(1651860712));
    CHECK(cljn_hasheq(scalar, TRUEV, NIL) == MK_FIX(1231));
    CHECK(cljn_hasheq(scalar, MK_CHAR(0xe9), NIL) == MK_FIX(233));
    CHECK(cljn_hasheq(scalar, cljn_str_from("a", 1), NIL) == MK_FIX(1455541201));
    CHECK(cljn_hasheq(scalar, cljn_str_from("\xf0\x9f\x98\x80", 4), NIL) == MK_FIX(-1934073014));
    CHECK(cljn_hasheq(scalar, cljn_kw("a", 1), NIL) == MK_FIX(-2123407586));
    CHECK(cljn_hasheq(scalar, cljn_kw("b/c", 3), NIL) == MK_FIX(-1763191981));
    CHECK(cljn_hasheq(scalar, cljn_sym("b/c", 3), NIL) == MK_FIX(-122660454));
    CHECK(cljn_hasheq(scalar, cljn_kw("ab", 2), NIL) == MK_FIX(-839573926));
    CHECK(cljn_hasheq(scalar, cljn_kw("abc", 3), NIL) == MK_FIX(-1232035677));
    CHECK(cljn_hasheq(scalar, cljn_kw("n/5", 3), NIL) == MK_FIX(538910858));
    CHECK(cljn_hasheq(scalar, cljn_sym("xy/zw", 5), NIL) == MK_FIX(1873819605));
    CHECK(cljn_hasheq(MK_FIX(1), MK_FIX(2147483647), MK_FIX(1)) == MK_FIX(2147483618));
    CHECK(cljn_hasheq(MK_FIX(2), MK_FIX(2147483647), MK_FIX(1)) == MK_FIX(-2147483647 - 1));
    CHECK(cljn_hasheq(MK_FIX(3), MK_FIX(1), MK_FIX(2)) == MK_FIX(1734656966));
    CHECK(cljn_hasheq(MK_FIX(4), NIL, NIL) == MK_FIX(0));
    Value kw = cljn_kw("x", 1);
    CHECK(cljn_hasheq(MK_FIX(4), kw, NIL) == cljn_hasheq(MK_FIX(4), kw, NIL));
    return 0;
}

/* The HAMT hash of every scalar is the JVM's hasheq (#1112), ASCII and
 * non-ASCII text, cached keyword hashes and floats included, so hash sets and
 * maps iterate in the JVM's order. */
static int test_collection_hash_is_the_jvm_hasheq(void) {
    Value base = cljn_gc_enter(1);
    Value scalar = MK_FIX(0);
    Value fixed[] = {MK_FIX(1), MK_FIX(-7), MK_FIX(0), TRUEV, FALSEV, NIL, MK_CHAR('d'), MK_BYTE(3)};
    for (size_t i = 0; i < sizeof fixed / sizeof fixed[0]; i++) {
        CHECK((int32_t)cljn_hash(fixed[i]) == FIX(cljn_hasheq(scalar, fixed[i], NIL)));
    }
    cljn_gc_set(base, cljn_str_from("Aa", 2));
    CHECK((int32_t)cljn_hash(gc_stack[base]) == -506449132);
    cljn_gc_set(base, cljn_str_from("\xc3\xa9t\xc3\xa9", 5));
    CHECK((int32_t)cljn_hash(gc_stack[base]) == FIX(cljn_hasheq(scalar, gc_stack[base], NIL)));
    cljn_gc_set(base, cljn_kw("n/5", 3));
    CHECK((int32_t)cljn_hash(gc_stack[base]) == FIX(cljn_hasheq(scalar, gc_stack[base], NIL)));
    CHECK(cljn_kw("n/5", 3) == gc_stack[base]);
    cljn_gc_set(base, cljn_sym("c", 1));
    CHECK((int32_t)cljn_hash(gc_stack[base]) == FIX(cljn_hasheq(scalar, gc_stack[base], NIL)));
    cljn_gc_set(base, cljn_double(MK_FIX(2)));
    CHECK((int32_t)cljn_hash(gc_stack[base]) == FIX(cljn_hasheq(scalar, gc_stack[base], NIL)));
    cljn_gc_leave(base);
    return 0;
}

/* The iteration rank of a hash reads its 5-bit chunks from the lowest, as the
 * JVM's trie does: the first chunk decides, the two top bits come last. */
static int test_hamt_order_key_follows_the_trie(void) {
    CHECK(hamt_order_key(0) == 0);
    CHECK(hamt_order_key(1) == 1u << 27);
    CHECK(hamt_order_key(32) == 1u << 22);
    CHECK(hamt_order_key(0x40000000u) == 1);
    CHECK(hamt_order_key(31) > hamt_order_key(31u << 5));
    CHECK(hamt_order_key(2) > hamt_order_key(0xffffffe1u));
    return 0;
}

/* A flat set keeps its members in the JVM's hash order (#1112): conj of 0..7
 * gives #{0 7 1 4 6 3 2 5}, nil precedes "" of the same hash, and a
 * construction-time set is sorted the same way by cljn_set_unique. */
static int test_flat_set_iterates_in_jvm_order(void) {
    Value base = cljn_gc_enter(2);
    cljn_gc_set(base, cljn_set_alloc((Value)0));
    for (int64_t i = 0; i < 8; i++) {
        cljn_gc_set(base, cljn_set_conj(gc_stack[base], MK_FIX(i)));
    }
    static const int64_t order[] = {0, 7, 1, 4, 6, 3, 2, 5};
    Vec *flat = (Vec *)gc_stack[base];
    CHECK(obj_type(gc_stack[base]) == T_SET && flat->len == 8);
    for (int64_t i = 0; i < 8; i++) {
        CHECK(flat->items[i] == MK_FIX(order[i]));
    }
    cljn_gc_set(base + 1, cljn_str_from("", 0)); /* before the set: cljn_set_push fills a young set */
    cljn_gc_set(base, cljn_set_alloc((Value)2));
    cljn_set_push(gc_stack[base], gc_stack[base + 1]);
    cljn_set_push(gc_stack[base], NIL);
    cljn_gc_set(base, cljn_set_unique(gc_stack[base], (Value)0));
    CHECK(((Vec *)gc_stack[base])->items[0] == NIL);
    cljn_gc_set(base, cljn_set_conj(cljn_set_alloc((Value)0), gc_stack[base + 1]));
    cljn_gc_set(base, cljn_set_conj(gc_stack[base], NIL));
    CHECK(((Vec *)gc_stack[base])->items[0] == NIL);
    cljn_gc_leave(base);
    return 0;
}

/* Two type keys whose lookups share a cache set both stay cached, so a loop
 * that alternates them does not resolve each call again (#1316: the slab heap
 * moved the keys of rewrite-clj's reader onto one slot). */
static int test_protocol_cache_keeps_two_keys_of_one_set(void) {
    Value mid = (Value)9102;
    Value first = MK_FIX(5000);
    Value second = 0;
    for (int64_t k = 5001; k < 1000000 && second == 0; k++) {
        if (protocol_cache_slot(mid, MK_FIX(k)) == protocol_cache_slot(mid, first)) {
            second = MK_FIX(k);
        }
    }
    CHECK(second != 0);
    cljn_register_method(mid, first, MK_FIX(1));
    cljn_register_method(mid, second, MK_FIX(2));
    CHECK(cljn_lookup_protocol(mid, first) == MK_FIX(1));
    CHECK(cljn_lookup_protocol(mid, second) == MK_FIX(2));
    size_t slot = protocol_cache_slot(mid, first);
    CHECK(protocol_cache[slot].key == second && protocol_cache[slot + 1].key == first);
    CHECK(cljn_lookup_protocol(mid, first) == MK_FIX(1));
    CHECK(protocol_cache[slot].key == second && protocol_cache[slot + 1].key == first);
    return 0;
}

/* A protocol lookup fills its cache entry with the resolved implementation,
 * fallbacks and "no implementation" included, and registering a method
 * empties the cache, so an `extend` after a lookup is seen (#1106). */
static int test_protocol_lookup_cache(void) {
    Value mid = (Value)9101;
    Value record = cljn_kw("CachedPoint", 11);
    cljn_register_method(mid, MK_FIX(1020), MK_FIX(1));
    CHECK(cljn_lookup_protocol(mid, record) == MK_FIX(1));
    const ProtocolCacheEntry *entry = &protocol_cache[protocol_cache_slot(mid, record)];
    CHECK(entry->method_id == mid && entry->key == record && entry->impl == MK_FIX(1));
    CHECK(cljn_lookup_protocol(mid, MK_FIX(1010)) == NIL);
    entry = &protocol_cache[protocol_cache_slot(mid, MK_FIX(1010))];
    CHECK(entry->key == MK_FIX(1010) && entry->impl == NIL);
    cljn_register_method(mid, record, MK_FIX(2));
    CHECK(protocol_cache[protocol_cache_slot(mid, record)].key == 0);
    CHECK(cljn_lookup_protocol(mid, record) == MK_FIX(2));
    cljn_gc_force();
    CHECK(cljn_lookup_protocol(mid, record) == MK_FIX(2));
    return 0;
}

/* A map entry (#1116) is a two-item vector with type key 1027 that equals
 * the plain vector [k v]; conj returns a plain vector, and protocol lookup for
 * the entry falls back to the vector implementation, then to the entry
 * interfaces' key 1031 (#1356). */
static int test_map_entry_is_a_marked_vector(void) {
    size_t base = gc_sp;
    Value entry = cljn_map_entry(cljn_kw("a", 1), MK_FIX(1));
    cljn_gc_push(entry);
    Value plain = vec_two(cljn_kw("a", 1), MK_FIX(1));
    cljn_gc_push(plain);
    CHECK(cljn_type_key(entry) == MK_FIX(1027) && cljn_type_key(plain) == MK_FIX(1005));
    CHECK(cljn_equal_raw(entry, plain) && cljn_hash(entry) == cljn_hash(plain));
    Value longer = cljn_vec_conj(entry, MK_FIX(2));
    CHECK(cljn_type_key(longer) == MK_FIX(1005));
    Value mid = (Value)9103;
    cljn_register_method(mid, MK_FIX(1005), MK_FIX(7));
    CHECK(cljn_lookup_protocol(mid, cljn_type_key(entry)) == MK_FIX(7));
    cljn_register_method(mid, MK_FIX(1027), MK_FIX(8));
    CHECK(cljn_lookup_protocol(mid, cljn_type_key(entry)) == MK_FIX(8));
    CHECK(cljn_lookup_protocol(mid, cljn_type_key(plain)) == MK_FIX(7));
    /* The entry interfaces come after the vector classes, as on the JVM (#1356). */
    Value ifaces = (Value)9104;
    cljn_register_method(ifaces, MK_FIX(1031), MK_FIX(9));
    CHECK(cljn_lookup_protocol(ifaces, cljn_type_key(entry)) == MK_FIX(9));
    CHECK(cljn_lookup_protocol(ifaces, cljn_type_key(plain)) == NIL);
    cljn_register_method(ifaces, MK_FIX(1005), MK_FIX(10));
    CHECK(cljn_lookup_protocol(ifaces, cljn_type_key(entry)) == MK_FIX(10));
    cljn_gc_popn((int64_t)(gc_sp - base));
    return 0;
}

/* A stack-overflow hook that throws :overflow; the limit must be lowered to
 * the floor while it runs. */
static Value throwing_overflow_hook(Value self, int64_t argc, Value *argv) {
    (void)self;
    (void)argv;
    CHECK(argc == 0);
    CHECK(cljn_stack_limit == stack_guard_floor);
    return cljn_throw(cljn_kw("overflow", 8));
}

/* The throw of a generated prologue that found the stack below its limit. */
static Value overflow_now(Value unused) {
    (void)unused;
    cljn_throw_stack_overflow();
    return NIL;
}

/* The `[stack]` end found by scanning `text` through a pipe, as the guard
 * scans /proc/self/maps. */
static uintptr_t stack_top_of_maps_text(const char *text) {
    int ends[2];
    CHECK(pipe(ends) == 0);
    CHECK(write(ends[1], text, strlen(text)) == (ssize_t)strlen(text));
    close(ends[1]);
    uintptr_t top = stack_guard_scan_maps(ends[0], 0);
    close(ends[0]);
    return top;
}

/* The maps scanner keeps an unfinished line for the next chunk and drops a
 * line longer than its buffer without losing the lines after it (#1100). */
static int test_stack_guard_maps_scan(void) {
    char buffer[STACK_GUARD_MAPS_CHUNK + 1];
    const char *chunk = "1000-2000 r--p 0 0 0 /x\n7ff0-7ff8 rw-p 0 0 0 [stack]\npart";
    memcpy(buffer, chunk, strlen(chunk));
    uintptr_t top = 0;
    CHECK(stack_guard_scan_lines(buffer, strlen(chunk), &top) == 4);
    CHECK(top == 0x7ff8 && memcmp(buffer, "part", 4) == 0);
    static char text[3 * STACK_GUARD_MAPS_CHUNK];
    memset(text, 'p', 2 * STACK_GUARD_MAPS_CHUNK);
    strcpy(text + 2 * STACK_GUARD_MAPS_CHUNK, "\n7ffd0000-7ffe0000 rw-p 0 0 0  [stack]\n");
    CHECK(stack_top_of_maps_text(text) == (uintptr_t)0x7ffe0000ULL);
    CHECK(stack_top_of_maps_text("1000-2000 r--p 0 0 0 /x\n") == 0);
    return 0;
}

/* The stack guard parses the `[stack]` mapping, computes its limit, arms
 * below the current frame, and throws through the hook; the handler that
 * catches the error raises the limit again (#1100). */
static int test_stack_guard(void) {
    CHECK(stack_guard_maps_top("7ffd1c3e1000-7ffd1c402000 rw-p 00000000 00:00 0  [stack]\n")
          == (uintptr_t)0x7ffd1c402000ULL);
    CHECK(stack_guard_maps_top("55d000-56d000 r-xp 00000000 08:01 1  /bin/true\n") == 0);
    CHECK(stack_guard_maps_top("garbage [stack]\n") == 0);
    CHECK(stack_guard_limit_for(0x1000000, 0x800000) == 0x800000 + STACK_GUARD_RESERVE);
    CHECK(stack_guard_limit_for(0x1000000, 2 * STACK_GUARD_RESERVE) == 0);
    CHECK(stack_guard_limit_for(0x1000, 0x800000) == 0);
    CHECK(cljn_set_stack_overflow_hook(cljn_make_fn((Value)(intptr_t)&throwing_overflow_hook, 0, 0)) == NIL);
    /* The frame address, not a local's: sanitizers may move locals off the
     * machine stack. */
    CHECK(cljn_stack_limit < (uintptr_t)__builtin_frame_address(0));
    uintptr_t armed = cljn_stack_limit;
    cljn_gc_force();
    CHECK(thrown_for(overflow_now, NIL) == cljn_kw("overflow", 8));
    CHECK(cljn_stack_limit == armed);
    stack_overflow_hook = 0;
    return 0;
}

/* `(conj x 1)` as a one-argument operation. */
static Value conj_one(Value coll) {
    return cljn_conj(coll, MK_FIX(1));
}

/* The class name or NullPointerException message the cast hook received when
 * `operation` failed on `operand`, which it must also have received. */
static Value cast_detail_for(Value (*operation)(Value), Value operand) {
    Value thrown = thrown_for(operation, operand);
    CHECK(obj_type(thrown) == T_VEC && ((PVec *)thrown)->count == 2);
    CHECK(pv_nth((PVec *)thrown, 1) == operand);
    return pv_nth((PVec *)thrown, 0);
}

/* Wrong receivers of collection, transient and name operations reach the cast
 * hook with the JVM's target class, or for nil its NullPointerException
 * message, and `count` and `symbol` of a fixnum reach the type-error hook,
 * instead of terminating (#1063). */
static int test_wrong_receivers_throw_through_the_hooks(void) {
    CHECK(cljn_set_cast_hook(cljn_make_fn((Value)(intptr_t)&throwing_cast_hook, 2, 0)) == NIL);
    CHECK(cljn_set_no_method_hook(cljn_make_fn((Value)(intptr_t)&throwing_type_error_hook, 2, 0)) == NIL);
    cljn_gc_force();
    CHECK(str_is(cast_detail_for(conj_one, MK_FIX(5)), "clojure.lang.IPersistentCollection"));
    CHECK(str_is(cast_detail_for(cljn_name, MK_FIX(5)), "clojure.lang.Named"));
    CHECK(str_is(cast_detail_for(cljn_persistent_bang, NIL),
                 "Cannot invoke \"clojure.lang.ITransientCollection.persistent()\" because \"coll\" is null"));
    CHECK(str_is(thrown_for(cljn_count, MK_FIX(5)), "count not supported on this type: "));
    CHECK(str_is(thrown_for(cljn_symbol, MK_FIX(5)), "no conversion to symbol"));
    CHECK(cljn_keyword(MK_FIX(5)) == NIL);
    cast_hook = 0;
    no_method_hook = 0;
    return 0;
}

/* A host object built from symbol class `name` and the strings `fields`. */
static Value host_object_from(Value base, const char *name, const char **fields, int n) {
    cljn_gc_set(base, cljn_sym(name, (long)strlen(name)));
    cljn_gc_set(base + 1, cljn_vec_empty());
    for (int i = 0; i < n; i++) {
        Value field = fields[i] ? cljn_str_from(fields[i], (long)strlen(fields[i])) : NIL;
        cljn_gc_set(base + 2, field);
        cljn_gc_set(base + 1, cljn_conj(gc_stack[base + 1], field));
    }
    return cljn_host_object_new(gc_stack[base], gc_stack[base + 1]);
}

/* The text of `v` in print mode `mode` (enum print_mode), compared with
 * `expected`. */
static int printed_as(Value v, int mode, const char *expected) {
    SB b;
    sb_init(&b);
    write_val(&b, v, mode);
    int same = b.len == strlen(expected) && memcmp(b.p, expected, b.len) == 0;
    if (!same) {
        fprintf(stderr, "printed: %.*s\n", (int)b.len, b.p);
    }
    free(b.p);
    return same;
}

/* A reified object's core capability (#1366) is found for its class, under
 * its own ID only, and never for another value; before any program registers
 * an interface capability, the lookup is skipped. The registered "method" is
 * a fixnum, as only its identity is checked. */
static int test_capability_finds_the_method_of_a_reified_class(void) {
    Value base = cljn_gc_enter(4);
    const char *fields[] = {"m"};
    Value host = host_object_from(base, "user$reify__test", fields, 1);
    cljn_gc_set(base + 3, host);
    int off_before = cljn_capability(host, MK_FIX(-5)) == NIL;
    cljn_register_method(CORE_COUNT, cljn_type_key(host), MK_FIX(7));
    int found = cljn_capability(host, MK_FIX(-5)) == MK_FIX(7);
    int other_id = cljn_capability(host, MK_FIX(-6)) == NIL;
    int not_host = cljn_capability(MK_FIX(1), MK_FIX(-5)) == NIL;
    int bad_id = cljn_capability(host, NIL) == NIL;
    cljn_gc_leave(base);
    CHECK(off_before && found && other_id && not_host && bad_id);
    return 0;
}

/* str at the top level never reaches the print-method hook (#931): a record or
 * host object is formatted natively there, so a print-method calling str on its
 * own value cannot recurse; other modes and nested values still use the hook.
 * print_hooked only tests the installed hook, so a placeholder string stands in
 * for the function and is cleared before any collection. */
static int test_top_level_str_skips_the_print_hook(void) {
    Value base = cljn_gc_enter(4);
    const char *fields[] = {"x"};
    Value host = host_object_from(base, "java.util.UUID", fields, 1);
    cljn_gc_set(base + 3, host);
    print_hook = cljn_str_from("hook", 4);
    int str_skips = !print_hooked(host, PRINT_STR);
    int readable_hooks = print_hooked(host, PRINT_READABLE);
    int raw_hooks = print_hooked(host, PRINT_RAW);
    int plain_values_skip = !print_hooked(MK_FIX(1), PRINT_READABLE);
    print_hook = 0;
    cljn_gc_leave(base);
    CHECK(str_skips && readable_hooks && raw_hooks && plain_values_skip);
    return 0;
}

/* Text of `v` under `str` equals `want`. Allocates; `v` stays reachable from
 * the caller's frame. */
static int str_text_is(Value v, const char *want) {
    return cljn_equal_raw(cljn_to_str(v), cljn_str_from(want, strlen(want)));
}

/* `compare` of text returns `compareTo`'s value (#1243): the first unequal
 * UTF-16 units, else the length difference; names by namespace, then name;
 * chars by code point. */
static int test_compare_of_text_returns_the_compare_to_value(void) {
    CHECK(cmp_text("a", 1, "c", 1) == -2);
    CHECK(cmp_text("abc", 3, "ab", 2) == 1);
    CHECK(cmp_text("ab", 2, "abcd", 4) == -2);
    CHECK(cmp_text("\xC3\xA9", 2, "e", 1) == 132);
    CHECK(cmp_text("", 0, "xyz", 3) == -3);
    CHECK(cmp_text("same", 4, "same", 4) == 0);
    /* U+FFFF follows U+1F600 in UTF-16 units, though not in UTF-8 bytes. */
    CHECK(cmp_text("\xEF\xBF\xBF", 3, "\xF0\x9F\x98\x80", 4) == 0xFFFF - 0xD83D);
    CHECK(cmp_text("\xF0\x9F\x98\x80", 4, "\xF0\x9F\x98\x81", 4) == -1);
    CHECK(cmp_text("a\xF0\x9F\x98\x80", 5, "a", 1) == 2);
    /* `Str.data` is mutable, so the texts live in arrays, not literals. */
    char plain_text[] = "a", x_text[] = "x/a", z_text[] = "z/a";
    char n_text[] = "n/a", dotted_text[] = "x.y/a";
    Str plain = {.len = 1, .data = plain_text};
    Str ns_x = {.len = 3, .data = x_text};
    Str ns_z = {.len = 3, .data = z_text};
    Str ns_n = {.len = 3, .data = n_text};
    Str dotted = {.len = 5, .data = dotted_text};
    CHECK(cmp_named(&ns_x, &ns_z) == -2);
    CHECK(cmp_named(&ns_n, &plain) == 1);
    CHECK(cmp_named(&plain, &ns_n) == -1);
    CHECK(cmp_named(&ns_x, &dotted) == -2); /* namespace "x" before "x.y" */
    CHECK(FIX(cljn_compare(MK_CHAR('a'), MK_CHAR('c'))) == -2);
    CHECK(FIX(cljn_compare(MK_CHAR('z'), MK_CHAR('a'))) == 25);
    Value base = cljn_gc_enter(2);
    cljn_gc_set(base, cljn_kw("a", 1));
    cljn_gc_set(base + 1, cljn_kw("c", 1));
    CHECK(FIX(cljn_compare(gc_stack[base], gc_stack[base + 1])) == -2);
    cljn_gc_leave(base);
    return 0;
}

/* Boxed Longs (ADR-0026, #887): normalization at the fixnum edges, equality,
 * hash, order, printing, class key and predicates, across a collection. */
static int test_boxed_longs_normalize_compare_and_print(void) {
    Value base = cljn_gc_enter(5);
    Value above = num_long(FIXNUM_MAX + (int64_t)1);
    cljn_gc_set(base + 3, above);
    Value lowest = num_long(INT64_MIN);
    cljn_gc_set(base + 4, lowest);
    CHECK(num_long(FIXNUM_MAX) == MK_FIX(FIXNUM_MAX));
    CHECK(num_long(FIXNUM_MIN) == MK_FIX(FIXNUM_MIN));
    CHECK(obj_type(above) == T_LONG && obj_type(lowest) == T_LONG);
    CHECK(num_int64(above) == FIXNUM_MAX + (int64_t)1 && num_int64(lowest) == INT64_MIN);
    gc_collect();
    Value again = num_long(FIXNUM_MAX + (int64_t)1);
    CHECK(again != above && cljn_equal_raw(above, again));
    CHECK(cljn_hash(above) == cljn_hash(again));
    CHECK(!cljn_equal_raw(above, lowest) && !cljn_equal_raw(above, MK_FIX(FIXNUM_MAX)));
    CHECK(FIX(cljn_compare(lowest, MK_FIX(FIXNUM_MIN))) == -1);
    CHECK(FIX(cljn_compare(above, MK_FIX(FIXNUM_MAX))) == 1);
    CHECK(FIX(cljn_compare(above, again)) == 0);
    CHECK(cljn_type_key(above) == MK_FIX(1000));
    CHECK(cljn_intp(lowest) == TRUEV && cljn_floatp(lowest) == FALSEV);
    CHECK(str_text_is(lowest, "-9223372036854775808"));
    CHECK(str_text_is(num_long(INT64_MAX), "9223372036854775807"));
    CHECK(cljn_equal_raw(cljn_long_from_halves(MK_FIX(INT32_MIN), MK_FIX(0)), lowest));
    CHECK(cljn_long_from_halves(MK_FIX(-1), MK_FIX(0xFFFFFFFF)) == MK_FIX(-1));
    cljn_gc_leave(base);
    return 0;
}

/* Checked Long arithmetic (ADR-0026, #889): the fixnum edge continues into
 * boxes, quot/mod handle INT64_MIN by -1, and comparisons read boxes exactly. */
static int test_boxed_long_arithmetic_crosses_the_fixnum_edge(void) {
    Value base = cljn_gc_enter(5);
    Value above = cljn_add(MK_FIX(FIXNUM_MAX), MK_FIX(1));
    cljn_gc_set(base + 3, above);
    Value lowest = num_long(INT64_MIN);
    cljn_gc_set(base + 4, lowest);
    CHECK(obj_type(above) == T_LONG && num_int64(above) == FIXNUM_MAX + (int64_t)1);
    CHECK(cljn_sub(above, MK_FIX(1)) == MK_FIX(FIXNUM_MAX));
    CHECK(cljn_dec(cljn_inc(MK_FIX(FIXNUM_MAX))) == MK_FIX(FIXNUM_MAX));
    CHECK(num_int64(cljn_mul(MK_FIX(FIXNUM_MIN), MK_FIX(2))) == INT64_MIN);
    CHECK(num_int64(cljn_quot(lowest, MK_FIX(-1))) == INT64_MIN);
    CHECK(cljn_mod(lowest, MK_FIX(-1)) == MK_FIX(0));
    CHECK(cljn_mod(lowest, MK_FIX(7)) == MK_FIX(6));
    CHECK(cljn_lt(lowest, MK_FIX(FIXNUM_MIN)) == TRUEV && cljn_gt(above, MK_FIX(FIXNUM_MAX)) == TRUEV);
    CHECK(cljn_le(above, above) == TRUEV && cljn_ge(lowest, above) == FALSEV);
    CHECK(cljn_max2(lowest, MK_FIX(1)) == MK_FIX(1) && cljn_min2(above, MK_FIX(1)) == MK_FIX(1));
    CHECK(num_to_double(lowest, "test") == -9223372036854775808.0);
    cljn_gc_leave(base);
    return 0;
}

/* ADR-0027 limb algorithms (#909): carry and borrow across limbs, products
 * whose partial sums reach 2^64 - 1, single-limb division and parsing. */
static int test_bigint_limb_algorithms_carry_borrow_and_multiply(void) {
    uint32_t ones[2] = {0xFFFFFFFFu, 0xFFFFFFFFu};
    uint32_t one[1] = {1};
    uint32_t sum[3];
    CHECK(big_add_mag(sum, one, 1, ones, 2) == 3 && sum[0] == 0 && sum[1] == 0 && sum[2] == 1);
    uint32_t diff[3];
    CHECK(big_trim(diff, big_sub_mag(diff, sum, 3, one, 1)) == 2);
    CHECK(diff[0] == 0xFFFFFFFFu && diff[1] == 0xFFFFFFFFu);
    CHECK(big_cmp_mag(diff, 2, ones, 2) == 0 && big_cmp_mag(one, 1, ones, 2) == -1);
    uint32_t product[4];
    CHECK(big_mul_mag(product, ones, 2, ones, 2) == 4);
    /* (2^64 - 1)^2 = 2^128 - 2^65 + 1 */
    CHECK(product[0] == 1 && product[1] == 0 && product[2] == 0xFFFFFFFEu && product[3] == 0xFFFFFFFFu);
    CHECK(big_mul_mag(product, ones, 2, one, 0) == 2 && big_trim(product, 2) == 0);
    uint32_t m[2] = {0, 1}; /* 2^32 */
    CHECK(big_div_small(m, 2, 10) == 6 && m[0] == 429496729u && m[1] == 0);
    CHECK(big_mul_add_small(m, 1, 10, 6) == 1 && m[0] == 0); /* 2^32 again: carry 1 */
    int sign = 0;
    size_t len = 0;
    uint32_t *hex = big_parse_mag("-ffffffffffffffffffffffff", 25, 16, &sign, &len);
    CHECK(hex != NULL && sign == -1 && big_trim(hex, len) == 3);
    CHECK(hex[0] == 0xFFFFFFFFu && hex[1] == 0xFFFFFFFFu && hex[2] == 0xFFFFFFFFu);
    free(hex);
    CHECK(big_parse_mag("+", 1, 10, &sign, &len) == NULL);
    CHECK(big_parse_mag("12a", 3, 10, &sign, &len) == NULL);
    CHECK(big_parse_mag("Zz", 2, 36, &sign, &len) != NULL);
    return 0;
}

/* The BigInt of decimal `text` and `flavor`; NIL for malformed text. GC: the
 * argument string is read before the only allocation. */
static Value bigint_of(const char *text, int java) {
    Value s = cljn_str_from(text, (long)strlen(text));
    return cljn_bigint_parse(s, MK_FIX(10), java ? TRUEV : FALSEV);
}

/* ADR-0027 values (#909): normalized zero, the Long range edge, equality,
 * hashing and ordering with Longs, printing and mixed arithmetic. */
static int test_bigint_values_compare_hash_print_and_survive_gc(void) {
    Value base = cljn_gc_enter(6);
    Value two64 = bigint_of("18446744073709551616", 0);
    cljn_gc_set(base + 3, two64);
    Value five = bigint_of("5", 1);
    cljn_gc_set(base + 4, five);
    Value lowest = bigint_of("-9223372036854775808", 0);
    cljn_gc_set(base + 5, lowest);
    cljn_gc_force();
    CHECK(obj_type(two64) == T_BIGINT && ((BigInt *)two64)->len == 3 && ((BigInt *)two64)->sign == 1);
    BigInt *zero = (BigInt *)bigint_of("-0", 0);
    CHECK(zero->sign == 0 && zero->len == 0);
    CHECK(bigint_of("1.5", 0) == NIL && bigint_of("", 0) == NIL);
    int64_t n = 0;
    CHECK(int_as_int64(lowest, &n) && n == INT64_MIN);
    CHECK(!int_as_int64(bigint_of("9223372036854775808", 0), &n) && !int_as_int64(two64, &n));
    CHECK(cljn_equal_raw(five, MK_FIX(5)) && cljn_equal_raw(MK_FIX(5), five));
    CHECK(!cljn_equal_raw(two64, MK_FIX(5)) && cljn_equal_raw(lowest, num_long(INT64_MIN)));
    CHECK(cljn_hash(five) == cljn_hash(MK_FIX(5)) && cljn_hash(lowest) == cljn_hash(num_long(INT64_MIN)));
    CHECK(cljn_hash(two64) == cljn_hash(bigint_of("18446744073709551616", 1)));
    CHECK(compare_raw(lowest, MK_FIX(0)) < 0 && compare_raw(two64, num_long(INT64_MAX)) > 0);
    CHECK(strcmp(int_print_text(two64, 1), "18446744073709551616N") == 0);
    CHECK(strcmp(int_print_text(lowest, 0), "-9223372036854775808") == 0);
    CHECK(strcmp(int_print_text(five, 1), "5") == 0 && strcmp(int_print_text(MK_FIX(-7), 1), "-7") == 0);
    Value sum = cljn_add(five, MK_FIX(1));
    CHECK(obj_type(sum) == T_BIGINT && ((BigInt *)sum)->flavor == BIG_CLOJURE && cljn_equal_raw(sum, MK_FIX(6)));
    BigInt *gone = (BigInt *)cljn_sub(two64, two64);
    CHECK(gone->sign == 0 && gone->len == 0);
    CHECK(strcmp(int_print_text(cljn_mul(lowest, lowest), 1), "85070591730234615865843651857942052864N") == 0);
    CHECK(cljn_type_key(two64) == MK_FIX(1021) && cljn_type_key(five) == MK_FIX(1022));
    cljn_gc_leave(base);
    return 0;
}

/* The decimal text of BigInt or Long `v`, freshly printed. */
static int int_text_is(Value v, const char *text) {
    return strcmp(int_print_text(v, 0), text) == 0;
}

/* ADR-0027 division (#910): algorithm D with a quotient limb that needs the
 * add-back step and one whose estimate is corrected twice, single-limb
 * divisors, and floored `mod` signs. */
static int test_bigint_division_corrects_estimates_and_floors_mod(void) {
    Value base = cljn_gc_enter(5);
    Value u = bigint_of("170141183420855150474555134919112130560", 0); /* 0x7fffffff8 << 92 */
    cljn_gc_set(base + 3, u);
    Value v = bigint_of("39614081257132168796771975169", 0); /* 2^95 + 1 */
    cljn_gc_set(base + 4, v);
    CHECK(int_text_is(cljn_quot(u, v), "4294967294"));
    CHECK(int_text_is(cljn_mod(u, v), "39614081257132168792477007874"));
    u = bigint_of("170141183460469231731687303715884105728", 0); /* 2^127 */
    cljn_gc_set(base + 3, u);
    v = bigint_of("9223372036854775809", 0); /* 2^63 + 1 */
    cljn_gc_set(base + 4, v);
    CHECK(int_text_is(cljn_quot(u, v), "18446744073709551614") && int_text_is(cljn_mod(u, v), "2"));
    CHECK(int_text_is(cljn_quot(u, MK_FIX(3)), "56713727820156410577229101238628035242"));
    CHECK(int_text_is(cljn_mod(cljn_sub(MK_FIX(0), u), MK_FIX(10)), "2"));
    CHECK(int_text_is(cljn_mod(MK_FIX(-5), u), "170141183460469231731687303715884105723"));
    CHECK(int_text_is(cljn_quot(MK_FIX(5), u), "0") && obj_type(cljn_quot(MK_FIX(5), u)) == T_BIGINT);
    Value lowest = num_long(INT64_MIN);
    cljn_gc_set(base + 3, lowest); /* GC: rooted across the next allocation */
    CHECK(int_text_is(cljn_quot(lowest, bigint_of("-1", 0)), "9223372036854775808"));
    uint32_t in[2] = {0x80000001u, 0x7FFFFFFFu};
    uint32_t out[2];
    CHECK(big_shift_left(out, in, 2, 1) == 0 && out[0] == 2 && out[1] == 0xFFFFFFFFu);
    uint32_t back[3] = {2, 0xFFFFFFFFu, 0};
    big_shift_right(out, back, 2, 1);
    CHECK(out[0] == 0x80000001u && out[1] == 0x7FFFFFFFu);
    CHECK(big_floor_shift32(-1) == -1 && big_floor_shift32(-((int64_t)1 << 32)) == -1);
    CHECK(big_floor_shift32(((int64_t)1 << 32) + 5) == 1);
    cljn_gc_leave(base);
    return 0;
}

/* ADR-0027 text (#910): every radix, Long and BigInt inputs, sign, zero and
 * the radix fallback to 10. */
static int test_integer_text_in_every_radix(void) {
    Value base = cljn_gc_enter(4);
    Value two64 = bigint_of("18446744073709551616", 1);
    cljn_gc_set(base + 3, two64);
    CHECK(str_text_is(cljn_integer_to_string(two64, MK_FIX(2)), "1" "0000000000000000000000000000000000000000000000000000000000000000"));
    CHECK(str_text_is(cljn_integer_to_string(two64, MK_FIX(7)), "45012021522523134134602"));
    CHECK(str_text_is(cljn_integer_to_string(two64, MK_FIX(36)), "3w5e11264sgsg"));
    CHECK(str_text_is(cljn_integer_to_string(MK_FIX(-255), MK_FIX(16)), "-ff"));
    CHECK(str_text_is(cljn_integer_to_string(MK_FIX(0), MK_FIX(2)), "0"));
    CHECK(str_text_is(cljn_integer_to_string(MK_FIX(255), MK_FIX(99)), "255"));
    CHECK(str_text_is(cljn_integer_to_string(num_long(INT64_MIN), MK_FIX(24)), "-acd772jnc9l0l8"));
    unsigned digits = 0;
    CHECK(big_radix_chunk(10, &digits) == 1000000000u && digits == 9);
    CHECK(big_radix_chunk(2, &digits) == 0x80000000u && digits == 31);
    CHECK(big_radix_chunk(24, &digits) == 191102976u && digits == 6);
    cljn_gc_leave(base);
    return 0;
}

/* The thrown value of `long` on `v`, or NIL when it returns. */
static Value long_cast_error(Value v) {
    Handler h;
    h.prev = handler_top;
    h.saved_sp = gc_sp;
    h.saved_gc_disabled = gc_disabled;
    if (setjmp(h.env) != 0) {
        try_restore(&h);
        return exception_value;
    }
    handler_top = &h;
    (void)cljn_long(v);
    handler_top = h.prev;
    return NIL;
}

/* ADR-0027 conversions (#911): BigInt to double with ties to even, a sticky
 * bit below the window, the 2^1024 overflow edge; `long` with its range
 * exception; the shortest digits of doubles. */
static int test_bigint_conversions_round_and_range_check(void) {
    Value base = cljn_gc_enter(5);
    CHECK(int_to_double(bigint_of("9007199254740993", 0)) == 9007199254740992.0); /* tie to even */
    CHECK(int_to_double(bigint_of("9007199254740995", 0)) == 9007199254740996.0);
    /* 2^80 + 2^27 + 1: a tie broken upward only by the lowest (sticky) bit */
    CHECK(int_to_double(bigint_of("1208925819614629308923905", 0)) == 1208925819614629443141632.0);
    CHECK(int_to_double(bigint_of("1208925819614629308923904", 0)) == 1208925819614629174706176.0);
    CHECK(int_to_double(bigint_of("-36028797018963971", 0)) == -36028797018963968.0);
    Value top = cljn_mul(bigint_of("4294967296", 0), MK_FIX((intptr_t)1 << 32));
    cljn_gc_set(base + 3, top);
    CHECK(int_to_double(top) == 18446744073709551616.0 && int_to_double(MK_FIX(-3)) == -3.0);
    Value huge = bigint_of("1", 0);
    for (int i = 0; i < 32; i++) { /* 2^1024 */
        huge = cljn_mul(huge, MK_FIX((intptr_t)1 << 32));
        cljn_gc_set(base + 3, huge);
    }
    double inf = int_to_double(huge);
    CHECK(inf > 1.7976931348623157e308 && inf == inf * 2.0);
    Value below = cljn_sub(huge, MK_FIX(1)); /* rounds up to 2^1024 too */
    cljn_gc_set(base + 4, below);
    CHECK(int_to_double(below) == inf && -int_to_double(cljn_sub(MK_FIX(0), below)) == inf);
    CHECK(num_int64(int_to_long(bigint_of("-9223372036854775808", 0))) == INT64_MIN);
    CHECK(long_cast_error(bigint_of("5", 0)) == NIL);
    Value error = long_cast_error(bigint_of("9223372036854775808", 0));
    CHECK(error != NIL && str_text_is(((HostObject *)error)->slots[0], "Value out of range for long: 9223372036854775808"));
    char text[DOUBLE_E_TEXT];
    CHECK(double_shortest_e(0.1, text) == 2 && strcmp(text, "1.0e-01") == 0);
    CHECK(double_shortest_e(1.7976931348623157e308, text) == 17);
    CHECK(double_shortest_e(5e-324, text) == 2 && strcmp(text, "4.9e-324") == 0);
    char digits[330];
    CHECK(double_integer_digits(123.456e5, digits) == 8 && memcmp(digits, "12345600", 8) == 0);
    CHECK(double_integer_digits(0.5, digits) == 0 && double_integer_digits(1e308, digits) == 309);
    cljn_gc_leave(base);
    return 0;
}

/* ADR-0027 arithmetic (#911): `+' -' *'` promote only on Long overflow, and
 * the double integer part. */
static int test_promoting_arithmetic_and_double_integers(void) {
    Value base = cljn_gc_enter(4);
    Value max = num_long(INT64_MAX);
    cljn_gc_set(base + 3, max);
    CHECK(cljn_promoting_arith(MK_FIX(0), MK_FIX(1), MK_FIX(2)) == MK_FIX(3));
    CHECK(int_text_is(cljn_promoting_arith(MK_FIX(0), max, MK_FIX(1)), "9223372036854775808"));
    CHECK(int_text_is(cljn_promoting_arith(MK_FIX(1), num_long(INT64_MIN), MK_FIX(1)), "-9223372036854775809"));
    CHECK(int_text_is(cljn_promoting_arith(MK_FIX(2), max, max), "85070591730234615847396907784232501249"));
    CHECK(cljn_promoting_arith(MK_FIX(2), MK_FIX(2), MK_BYTE(3)) == MK_FIX(6));
    Value product = cljn_promoting_arith(MK_FIX(2), MK_FIX(2), cljn_float_from_bits((Value)0x4008000000000000)); /* 3.0 */
    CHECK(obj_type(product) == T_FLOAT && ((Float *)product)->d == 6.0);
    int64_t r = 0;
    CHECK(!long_op_overflows(PROMOTE_SUB, 5, 7, &r) && r == -2 && long_op_overflows(PROMOTE_MUL, INT64_MIN, -1, &r));
    Value whole = cljn_double_to_integer(cljn_float_from_bits((Value)0xc3e0000000000000), TRUEV); /* -2^63, shortest digits -9.223372036854776e18 */
    CHECK(((BigInt *)whole)->flavor == BIG_JAVA && int_text_is(whole, "-9223372036854776000"));
    CHECK(cljn_double_to_integer(cljn_float_from_bits((Value)0x7ff8000000000000), FALSEV) == NIL); /* NaN */
    CHECK(int_text_is(cljn_double_to_integer(cljn_float_from_bits((Value)0x8000000000000000), FALSEV), "0")); /* -0.0 */
    cljn_gc_leave(base);
    return 0;
}

/* The double of `cljn_math(op, x, y)` over double operands. */
static double math_of(int op, double x, double y) {
    Value base = cljn_gc_enter(4);
    Value a = mk_float(x);
    cljn_gc_set(base + 2, a);
    Value b = mk_float(y);
    cljn_gc_set(base + 3, b);
    Value r = cljn_math(MK_FIX(op), a, b);
    cljn_gc_leave(base);
    return ((Float *)r)->d;
}

static int test_math_statics_follow_java_special_cases(void) {
    CHECK(math_of(MATH_POW, 2.0, 10.0) == 1024.0 && math_of(MATH_POW, 0.0, -1.0) == INFINITY);
    CHECK(math_of(MATH_LOG, 0.0, 0) == -INFINITY && isnan(math_of(MATH_LOG, -1.0, 0)));
    CHECK(math_of(MATH_FLOOR, -0.5, 0) == -1.0 && signbit(math_of(MATH_CEIL, -0.5, 0)));
    CHECK(math_of(MATH_RINT, 2.5, 0) == 2.0 && math_of(MATH_ABS, -0.0, 0) == 0.0 && !signbit(math_of(MATH_ABS, -0.0, 0)));
    CHECK(!signbit(math_of(MATH_MAX, -0.0, 0.0)) && signbit(math_of(MATH_MIN, 0.0, -0.0)));
    CHECK(isnan(math_of(MATH_MAX, 1.0, NAN)) && isnan(math_of(MATH_MIN, NAN, 1.0)));
    CHECK(signbit(math_of(MATH_SIGNUM, -0.0, 0)) && math_of(MATH_SIGNUM, -2.5, 0) == -1.0);
    CHECK(math_of(MATH_SCALB, 1.5, 4.0) == 24.0 && math_of(MATH_SCALB, 1.0, 1e9) == INFINITY);
    CHECK(cljn_math(MK_FIX(MATH_GET_EXPONENT), MK_FIX(1024), MK_FIX(0)) == MK_FIX(10));
    CHECK(java_get_exponent(NAN) == 1024 && java_get_exponent(0.0) == -1023);
    CHECK(java_round(-2.5) == -2 && java_round(0.49999999999999994) == 0 && java_round(NAN) == 0);
    CHECK(java_round(1e20) == INT64_MAX && java_round(-1e20) == INT64_MIN);
    for (int i = 0; i < 100; i++) {
        double r = java_random();
        CHECK(r >= 0.0 && r < 1.0);
    }
    int64_t before = java_nano_time();
    CHECK(before > 0 && java_nano_time() >= before);
    CHECK(IS_FIX(cljn_process_control(MK_FIX(PROC_NANO_TIME), MK_FIX(0), NIL)));
    /* 2026-01-01T00:00:00Z: a calendar clock reads later than this. */
    CHECK(FIX(cljn_process_control(MK_FIX(PROC_CURRENT_TIME_MILLIS), MK_FIX(0), NIL)) >
          INT64_C(1767225600000));
    return 0;
}

/* The thrown value of `/` on `a` and `b`, or NIL when it returns. */
static Value divide_error(Value a, Value b) {
    Handler h;
    h.prev = handler_top;
    h.saved_sp = gc_sp;
    h.saved_gc_disabled = gc_disabled;
    if (setjmp(h.env) != 0) {
        try_restore(&h);
        return exception_value;
    }
    handler_top = &h;
    (void)cljn_div(a, b);
    handler_top = h.prev;
    return NIL;
}

/* ADR-0027 Ratio (#912): reduction, whole quotients, signs, comparison,
 * equality, hashing, text, the parts, GC tracing of both edges, the DECIMAL64
 * double value and its half-even rounding. */
static int test_ratio_reduces_compares_and_rounds_like_the_jvm(void) {
    Value base = cljn_gc_enter(6);
    Value half = cljn_div(MK_FIX(2), MK_FIX(-4));
    cljn_gc_set(base + 3, half);
    CHECK(obj_type(half) == T_RATIO && strcmp(rat_print_text(half, 1), "-1/2") == 0);
    CHECK(((BigInt *)((Ratio *)half)->num)->flavor == BIG_JAVA && cljn_ratio_part(half, MK_FIX(1)) == ((Ratio *)half)->den);
    CHECK(cljn_ratio_part(MK_FIX(3), MK_FIX(0)) == NIL);
    CHECK(cljn_div(MK_FIX(6), MK_FIX(3)) == MK_FIX(2) && cljn_div(MK_FIX(0), MK_FIX(7)) == MK_FIX(0));
    CHECK(int_text_is(cljn_div(num_long(INT64_MIN), MK_FIX(-1)), "9223372036854775808"));
    Value third = cljn_div(MK_FIX(1), MK_FIX(3));
    cljn_gc_set(base + 4, third);
    cljn_gc_force();
    CHECK(strcmp(rat_print_text(cljn_add(half, third), 0), "-1/6") == 0);
    Value whole = cljn_mul(half, MK_FIX(-2));
    CHECK(obj_type(whole) == T_BIGINT && ((BigInt *)whole)->flavor == BIG_CLOJURE && int_text_is(whole, "1"));
    CHECK(rat_compare(half, third) < 0 && rat_compare(third, MK_FIX(0)) > 0 && rat_compare(third, third) == 0);
    Value again = cljn_div(MK_FIX(-3), MK_FIX(6));
    cljn_gc_set(base + 5, again);
    CHECK(rat_equal(half, again) && cljn_hash(half) == cljn_hash(again) && !rat_equal(half, third));
    CHECK(!cljn_equal_raw(cljn_div(MK_FIX(1), MK_FIX(2)), cljn_float_from_bits((Value)0x3fe0000000000000)));
    CHECK(divide_error(half, MK_FIX(0)) != NIL && divide_error(MK_FIX(1), MK_FIX(0)) != NIL);
    CHECK(rat_to_double(cljn_div(MK_FIX(2), MK_FIX(3))) == 0.6666666666666667);
    CHECK(rat_to_double(third) == 0.3333333333333333 && rat_to_double(half) == -0.5);
    CHECK(cljn_type_key(third) == MK_FIX(1023));
    char tie[] = "12345678901234565"; /* a tie rounds to the even digit */
    CHECK(rat_round_digits(tie, 17, 0) == 0 && memcmp(tie, "1234567890123456", 16) == 0);
    char odd[] = "12345678901234575";
    CHECK(rat_round_digits(odd, 17, 0) == 0 && memcmp(odd, "1234567890123458", 16) == 0);
    char sticky[] = "123456789012345650";
    CHECK(rat_round_digits(sticky, 18, 1) == 0 && memcmp(sticky, "1234567890123457", 16) == 0);
    char nines[] = "99999999999999995";
    CHECK(rat_round_digits(nines, 17, 0) == 1 && memcmp(nines, "1000000000000000", 16) == 0);
    cljn_gc_leave(base);
    return 0;
}

/* The value `new BigDecimal(text)` throws, or NIL when `text` parses. */
static Value bigdec_parse_error(const char *text) {
    Handler h;
    h.prev = handler_top;
    h.saved_sp = gc_sp;
    h.saved_gc_disabled = gc_disabled;
    if (setjmp(h.env) != 0) {
        try_restore(&h);
        return exception_value;
    }
    handler_top = &h;
    (void)dec_from_text(text, strlen(text));
    handler_top = h.prev;
    return NIL;
}
/* Whether exact `v` prints as `expected` (pr when `suffix`, else str). */
static int dec_text_is(Value v, int suffix, const char *expected) {
    return strcmp(exact_print_text(v, suffix), expected) == 0;
}
/* Whether `d` spells `expected` as Double.toString does. */
static int double_text_is(double d, const char *expected) {
    char text[DEC_DOUBLE_TEXT];
    dec_double_text(d, text);
    return strcmp(text, expected) == 0;
}
/* The rooted BigDecimal of `text` in shadow-stack slot `slot`. */
static Value rooted_bigdec(Value slot, const char *text) {
    Value d = dec_from_text(text, strlen(text));
    cljn_gc_set(slot, d);
    return d;
}

/* Zero testing preserves numeric categories without allocating. */
static int test_numeric_zero_predicate(void) {
    CHECK(cljn_zerop(MK_FIX(0)) == TRUEV);
    CHECK(cljn_zerop(MK_FIX(-1)) == FALSEV);
    CHECK(cljn_zerop(MK_BYTE(0)) == TRUEV);
    CHECK(cljn_zerop(MK_BYTE(1)) == FALSEV);
    CHECK(cljn_zerop(num_long(INT64_MIN)) == FALSEV);
    CHECK(cljn_zerop(mk_float(-0.0)) == TRUEV);
    CHECK(cljn_zerop(mk_float(NAN)) == FALSEV);
    CHECK(cljn_zerop(NIL) == FALSEV);
    CHECK(cljn_zerop(FALSEV) == FALSEV);
    Value base = cljn_gc_enter(2);
    CHECK(cljn_zerop(rooted_bigdec(base, "0.000")) == TRUEV);
    CHECK(cljn_zerop(rooted_bigdec(base + 1, "1E-1000")) == FALSEV);
    cljn_gc_leave(base);
    return 0;
}

static int lazy_test_calls;

/* Return a vector from a thunk to exercise normalization at realization. */
static Value lazy_test_body(Value self, int64_t argc, Value *argv) {
    (void)self;
    (void)argc;
    (void)argv;
    lazy_test_calls++;
    return cljn_vec_conj(cljn_vec_empty(), MK_FIX(7));
}

/* Direct lazy construction delays, normalizes and caches the original thunk. */
static int test_lazy_constructor(void) {
    Value base = cljn_gc_enter(2);
    lazy_test_calls = 0;
    Value body = cljn_make_fn((Value)(intptr_t)&lazy_test_body, 0, 0);
    cljn_gc_set(base, body);
    Value lazy = cljn_lazy_seq(body);
    cljn_gc_set(base + 1, lazy);
    CHECK(lazy_test_calls == 0);
    Value realized = cljn_seq(lazy);
    CHECK(cljn_first(realized) == MK_FIX(7));
    CHECK(cljn_seq(lazy) == realized);
    CHECK(lazy_test_calls == 1);
    Value other = cljn_lazy_seq(body);
    Value cls = cljn_host_object_class(lazy);
    CHECK(cls == cljn_host_object_class(other));
    cljn_gc_set(base + 1, NIL);
    cljn_gc_force();
    CHECK(cljn_host_object_class(cljn_lazy_seq(body)) == cls);
    cljn_gc_leave(base);
    return 0;
}

static int filter_test_calls;

/* Predicate used by the direct filter constructor test. */
static Value filter_test_pred(Value self, int64_t argc, Value *argv) {
    (void)self;
    (void)argc;
    filter_test_calls++;
    return b2v(FIX(argv[0]) % 2 == 0);
}

/* A filter cursor realizes only through the first match, retaining its tail. */
static int test_lazy_filter_cursor(void) {
    Value base = cljn_gc_enter(3);
    filter_test_calls = 0;
    Value pred = cljn_make_fn((Value)(intptr_t)&filter_test_pred, 1, 0);
    cljn_gc_set(base, pred);
    Value list = EMPTY;
    for (int i = 4; i > 0; i--) {
        list = cljn_cons(MK_FIX(i), list);
        cljn_gc_set(base + 1, list);
    }
    Value lazy = cljn_lazy_filter(pred, list);
    cljn_gc_set(base + 2, lazy);
    CHECK(filter_test_calls == 0);
    CHECK(cljn_first(lazy) == MK_FIX(2));
    CHECK(filter_test_calls == 2);
    CHECK(cljn_first(lazy) == MK_FIX(2) && filter_test_calls == 2);
    CHECK(cljn_first(cljn_rest(lazy)) == MK_FIX(4));
    CHECK(filter_test_calls == 4);
    CHECK(cljn_seq(cljn_lazy_filter(NIL, EMPTY)) == NIL);
    cljn_gc_leave(base);
    return 0;
}

/* Sum and count the items of seq `v`, walking it to the end. */
static int64_t range_test_walk(Value v, int64_t *count) {
    int64_t sum = 0;
    *count = 0;
    for (v = cljn_seq(v); v != NIL; v = cljn_seq(cljn_rest(v))) {
        sum += FIX(cljn_first(v));
        (*count)++;
    }
    return sum;
}

/* A native fixnum range (#1515) stays pending until read, realizes 32 cells a
 * chunk, honors negative steps and the fixnum limit, and leaves other numbers
 * to the compiled core. */
static int test_lazy_range_chunks(void) {
    Value base = cljn_gc_enter(2);
    int64_t n = 0;
    Value lazy = cljn_lazy_range(MK_FIX(0), MK_FIX(100), MK_FIX(1));
    cljn_gc_set(base, lazy);
    CHECK(((HostObject *)lazy)->slots[0] == MK_FIX(0)); /* nothing realized yet */
    CHECK(cljn_first(lazy) == MK_FIX(0));
    Value chunk = cljn_seq(lazy);
    for (int i = 0; i < 31; i++) chunk = ((Cons *)chunk)->tail;
    CHECK(obj_type(chunk) == T_CONS && host_lazy_p(((Cons *)chunk)->tail));
    CHECK(range_test_walk(lazy, &n) == 4950 && n == 100);
    cljn_gc_set(base + 1, cljn_lazy_range(MK_FIX(10), MK_FIX(-55), MK_FIX(-3)));
    CHECK(range_test_walk(gc_stack[base + 1], &n) == 10 * 22 - 3 * 231 && n == 22);
    intptr_t top = FIX(MK_FIX(INTPTR_MAX >> 1));
    cljn_gc_set(base + 1, cljn_lazy_range(MK_FIX(top - 2), MK_FIX(top), MK_FIX(5)));
    CHECK(range_test_walk(gc_stack[base + 1], &n) == top - 2 && n == 1);
    CHECK(cljn_lazy_range(MK_FIX(0), cljn_double(MK_FIX(2)), MK_FIX(1)) == NIL);
    cljn_gc_leave(base);
    return 0;
}

/* Native seq conversion retains concrete lists and roots materialized cells. */
static int test_seq_conversion(void) {
    Value base = cljn_gc_enter(2);
    Value list = cljn_cons(MK_FIX(7), EMPTY);
    cljn_gc_set(base, list);
    CHECK(cljn_seq(NIL) == NIL);
    CHECK(cljn_seq(EMPTY) == NIL);
    CHECK(cljn_seq(list) == list);
    Value vector = cljn_vec_empty();
    cljn_gc_set(base + 1, vector);
    vector = cljn_vec_conj(vector, MK_FIX(1));
    cljn_gc_set(base + 1, vector);
    vector = cljn_vec_conj(vector, MK_FIX(2));
    cljn_gc_set(base + 1, vector);
    Value result = cljn_seq(vector);
    cljn_gc_set(base + 1, result);
    CHECK(cljn_first(result) == MK_FIX(1));
    CHECK(cljn_first(cljn_rest(result)) == MK_FIX(2));
    cljn_gc_leave(base);
    return 0;
}

/* ADR-0027 BigDecimal (#914): parsing and its JVM errors, BIG_JAVA parts and
 * GC tracing, the scale rules of + - * and exact /, comparison, equality,
 * hashing, BigDecimal.toString text, the integer part and Double.toString. */
static int test_bigdec_scales_compares_and_prints_like_the_jvm(void) {
    Value base = cljn_gc_enter(9);
    Value a = rooted_bigdec(base + 3, "1.50");
    Value b = rooted_bigdec(base + 4, "-2.5E+3");
    cljn_gc_force();
    CHECK(obj_type(a) == T_BIGDEC && ((BigDec *)a)->scale == 2 && cljn_type_key(a) == MK_FIX(1024));
    CHECK(((BigInt *)((BigDec *)a)->unscaled)->flavor == BIG_JAVA && ((BigDec *)b)->scale == -2);
    CHECK(dec_text_is(a, 1, "1.50M") && dec_text_is(b, 0, "-2.5E+3"));
    CHECK(dec_text_is(cljn_add(a, MK_FIX(1)), 0, "2.50") && dec_text_is(cljn_mul(a, a), 0, "2.2500"));
    CHECK(dec_text_is(cljn_add(a, b), 0, "-2498.50") && dec_text_is(cljn_sub(b, b), 0, "0E+2"));
    CHECK(dec_text_is(cljn_div(MK_FIX(1), rooted_bigdec(base + 5, "8")), 0, "0.125"));
    CHECK(dec_text_is(cljn_div(rooted_bigdec(base + 5, "12.0"), rooted_bigdec(base + 6, "0.04")), 0, "3.0E+2"));
    CHECK(divide_error(a, MK_FIX(7)) != NIL && divide_error(a, rooted_bigdec(base + 5, "0.00")) != NIL);
    Value one = rooted_bigdec(base + 5, "1.000");
    Value same = rooted_bigdec(base + 6, "1");
    CHECK(exact_compare(one, MK_FIX(1)) == 0 && !cljn_equal_raw(one, MK_FIX(1)) && cljn_equal_raw(one, same));
    CHECK(cljn_hash(one) == cljn_hash(same) && exact_compare(a, b) > 0 && exact_to_double(a) == 1.5);
    Value tiny = rooted_bigdec(base + 7, "1E-1000");
    CHECK(exact_compare(tiny, rooted_bigdec(base + 8, "1E-999")) < 0 && exact_compare(b, tiny) < 0);
    CHECK(int_text_is(cljn_bigdec_integer(b), "-2500") && int_text_is(cljn_bigdec_integer(a), "1"));
    CHECK(int_text_is(cljn_bigdec_integer(tiny), "0") && cljn_bigdec_integer(MK_FIX(1)) == NIL);
    CHECK(bigdec_parse_error("-0.000") == NIL && bigdec_parse_error("1.2.3") != NIL);
    CHECK(cljn_host_object_slot(bigdec_parse_error(""), MK_FIX(0)) == NIL);
    CHECK(cljn_host_object_slot(bigdec_parse_error("1e5x"), MK_FIX(0)) != NIL);
    CHECK(double_text_is(1e10, "1.0E10") && double_text_is(123456.0, "123456.0"));
    CHECK(double_text_is(0.001, "0.001") && double_text_is(1e-4, "1.0E-4") && double_text_is(-2.5e-7, "-2.5E-7"));
    cljn_gc_leave(base);
    return 0;
}

/* #1201: BigDecimal hashes are the JVM `(hash x)`, the hashCode of the value
 * with trailing zeros stripped, so `=` decimals hash alike and maps agree. */
static int test_bigdec_hash_is_the_jvm_hasheq(void) {
    static const struct {
        const char *text;
        int32_t hash;
    } cases[] = {
        {"1.5", 466}, {"2.50", 776}, {"100", 29}, {"-2.5E+3", -777}, {"0.000", 0},
        {"-1.5", -464}, {"12345678901234567890.5", 1337890915},
        {"-98765432109876543210987654321", 1957984474}, {"1E-1000", 1031},
    };
    Value base = cljn_gc_enter(4);
    for (size_t i = 0; i < sizeof cases / sizeof cases[0]; i++) {
        CHECK((int32_t)cljn_hash(rooted_bigdec(base + 3, cases[i].text)) == cases[i].hash);
    }
    cljn_gc_leave(base);
    return 0;
}

/* #1231: a record is a map; conj of an entry or a map keeps its type. */
static int test_records_are_maps_for_map_p_and_conj(void) {
    Value base = cljn_gc_enter(8);
    cljn_gc_set(base + 3, cljn_kw("x", 1));
    cljn_gc_set(base + 4, cljn_map_alloc(0));
    cljn_gc_set(base + 4, cljn_map_assoc(gc_stack[base + 4], gc_stack[base + 3], MK_FIX(1)));
    cljn_gc_set(base + 5, cljn_kw("P", 1));
    Value record = cljn_make_record(gc_stack[base + 5], gc_stack[base + 4]);
    cljn_gc_set(base + 5, record);
    CHECK(cljn_mapp(record) == TRUEV && cljn_mapp(gc_stack[base + 4]) == TRUEV);
    CHECK(cljn_mapp(MK_FIX(1)) == FALSEV);
    cljn_gc_set(base + 3, cljn_kw("z", 1));
    cljn_gc_set(base + 6, cljn_vec_empty());
    cljn_gc_set(base + 6, cljn_vec_conj(gc_stack[base + 6], gc_stack[base + 3]));
    cljn_gc_set(base + 6, cljn_vec_conj(gc_stack[base + 6], MK_FIX(3)));
    cljn_gc_set(base + 7, cljn_conj(gc_stack[base + 5], gc_stack[base + 6]));
    cljn_gc_force();
    Value added = gc_stack[base + 7];
    CHECK(obj_type(added) == T_RECORD && FIX(cljn_count(added)) == 2);
    CHECK(FIX(cljn_get(added, gc_stack[base + 3])) == 3 && FIX(cljn_count(gc_stack[base + 5])) == 1);
    Value merged = cljn_conj(gc_stack[base + 5], added);
    CHECK(obj_type(merged) == T_RECORD && FIX(cljn_count(merged)) == 2);
    cljn_gc_leave(base);
    return 0;
}

/* Host objects (#325): slots survive collection; class, type key and the
 * Throwable and StackTraceElement print forms. */
static int test_host_objects_keep_slots_and_print(void) {
    Value base = cljn_gc_enter(6);
    const char *inner_fields[] = {"inner"};
    Value inner = host_object_from(base, "java.lang.IllegalStateException", inner_fields, 1);
    cljn_gc_set(base + 3, inner);
    const char *outer_fields[] = {"outer"};
    Value outer = host_object_from(base, "java.lang.RuntimeException", outer_fields, 1);
    GC_WRITE(outer, ((HostObject *)outer)->slots[1], inner);
    cljn_gc_set(base + 4, outer);
    const char *frame_fields[] = {"io.Foo", "run", NULL};
    Value frame = host_object_from(base, "java.lang.StackTraceElement", frame_fields, 3);
    cljn_gc_set(base + 5, frame);
    cljn_gc_force();
    Value message = cljn_host_object_slot(inner, MK_FIX(0));
    CHECK(obj_type(message) == T_STR && memcmp(((Str *)message)->data, "inner", 5) == 0);
    CHECK(cljn_host_object_slot(inner, MK_FIX(3)) == NIL);
    CHECK(cljn_host_object_slot(outer, MK_FIX(1)) == inner);
    CHECK(cljn_host_object_class(MK_FIX(1)) == NIL && cljn_host_object_class(message) == NIL);
    CHECK(cljn_type_key(outer) == ((HostObject *)outer)->cls);
    CHECK(printed_as(outer, 1, "java.lang.RuntimeException: outer"));
    CHECK(printed_as(outer, 0,
                     "#error {:cause inner, :via [{:type java.lang.RuntimeException, :message outer} "
                     "{:type java.lang.IllegalStateException, :message inner}], :trace []}"));
    CHECK(printed_as(frame, 1, "io.Foo.run(Unknown Source)"));
    CHECK(printed_as(frame, 0, "[io.Foo run nil nil]"));
    cljn_gc_leave(base);
    cljn_gc_force();
    return 0;
}

/* A deftype instance (#1387) keeps more fields than HOST_SLOTS in its own
 * slots: each is read and written by index, and a value that only the last
 * slot holds survives a full collection and, written after the instance aged,
 * a minor one. */
static int test_host_objects_hold_every_field_in_a_slot(void) {
    Value base = cljn_gc_enter(4);
    const char *fields[] = {"a", "b", "c", "d", "e", "f", "g"};
    Value wide = host_object_from(base, "user.Wide", fields, 7);
    cljn_gc_set(base + 3, wide);
    CHECK(host_slot_count((HostObject *)wide) == 7);
    gc_disabled++;
    Value only = cljn_cons(MK_FIX(42), EMPTY);
    CHECK(cljn_host_object_set(wide, MK_FIX(6), only) == only);
    gc_disabled--;
    cljn_gc_force();
    Value f = cljn_host_object_slot(wide, MK_FIX(5));
    CHECK(obj_type(f) == T_STR && memcmp(((Str *)f)->data, "f", 1) == 0);
    CHECK(cljn_host_object_slot(wide, MK_FIX(6)) == only);
    CHECK(heap_alloc_bit(heap_slab_of((Obj *)only), heap_granule_of((Obj *)only)));
    gc_disabled++;
    Value young = cljn_cons(MK_FIX(7), EMPTY);
    cljn_host_object_set(wide, MK_FIX(6), young);
    gc_disabled--;
    gc_collect();
    CHECK(heap_alloc_bit(heap_slab_of((Obj *)young), heap_granule_of((Obj *)young)));
    CHECK(FIX(cljn_first(cljn_host_object_slot(wide, MK_FIX(6)))) == 7);
    const char *small[] = {"x"};
    CHECK(host_slot_count((HostObject *)host_object_from(base, "user.Small", small, 1)) == HOST_SLOTS);
    cljn_gc_leave(base);
    cljn_gc_force();
    return 0;
}

/* Readable printing (#350): strings quoted with JVM escapes and characters by
 * name under PRINT_READABLE; raw under PRINT_RAW; under PRINT_STR raw at the top
 * level and readable for collection elements, nil included. */
static int test_print_modes_quote_strings_and_name_chars(void) {
    Value base = cljn_gc_enter(2);
    cljn_gc_set(base, cljn_str_from("a\"b\\\n\t\r\f\b\xc3\xbc", 11));
    CHECK(printed_as(gc_stack[base], PRINT_READABLE, "\"a\\\"b\\\\\\n\\t\\r\\f\\b\xc3\xbc\""));
    CHECK(printed_as(gc_stack[base], PRINT_RAW, "a\"b\\\n\t\r\f\b\xc3\xbc"));
    CHECK(printed_as(MK_CHAR('\n'), PRINT_READABLE, "\\newline"));
    CHECK(printed_as(MK_CHAR(' '), PRINT_READABLE, "\\space"));
    CHECK(printed_as(MK_CHAR(0xFC), PRINT_READABLE, "\\\xc3\xbc"));
    CHECK(printed_as(MK_CHAR('x'), PRINT_STR, "x") && printed_as(NIL, PRINT_STR, ""));
    cljn_gc_set(base + 1, cljn_vec_empty());
    cljn_gc_set(base + 1, cljn_conj(gc_stack[base + 1], gc_stack[base]));
    cljn_gc_set(base + 1, cljn_conj(gc_stack[base + 1], NIL));
    cljn_gc_set(base + 1, cljn_conj(gc_stack[base + 1], MK_CHAR('c')));
    CHECK(printed_as(gc_stack[base + 1], PRINT_STR,
                     "[\"a\\\"b\\\\\\n\\t\\r\\f\\b\xc3\xbc\" nil \\c]"));
    CHECK(printed_as(gc_stack[base + 1], PRINT_RAW, "[a\"b\\\n\t\r\f\b\xc3\xbc nil c]"));
    cljn_gc_leave(base);
    return 0;
}

/* Infinite repeat (#415): first is the value, rest is the sequence itself and it
 * is a seq; other host objects are not repeats. */
static int test_infinite_repeat_is_its_own_rest(void) {
    Value base = cljn_gc_enter(4);
    const char *fields[] = {"x"};
    Value r = host_object_from(base, "clojure.lang.Repeat", fields, 1);
    cljn_gc_set(base + 3, r);
    cljn_gc_force();
    CHECK(host_repeat_p(r) && !host_repeat_p(MK_FIX(1)));
    CHECK(cljn_first(r) == ((HostObject *)r)->slots[0]);
    CHECK(cljn_rest(r) == r && cljn_rest(cljn_rest(r)) == r);
    CHECK(cljn_seqp(r) == TRUEV && cljn_emptyp(r) == FALSEV);
    Value other = host_object_from(base, "clojure.lang.Repeatx", fields, 1);
    CHECK(!host_repeat_p(other) && cljn_seqp(other) == FALSEV);
    cljn_gc_leave(base);
    return 0;
}

/* Class hierarchy (#417): isa? over class names follows the generated parent
 * table transitively, every name descends from java.lang.Object, and the class
 * code separates array, hash and sorted maps and names the byte streams. */
static int test_class_hierarchy_isa_and_codes(void) {
    const char *array_map = "clojure.lang.PersistentArrayMap";
    CHECK(class_isa_text(array_map, strlen(array_map), "clojure.lang.APersistentMap", 27));
    CHECK(class_isa_text(array_map, strlen(array_map), "clojure.lang.Counted", 20));
    CHECK(class_isa_text(array_map, strlen(array_map), "java.util.Map", 13));
    CHECK(!class_isa_text(array_map, strlen(array_map), "clojure.lang.IPersistentVector", 30));
    CHECK(class_isa_text("clojure.lang.ISeq", 17, "java.lang.Object", 16));
    CHECK(!class_isa_text("clojure.lang.ISeq", 17, "clojure.lang.ISe", 16));
    CHECK(class_isa_text("java.lang.Long", 14, "java.lang.Number", 16));
    Value base = cljn_gc_enter(3);
    Value map = cljn_map_alloc(0);
    cljn_gc_set(base, map);
    CHECK(cljn_class_code(map) == MK_FIX(1006));
    for (int64_t i = 0; i < 9; i++) {
        map = cljn_map_assoc(map, MK_FIX(i), MK_FIX(i));
        cljn_gc_set(base, map);
    }
    CHECK(cljn_class_code(map) == MK_FIX(CLASS_CODE_HASH_MAP));
    CHECK(cljn_class_code(cljn_sorted_map_empty()) == MK_FIX(CLASS_CODE_TREE_MAP));
    CHECK(cljn_class_code(MK_FIX(1)) == MK_FIX(1000) && cljn_class_code(NIL) == MK_FIX(1010));
    Value child = cljn_sym("clojure.lang.PersistentVector", 29);
    cljn_gc_set(base + 1, child);
    Value ancestor = cljn_sym("java.util.List", 14);
    cljn_gc_set(base + 2, ancestor);
    CHECK(cljn_class_isa(child, ancestor) == TRUEV && cljn_class_isa(ancestor, child) == FALSEV);
    CHECK(cljn_class_isa(MK_FIX(1), ancestor) == FALSEV);
    /* java.io views (#413): byte streams report their classes. */
    const char *pushback = "java.io.PushbackInputStream";
    CHECK(class_isa_text(pushback, strlen(pushback), "java.io.InputStream", 19));
    CHECK(class_isa_text(pushback, strlen(pushback), "java.lang.AutoCloseable", 23));
    Value in = cljn_byte_input_stream(bytes_alloc(0));
    cljn_gc_set(base + 1, in);
    CHECK(cljn_class_code(in) == MK_FIX(CLASS_CODE_BYTES_INPUT));
    CHECK(cljn_class_code(cljn_byte_output_stream()) == MK_FIX(CLASS_CODE_BYTES_OUTPUT));
    CHECK(cljn_class_code(cljn_string_writer()) == MK_FIX(CLASS_CODE_STRING_WRITER));
    CHECK(class_isa_text("java.io.StringWriter", 20, "java.io.Closeable", 17));
    /* Characters report java.lang.Character, a Comparable (#1094); their
     * protocol dispatch key stays the default one. */
    CHECK(cljn_class_code(MK_CHAR('a')) == MK_FIX(CLASS_CODE_CHARACTER));
    CHECK(cljn_type_key(MK_CHAR('a')) == MK_FIX(1099));
    CHECK(class_isa_text("java.lang.Character", 19, "java.lang.Comparable", 20));
    /* Emulated readers (#1056) descend from java.io.Reader. */
    const char *line = "clojure.lang.LineNumberingPushbackReader";
    CHECK(class_isa_text(line, strlen(line), "java.io.FilterReader", 20));
    CHECK(class_isa_text(line, strlen(line), "java.lang.Readable", 18));
    CHECK(!class_isa_text("java.io.Reader", 14, "java.io.StringReader", 20));
    cljn_gc_leave(base);
    return 0;
}

/* Protocol superclass dispatch (#1056): a host class without its own
 * implementation uses its nearest ancestor's, the exact class keeps precedence,
 * and a key outside the class table, or not a symbol, inherits nothing. */
static int test_protocol_dispatch_reaches_the_nearest_ancestor(void) {
    const Value method = (Value)990001; /* raw method ID, unused elsewhere */
    Value base = cljn_gc_enter(4);
    Value reader = cljn_sym("java.io.Reader", 14);
    cljn_gc_set(base, reader);
    Value pushback = cljn_sym("java.io.PushbackReader", 22);
    cljn_gc_set(base + 1, pushback);
    const char *line = "clojure.lang.LineNumberingPushbackReader";
    Value line_numbering = cljn_sym(line, strlen(line));
    cljn_gc_set(base + 2, line_numbering);
    Value string_reader = cljn_sym("java.io.StringReader", 20);
    cljn_gc_set(base + 3, string_reader);
    cljn_register_method(method, reader, MK_FIX(1));
    CHECK(cljn_lookup_protocol(method, string_reader) == MK_FIX(1));
    CHECK(cljn_lookup_protocol(method, line_numbering) == MK_FIX(1));
    cljn_register_method(method, pushback, MK_FIX(2));
    CHECK(cljn_lookup_protocol(method, line_numbering) == MK_FIX(2));
    CHECK(cljn_lookup_protocol(method, pushback) == MK_FIX(2));
    CHECK(cljn_lookup_protocol(method, reader) == MK_FIX(1));
    CHECK(cljn_lookup_protocol(method, string_reader) == MK_FIX(1));
    CHECK(protocol_ancestor_impl(method, reader) == NIL);
    CHECK(protocol_ancestor_impl(method, MK_FIX(1099)) == NIL);
    CHECK(cljn_lookup_protocol(method + 1, line_numbering) == NIL);
    cljn_gc_leave(base);
    return 0;
}

/* Native char[] and short[] (#1313) are host-object arrays, as Object[] and
 * long[] are, so `count`, `seq` and `nth` read their slot 0; other classes are
 * not. */
static int test_char_and_short_arrays_are_native_arrays(void) {
    Value base = cljn_gc_enter(4);
    const char *names[] = {"[C", "[S", "[J", "[I", "java.net.URI"};
    for (int i = 0; i < 5; i++) {
        Value array = host_object_from(base, names[i], NULL, 0);
        CHECK(host_object_array_p(array) == (i < 3));
    }
    CHECK(!host_object_array_p(MK_FIX(1)));
    cljn_gc_leave(base);
    return 0;
}

/* Atoms, volatiles and delays share the Ref type key 1029 (#1346), which an
 * `extend` of clojure.lang.IDeref registers; their `class` is still Object. */
static int test_refs_have_the_ideref_type_key(void) {
    Value base = cljn_gc_enter(1);
    for (int kind = 0; kind < 3; kind++) {
        Value ref = cljn_ref_new(MK_FIX(kind), MK_FIX(7));
        cljn_gc_set(base, ref);
        CHECK(cljn_type_key(ref) == MK_FIX(1029));
    }
    CHECK(cljn_type_key(MK_FIX(1)) != MK_FIX(1029));
    cljn_gc_leave(base);
    return 0;
}

/* A class value, an unqualified symbol whose last dotted segment is
 * capitalized, has the java.lang.Class protocol key, which falls back to the
 * Symbol key; other symbols keep the Symbol key (#1349). */
static int test_class_symbols_have_the_class_protocol_key(void) {
    static const char *classes[] = {"java.lang.String", "a.b.C$D"};
    static const char *symbols[] = {"string", "java.lang.string", "a/b.C", "/", "a.", "."};
    for (size_t i = 0; i < sizeof classes / sizeof *classes; i++) {
        Value v = cljn_sym(classes[i], (long)strlen(classes[i]));
        CHECK(cljn_protocol_key(v) == MK_FIX(TYPE_KEY_CLASS));
        CHECK(cljn_type_key(v) == MK_FIX(TYPE_KEY_SYMBOL));
    }
    for (size_t i = 0; i < sizeof symbols / sizeof *symbols; i++) {
        Value v = cljn_sym(symbols[i], (long)strlen(symbols[i]));
        CHECK(cljn_protocol_key(v) == MK_FIX(TYPE_KEY_SYMBOL));
    }
    CHECK(protocol_parent_key(MK_FIX(TYPE_KEY_CLASS)) == MK_FIX(TYPE_KEY_SYMBOL));
    CHECK(cljn_protocol_key(MK_FIX(3)) == cljn_type_key(MK_FIX(3)));
    return 0;
}

/* A recorded multimethod function finds its number and dispatch function
 * (#1347); another value finds none, and the record survives a collection. */
static int test_multi_record_finds_the_number_of_its_function(void) {
    Value base = cljn_gc_enter(2);
    Value dispatch = cljn_str_from("dispatch", 8);
    cljn_gc_set(base, dispatch);
    cljn_multi_register((Value)9001, dispatch); /* raw ID, as generated code passes it */
    Value stub = cljn_str_from("stub", 4);
    cljn_gc_set(base + 1, stub);
    CHECK(cljn_multi_id(stub) == NIL);
    CHECK(cljn_multi_record(MK_FIX(9001), stub) == NIL);
    CHECK(cljn_multi_id(stub) == MK_FIX(9001));
    CHECK(cljn_multi_dispatch_fn(MK_FIX(9001)) == dispatch);
    CHECK(cljn_multi_id(NIL) == NIL && cljn_multi_id(dispatch) == NIL);
    CHECK(cljn_multi_record(MK_FIX(9002), dispatch) == NIL && cljn_multi_id(dispatch) == NIL);
    cljn_gc_force();
    CHECK(cljn_multi_id(stub) == MK_FIX(9001));
    cljn_gc_leave(base);
    return 0;
}

/* Embedded resources (#409): only a java.net.URL host object is a resource, and
 * `slurp` returns its content slot, the same string, without I/O. */
static int test_embedded_resource_slurps_its_content(void) {
    Value base = cljn_gc_enter(4);
    const char *fields[] = {"config.edn", "{:k 1}"};
    Value url = host_object_from(base, "java.net.URL", fields, 2);
    cljn_gc_set(base + 3, url);
    Value other = host_object_from(base, "java.net.URI", fields, 2);
    CHECK(host_url_p(url) && !host_url_p(other));
    CHECK(!host_url_p(MK_FIX(1)) && !host_url_p(cljn_host_object_slot(url, MK_FIX(1))));
    CHECK(host_class_p(other, "java.net.URI") && !host_class_p(other, "java.net.UR"));
    cljn_gc_force();
    CHECK(cljn_slurp(url) == cljn_host_object_slot(url, MK_FIX(1)));
    cljn_gc_leave(base);
    return 0;
}

/* A direct `(print-method x w)` outside any printer writes `x` readably, as
 * the JVM's default `*print-readably*` does (#1349). */
static int test_direct_print_method_is_readable(void) {
    Value base = cljn_gc_enter(2);
    Value w = cljn_string_writer();
    cljn_gc_set(base, w);
    Value v = cljn_str_from("a", 1);
    cljn_gc_set(base + 1, v);
    cljn_print_native(w, v);
    CHECK(str_is(cljn_writer_to_string(w), "\"a\""));
    cljn_gc_leave(base);
    return 0;
}

/* StringWriter and File values (#970): a string writer's `str` is its text, and
 * Files and Paths compare and hash by path; `spit` and `slurp` accept a File. */
static int test_string_writer_and_file_values(void) {
    Value base = cljn_gc_enter(6);
    Value w = cljn_string_writer();
    cljn_gc_set(base + 3, w);
    cljn_write_to(w, cljn_str_from("ab", 2));
    CHECK(printed_as(w, PRINT_STR, "ab"));
    CHECK(printed_as(w, PRINT_READABLE, "#object[java.io.StringWriter \"ab\"]"));
    CHECK(printed_as(cljn_byte_output_stream(), PRINT_STR, "#<obj>"));
    const char *path[] = {"/nonexistent-cljn-dir/f"};
    cljn_gc_set(base + 4, host_object_from(base, "java.io.File", path, 1));
    cljn_gc_set(base + 5, host_object_from(base, "java.io.File", path, 1));
    Value f = gc_stack[base + 4];
    Value g = gc_stack[base + 5];
    CHECK(f != g && cljn_equal_raw(f, g) && cljn_hash(f) == cljn_hash(g));
    CHECK(host_file_path_or_self(f) == cljn_host_object_slot(f, MK_FIX(0)));
    CHECK(host_file_path_or_self(MK_FIX(1)) == MK_FIX(1));
    Value path_object = host_object_from(base, "sun.nio.fs.UnixPath", path, 1);
    CHECK(!cljn_equal_raw(f, path_object));
    cljn_gc_leave(base);
    return 0;
}

/* AtomicLong (#326): a slot write replaces the value, which survives collection
 * and prints as str or #object. */
static int test_atomic_long_slot_writes(void) {
    Value base = cljn_gc_enter(4);
    Value counter = host_object_from(base, "java.util.concurrent.atomic.AtomicLong", NULL, 0);
    cljn_gc_set(base + 3, counter);
    CHECK(cljn_host_object_slot(counter, MK_FIX(0)) == NIL);
    CHECK(cljn_host_object_set(counter, MK_FIX(0), MK_FIX(41)) == MK_FIX(41));
    Value text = cljn_str_from("boxed", 5);
    cljn_gc_set(base + 2, text);
    CHECK(cljn_host_object_set(counter, MK_FIX(1), text) == text);
    cljn_gc_set(base + 2, NIL);
    cljn_gc_force();
    CHECK(cljn_host_object_slot(counter, MK_FIX(0)) == MK_FIX(41));
    CHECK(memcmp(((Str *)cljn_host_object_slot(counter, MK_FIX(1)))->data, "boxed", 5) == 0);
    CHECK(printed_as(counter, 1, "41"));
    CHECK(printed_as(counter, 0, "#object[java.util.concurrent.atomic.AtomicLong \"41\"]"));
    cljn_gc_leave(base);
    return 0;
}

/* identical? (#349): immediates and equal keywords are identical, the keywords
 * as one interned object (#478); distinct objects with equal contents are not. */
static int test_identity_of_values(void) {
    Value base = cljn_gc_enter(4);
    CHECK(cljn_identical(MK_FIX(7), MK_FIX(7)) == TRUEV);
    CHECK(cljn_identical(NIL, FALSEV) == FALSEV);
    CHECK(cljn_identical(MK_CHAR('a'), MK_CHAR('a')) == TRUEV);
    /* GC: each object is rooted before the next allocation; the collector does
     * not move objects, so the C locals stay valid. */
    Value k1 = cljn_kw("k", 1);
    cljn_gc_set(base + 0, k1);
    Value k2 = cljn_kw("k", 1);
    cljn_gc_set(base + 1, k2);
    Value s1 = cljn_str_from("s", 1);
    cljn_gc_set(base + 2, s1);
    Value s2 = cljn_str_from("s", 1);
    cljn_gc_set(base + 3, s2);
    CHECK(k1 == k2);
    CHECK(cljn_identical(k1, k2) == TRUEV);
    CHECK(cljn_identical(s1, s2) == FALSEV);
    CHECK(cljn_identical(s1, s1) == TRUEV);
    CHECK(cljn_identical(k1, s1) == FALSEV);
    cljn_gc_leave(base);
    return 0;
}

/* Thread (#358): str gives its toString text, print the #object form. */
static int test_thread_prints_as_object(void) {
    Value base = cljn_gc_enter(4);
    const char *slots[] = {"Thread[#1,main,5,main]", "main"};
    Value thread = host_object_from(base, "java.lang.Thread", slots, 2);
    cljn_gc_set(base + 3, thread);
    CHECK(printed_as(thread, 1, "Thread[#1,main,5,main]"));
    CHECK(printed_as(thread, 0, "#object[java.lang.Thread \"Thread[#1,main,5,main]\"]"));
    cljn_gc_leave(base);
    return 0;
}

/* PersistentQueue (#363): conj appends without changing the original queue; the
 * sequence primitives read the item vector, which survives collection. */
static int test_persistent_queue_conj_and_seq(void) {
    Value base = cljn_gc_enter(6);
    Value empty = host_object_from(base, "clojure.lang.PersistentQueue", NULL, 0);
    cljn_gc_set(base + 3, empty);
    GC_WRITE(empty, ((HostObject *)empty)->slots[0], cljn_vec_empty());
    CHECK(cljn_emptyp(empty) == TRUEV && cljn_count(empty) == MK_FIX(0));
    CHECK(cljn_first(empty) == NIL);
    Value one = cljn_conj(empty, MK_FIX(1));
    cljn_gc_set(base + 4, one);
    Value two = cljn_conj(one, MK_FIX(2));
    cljn_gc_set(base + 5, two);
    cljn_gc_force();
    CHECK(cljn_count(empty) == MK_FIX(0) && cljn_count(one) == MK_FIX(1));
    CHECK(cljn_count(two) == MK_FIX(2) && cljn_emptyp(two) == FALSEV);
    CHECK(cljn_first(two) == MK_FIX(1) && cljn_first(cljn_rest(two)) == MK_FIX(2));
    CHECK(cljn_host_object_class(two) == cljn_host_object_class(empty));
    CHECK(printed_as(two, 1, "clojure.lang.PersistentQueue"));
    CHECK(printed_as(two, 0,
                     "#object[clojure.lang.PersistentQueue \"clojure.lang.PersistentQueue\"]"));
    cljn_gc_leave(base);
    return 0;
}

/* Var (#366): str and print both give #'ns/name from the name symbol slot. */
static int test_var_prints_its_qualified_name(void) {
    Value base = cljn_gc_enter(4);
    Value var = host_object_from(base, "clojure.lang.Var", NULL, 0);
    cljn_gc_set(base + 3, var);
    GC_WRITE(var, ((HostObject *)var)->slots[0], cljn_sym("a.b/x", 5));
    CHECK(printed_as(var, 1, "#'a.b/x"));
    CHECK(printed_as(var, 0, "#'a.b/x"));
    cljn_gc_leave(base);
    return 0;
}

/* A two-pair array map in GC slot `slot`, keys made from `k1` and `k2`: a text
 * starting with ':' is a keyword, any other a symbol. Returns the map. */
static Value ns_test_map2(Value slot, const char *k1, Value v1, const char *k2, Value v2) {
    cljn_gc_set(slot, cljn_map_alloc(2));
    const char *keys[2] = {k1, k2};
    Value vals[2] = {v1, v2};
    for (int i = 0; i < 2; i++) {
        const char *k = keys[i];
        Value key = k[0] == ':' ? cljn_kw(k + 1, (long)strlen(k + 1)) : cljn_sym(k, (long)strlen(k));
        cljn_map_set(gc_stack[slot], i, key, vals[i]);
    }
    return gc_stack[slot];
}

/* *print-namespace-maps* (#642): true by default, as clojure.main binds it, a
 * map whose keys are all keywords or symbols of one namespace prints as
 * `#:ns{...}` with the keys stripped, in every print mode; any other map, and
 * every map once the Var is false, prints as before. */
static int test_namespace_maps_lift_a_shared_namespace(void) {
    Value base = cljn_gc_enter(3);
    CHECK(dynvar_get(VAR_PRINT_NS_MAPS) == TRUEV);
    Value m = ns_test_map2(base, ":a.b/x", MK_FIX(1), ":a.b/y", MK_FIX(2));
    CHECK(printed_as(m, PRINT_READABLE, "#:a.b{:x 1, :y 2}"));
    CHECK(printed_as(m, PRINT_RAW, "#:a.b{:x 1, :y 2}"));
    CHECK(printed_as(m, PRINT_STR, "#:a.b{:x 1, :y 2}"));
    cljn_gc_set(base + 1, cljn_str_from("s", 1));
    m = ns_test_map2(base, ":a.b/x", gc_stack[base + 1], "a.b/y", MK_FIX(2));
    CHECK(printed_as(m, PRINT_READABLE, "#:a.b{:x \"s\", y 2}"));
    CHECK(printed_as(ns_test_map2(base, ":a/x", MK_FIX(1), ":b/y", MK_FIX(2)), 0, "{:a/x 1, :b/y 2}"));
    CHECK(printed_as(ns_test_map2(base, ":a/x", MK_FIX(1), ":y", MK_FIX(2)), 0, "{:a/x 1, :y 2}"));
    CHECK(printed_as(ns_test_map2(base, "/", MK_FIX(1), ":a//", MK_FIX(2)), 0, "{/ 1, :a// 2}"));
    CHECK(printed_as(cljn_map_alloc(0), 0, "{}"));
    m = ns_test_map2(base, ":a/x", MK_FIX(1), ":a/y", MK_FIX(2));
    dyn_vars[VAR_PRINT_NS_MAPS] = FALSEV;
    CHECK(printed_as(m, PRINT_READABLE, "{:a/x 1, :a/y 2}"));
    dyn_vars[VAR_PRINT_NS_MAPS] = NIL;
    CHECK(printed_as(m, PRINT_READABLE, "{:a/x 1, :a/y 2}"));
    dyn_vars[VAR_PRINT_NS_MAPS] = TRUEV;
    cljn_gc_leave(base);
    return 0;
}

/* #642: nested, sorted and hash maps lift too; a record body does not, as the
 * JVM prints records through print-map, but maps inside it do. */
static int test_namespace_maps_nest_but_skip_record_bodies(void) {
    Value base = cljn_gc_enter(4);
    Value inner = ns_test_map2(base, ":b/y", MK_FIX(1), ":b/z", MK_FIX(2));
    Value outer = ns_test_map2(base + 1, ":a/x", inner, ":a/w", NIL);
    CHECK(printed_as(outer, 0, "#:a{:x #:b{:y 1, :z 2}, :w nil}"));
    cljn_gc_set(base + 2, cljn_kw("user.R", 6));
    cljn_gc_set(base + 3, cljn_make_record(gc_stack[base + 2], inner));
    CHECK(printed_as(gc_stack[base + 3], 0, "#user.R{:b/y 1, :b/z 2}"));
    cljn_gc_set(base + 3, cljn_make_record(gc_stack[base + 2], outer));
    CHECK(printed_as(gc_stack[base + 3], 0, "#user.R{:a/x #:b{:y 1, :z 2}, :a/w nil}"));
    cljn_gc_set(base + 2, cljn_sorted_map_empty());
    cljn_gc_set(base + 3, cljn_kw("n/b", 3)); /* GC: assoc collects before inserting */
    cljn_gc_set(base + 2, cljn_sorted_assoc(gc_stack[base + 2], gc_stack[base + 3], MK_FIX(1)));
    cljn_gc_set(base + 3, cljn_kw("n/a", 3));
    cljn_gc_set(base + 2, cljn_sorted_assoc(gc_stack[base + 2], gc_stack[base + 3], MK_FIX(2)));
    CHECK(printed_as(gc_stack[base + 2], 0, "#:n{:a 2, :b 1}"));
    cljn_gc_set(base + 2, cljn_map_alloc(0));
    for (int i = 0; i < 10; i++) {
        char name[8];
        int n = snprintf(name, sizeof name, "n/k%d", i);
        cljn_gc_set(base + 3, cljn_kw(name, n));
        cljn_gc_set(base + 2, cljn_map_assoc(gc_stack[base + 2], gc_stack[base + 3], MK_FIX(i)));
    }
    CHECK(obj_type(gc_stack[base + 2]) == T_HMAP);
    SB b;
    sb_init(&b);
    write_val(&b, gc_stack[base + 2], PRINT_READABLE);
    CHECK(b.len > 4 && memcmp(b.p, "#:n{:k", 6) == 0 && memchr(b.p + 4, '/', b.len - 4) == NULL);
    free(b.p);
    cljn_gc_leave(base);
    return 0;
}

/* NaN and the infinities print as the JVM printer does (#471), and `str`
 * gives their Double.toString text (#619). */
static int test_special_doubles_print_like_the_jvm(void) {
    double inf = 1e308 * 10.0;
    const double cases[] = {inf - inf, inf, -inf, 2.5};
    const char *printed[] = {"##NaN", "##Inf", "##-Inf", NULL};
    const char *text[] = {"NaN", "Infinity", "-Infinity", NULL};
    for (size_t i = 0; i < 4; i++) {
        const char *as_printed = double_special_text(cases[i], 0);
        const char *as_text = double_special_text(cases[i], 1);
        CHECK((as_printed == NULL) == (printed[i] == NULL));
        CHECK((as_text == NULL) == (text[i] == NULL));
        if (printed[i] != NULL) {
            CHECK(strcmp(as_printed, printed[i]) == 0 && strcmp(as_text, text[i]) == 0);
        }
    }
    return 0;
}

/* Finite doubles take the text of JDK 21's Double.toString (#619): shortest
 * round-trip digits, at least two, plain in [1e-3, 1e7) and `E` outside. */
static int test_doubles_take_the_jdk_text(void) {
    const double cases[] = {0.0, -0.0, 1234567.0, 9007199254740993.0, 1e10, 4.9e-324,
                            1e-4, 0.001, 9999999.0, 1e7, 1e308, 1.7976931348623157e308,
                            2.2250738585072014e-308, 0.1, 100.0, 123456.789, 1e23, 2e22,
                            0.30000000000000004, -1.5e-7, 7.120236347223045E-307};
    const char *expected[] = {"0.0", "-0.0", "1234567.0", "9.007199254740992E15", "1.0E10",
                              "4.9E-324", "1.0E-4", "0.001", "9999999.0", "1.0E7", "1.0E308",
                              "1.7976931348623157E308", "2.2250738585072014E-308", "0.1",
                              "100.0", "123456.789", "1.0E23", "2.0E22",
                              "0.30000000000000004", "-1.5E-7",
                              /* 2^-1017: the nearest 16 digits miss the narrow
                               * lower half of its interval; the next up fits. */
                              "7.120236347223045E-307"};
    for (size_t i = 0; i < sizeof cases / sizeof cases[0]; i++) {
        char text[DOUBLE_TEXT_MAX];
        size_t n = double_java_text(cases[i], text);
        CHECK(n == strlen(expected[i]) && strcmp(text, expected[i]) == 0);
    }
    return 0;
}

/* `sh` runs a child with piped stdin, captures stdout, stderr and the exit
 * value, and reports a program that cannot start (#993). */
static int test_process_run_captures_output_and_start_errors(void) {
    Value base = cljn_gc_enter(3);
    gc_disabled++; /* the argument vectors are built from unrooted parts */
    cljn_gc_set(base, cljn_conj(cljn_conj(cljn_conj(cljn_vec_empty(), cljn_str_from("sh", 2)),
                                          cljn_str_from("-c", 2)),
                                cljn_str_from("cat; echo e >&2; exit 4", 23)));
    cljn_gc_set(base + 1, cljn_conj(cljn_conj(cljn_conj(cljn_vec_empty(), cljn_str_from("in", 2)), NIL), NIL));
    cljn_gc_set(base + 2, cljn_conj(cljn_vec_empty(), cljn_str_from("cljn-no-such-program", 20)));
    gc_disabled--;
    Value r = cljn_process_run(gc_stack[base], gc_stack[base + 1]);
    CHECK(obj_type(r) == T_VEC && FIX(cljn_count(r)) == 3);
    CHECK(FIX(cljn_nth(r, MK_FIX(0))) == 4);
    CHECK(((Str *)cljn_nth(r, MK_FIX(1)))->len == 2 && !memcmp(((Str *)cljn_nth(r, MK_FIX(1)))->data, "in", 2));
    CHECK(((Str *)cljn_nth(r, MK_FIX(2)))->len == 2 && !memcmp(((Str *)cljn_nth(r, MK_FIX(2)))->data, "e\n", 2));
    Value missing = cljn_process_run(gc_stack[base + 2], gc_stack[base + 1]);
    static const char enoent[] = "error=2, No such file or directory";
    CHECK(obj_type(missing) == T_STR && ((Str *)missing)->len == sizeof enoent - 1);
    CHECK(!memcmp(((Str *)missing)->data, enoent, sizeof enoent - 1));
    CHECK(proc_exit_value(9) == 128 + 9);
    Value info = cljn_process_info();
    CHECK(FIX(cljn_count(info)) == 3 && cljn_nth(info, MK_FIX(0)) == num_long(getpid()));
    cljn_gc_leave(base);
    return 0;
}

/* Runtime symbol spellings follow LispReader.matchSymbol (#988). */
static int test_reader_symbol_spellings(void) {
    static const char *valid[] = {"x", "a/b", "/", "a//", "clojure.core//", "a'b", "a#b", "a/1", "a:b"};
    static const char *invalid[] = {"a:", "a::b", "/a", "a/", "ns:/a", "a/b/", "ns://"};
    for (size_t i = 0; i < sizeof valid / sizeof valid[0]; i++) {
        CHECK(rs_symbol_ok(valid[i], (int64_t)strlen(valid[i])));
    }
    for (size_t i = 0; i < sizeof invalid / sizeof invalid[0]; i++) {
        CHECK(!rs_symbol_ok(invalid[i], (int64_t)strlen(invalid[i])));
    }
    return 0;
}

/* The runtime EDN reader shares the compiler reader's trivia domain (#621). */
static int test_reader_separators_decode_utf8(void) {
    RS ascii = { " ,\v\x1f", 4, 0, 0, NIL, RS_EDN };
    CHECK(rs_separator_len(&ascii) == 1);
    ascii.pos = 1;
    CHECK(rs_separator_len(&ascii) == 1);
    ascii.pos = 3;
    CHECK(rs_separator_len(&ascii) == 1);

    RS two = { "\xc2\x85\xc2\xa0", 4, 0, 0, NIL, RS_EDN }; /* NEL, NBSP */
    CHECK(rs_separator_len(&two) == 0);
    two.pos = 2;
    CHECK(rs_separator_len(&two) == 0);

    RS three = { "\xe3\x80\x80\xe2\x80\x87\xe1\x9a\x80", 9, 0, 0, NIL, RS_EDN }; /* U+3000, U+2007, U+1680 */
    CHECK(rs_separator_len(&three) == 3);
    three.pos = 3;
    CHECK(rs_separator_len(&three) == 0);
    three.pos = 6;
    CHECK(rs_separator_len(&three) == 3);

    RS truncated = { "\xe3\x80", 2, 0, 0, NIL, RS_EDN };
    CHECK(rs_separator_len(&truncated) == 0);
    CHECK(rs_char_len(&truncated) == 1);

    RS comment = { ";c\r\xe2\x80\xa8:k", 8, 0, 0, NIL, RS_EDN }; /* CR ends the comment; U+2028 separates */
    rs_ws(&comment);
    CHECK(comment.pos == 6);
    CHECK(rs_at_delim(&comment) == 0);
    rs_skip_token(&comment);
    CHECK(comment.pos == 8);
    CHECK(rs_at_delim(&comment) == 1);
    return 0;
}

/* Reads `text` with the runtime EDN reader under a test handler; returns the
 * thrown value, or NIL with the form in `*form` when the read succeeded. */
static Value read_string_error(const char *text, Value *form) {
    Handler h;
    h.prev = handler_top;
    h.saved_sp = gc_sp;
    h.saved_gc_disabled = gc_disabled;
    if (setjmp(h.env) != 0) {
        try_restore(&h);
        return exception_value;
    }
    handler_top = &h;
    *form = cljn_read_string(cljn_str_from(text, (long)strlen(text)));
    handler_top = h.prev;
    return NIL;
}

/* #89, ADR-0026: integers outside the 64-bit Long range are catchable invalid
 * input, never a wrapped value; the fixnum limits read as fixnums and the rest
 * of the 64-bit range, both limits included, as boxed Longs (#888). */
static int test_reader_integer_range_is_checked(void) {
    Value form = NIL;
    int disabled = gc_disabled;
    CHECK(read_string_error("4611686018427387903", &form) == NIL);
    CHECK(form == MK_FIX(FIXNUM_MAX));
    CHECK(read_string_error("-4611686018427387904", &form) == NIL);
    CHECK(form == MK_FIX(FIXNUM_MIN));
    CHECK(read_string_error("4611686018427387904", &form) == NIL);
    CHECK(obj_type(form) == T_LONG && num_int64(form) == FIXNUM_MAX + (int64_t)1);
    CHECK(read_string_error("9223372036854775807", &form) == NIL);
    CHECK(obj_type(form) == T_LONG && num_int64(form) == INT64_MAX);
    CHECK(read_string_error("-9223372036854775808", &form) == NIL);
    CHECK(obj_type(form) == T_LONG && num_int64(form) == INT64_MIN);
    CHECK(read_string_error("9223372036854775808", &form) != NIL);
    CHECK(read_string_error("-9223372036854775809", &form) != NIL);
    CHECK(read_string_error("[1 22222222222222222222222]", &form) != NIL);
    CHECK(gc_disabled == disabled);
    return 0;
}

/* #642: read-string reads back the `#:ns{...}` maps pr-str prints. Simple
 * keyword keys take the namespace, `:_/k` drops it and qualified keys keep
 * theirs; `#::`, a qualified or missing namespace and a body that is not a map
 * are :invalid-input. Printed with *print-namespace-maps* false to show keys. */
static int test_reader_namespaced_maps(void) {
    Value form = NIL;
    int disabled = gc_disabled;
    dyn_vars[VAR_PRINT_NS_MAPS] = FALSEV;
    CHECK(read_string_error("#:a{:x 1, :_/y 2 :b/z #:c {:w 3}}", &form) == NIL);
    CHECK(printed_as(form, PRINT_READABLE, "{:a/x 1, :y 2, :b/z {:c/w 3}}"));
    CHECK(read_string_error("[#:a.b{} #:a.b{:x 1}]", &form) == NIL);
    CHECK(printed_as(form, PRINT_READABLE, "[{} {:a.b/x 1}]"));
    /* `:_` alone is a simple keyword, not the `:_/` marker (fuzzer crash). */
    CHECK(read_string_error("#:a{:_ 1}", &form) == NIL);
    CHECK(printed_as(form, PRINT_READABLE, "{:a/_ 1}"));
    dyn_vars[VAR_PRINT_NS_MAPS] = TRUEV;
    CHECK(read_string_error("#:a{:x 1 \"s\" 2}", &form) == NIL);
    CHECK(printed_as(form, PRINT_READABLE, "{:a/x 1, \"s\" 2}"));
    const char *bad[] = {"#::{:x 1}", "#:a/b{:x 1}", "#:{:x 1}", "#:a", "#:a [1]", "#:a{:x}"};
    for (size_t i = 0; i < sizeof bad / sizeof bad[0]; i++) {
        CHECK(read_string_error(bad[i], &form) != NIL);
    }
    CHECK(gc_disabled == disabled);
    return 0;
}

/* `depth` copies of `open` followed by `depth` copies of `close`, in a buffer
 * the caller frees. */
static char *nested_text(const char *open, const char *close, size_t depth) {
    size_t no = strlen(open), nc = strlen(close);
    char *text = xalloc(depth * (no + nc) + 1);
    for (size_t i = 0; i < depth; i++) {
        memcpy(text + i * no, open, no);
        memcpy(text + depth * no + i * nc, close, nc);
    }
    text[depth * (no + nc)] = '\0';
    return text;
}

/* #93: read-string reads collections nested up to RS_MAX_DEPTH levels; one
 * level more, or adversarial depth, is :invalid-input instead of a stack
 * overflow, and the no-GC region is left balanced. */
static int test_reader_nesting_is_bounded(void) {
    Value form = NIL;
    int disabled = gc_disabled;
    char *text = nested_text("[", "]", RS_MAX_DEPTH);
    CHECK(read_string_error(text, &form) == NIL && obj_type(form) == T_VEC);
    free(text);
    text = nested_text("(", ")", RS_MAX_DEPTH + 1);
    CHECK(read_string_error(text, &form) != NIL);
    free(text);
    text = nested_text("{:k ", "}", RS_MAX_DEPTH + 1);
    CHECK(read_string_error(text, &form) != NIL);
    free(text);
    text = nested_text("#:a{:k ", "}", 1000000);
    CHECK(read_string_error(text, &form) != NIL);
    free(text);
    text = nested_text("#{", "}", 1000000);
    CHECK(read_string_error(text, &form) != NIL);
    free(text);
    CHECK(gc_disabled == disabled);
    return 0;
}

/* #89: an empty keyword or string compares without passing NULL to memcmp. */
static int test_empty_names_compare_equal(void) {
    Value form = NIL;
    CHECK(read_string_error("[: :]", &form) == NIL);
    CHECK(cljn_equal_raw(cljn_nth(form, MK_FIX(0)), cljn_nth(form, MK_FIX(1))));
    CHECK(cljn_equal_raw(cljn_str_from("", 0), cljn_str_from("", 0)));
    return 0;
}

/* UUIDs (#91): java.util.UUID host objects compare, hash and print by the
 * canonical text in slot 0; other host objects keep identity equality. */
static int test_uuid_host_objects_compare_by_text(void) {
    Value base = cljn_gc_enter(6);
    const char *text[] = {"550e8400-e29b-41d4-a716-446655440000"};
    const char *other_text[] = {"550e8400-e29b-41d4-a716-446655440001"};
    cljn_gc_set(base + 3, host_object_from(base, "java.util.UUID", text, 1));
    cljn_gc_set(base + 4, host_object_from(base, "java.util.UUID", text, 1));
    cljn_gc_set(base + 5, host_object_from(base, "java.util.UUID", other_text, 1));
    Value a = gc_stack[base + 3], b = gc_stack[base + 4], c = gc_stack[base + 5];
    CHECK(a != b && cljn_equal_raw(a, b) && cljn_hash(a) == cljn_hash(b));
    CHECK(!cljn_equal_raw(a, c));
    CHECK(!cljn_equal_raw(a, ((HostObject *)a)->slots[0]));
    CHECK(printed_as(a, PRINT_STR, text[0]));
    CHECK(printed_as(a, PRINT_READABLE, "#uuid \"550e8400-e29b-41d4-a716-446655440000\""));
    CHECK(printed_as(a, PRINT_RAW, "#uuid \"550e8400-e29b-41d4-a716-446655440000\""));
    cljn_gc_set(base + 4, host_object_from(base, "java.lang.Thread", text, 1));
    cljn_gc_set(base + 5, host_object_from(base, "java.lang.Thread", text, 1));
    CHECK(!cljn_equal_raw(gc_stack[base + 4], gc_stack[base + 5]));
    CHECK(!cljn_equal_raw(a, gc_stack[base + 4]));
    cljn_gc_leave(base);
    return 0;
}

/* A clojure.lang.TaggedLiteral host object (#752) of tag symbol `tag` and the
 * rooted form `form`. Roots every intermediate in its own frame. */
static Value tagged_literal_from(const char *tag, Value form) {
    Value base = cljn_gc_enter(3);
    cljn_gc_set(base, cljn_sym("clojure.lang.TaggedLiteral", 26));
    cljn_gc_set(base + 1, cljn_sym(tag, (long)strlen(tag)));
    cljn_gc_set(base + 2, cljn_conj(cljn_vec_empty(), gc_stack[base + 1]));
    cljn_gc_set(base + 2, cljn_conj(gc_stack[base + 2], form));
    Value literal = cljn_host_object_new(gc_stack[base], gc_stack[base + 2]);
    cljn_gc_leave(base);
    return literal;
}

/* #1289: `(symbol v)` of a clojure.lang.Var host object is its qualified name
 * symbol, slot 0, as Clojure 1.10+ converts a Var; a string still converts.
 * Another value throws, as test_wrong_receivers_throw_through_the_hooks checks. */
static int test_symbol_of_a_var_is_its_qualified_name(void) {
    Value base = cljn_gc_enter(3);
    cljn_gc_set(base, cljn_sym("clojure.lang.Var", 16));
    cljn_gc_set(base + 1, cljn_sym("user/x", 6));
    cljn_gc_set(base + 2, cljn_conj(cljn_vec_empty(), gc_stack[base + 1]));
    cljn_gc_set(base + 2, cljn_host_object_new(gc_stack[base], gc_stack[base + 2]));
    Value converted = cljn_symbol(gc_stack[base + 2]);
    CHECK(converted == gc_stack[base + 1]);
    CHECK(obj_type(cljn_symbol(cljn_str_from("a/b", 3))) == T_SYM);
    cljn_gc_leave(base);
    return 0;
}

/* #752: tagged literals compare and hash by tag and form, print as `#tag form`
 * (the class name for str, without the JVM identity hash), and look up only
 * :tag and :form. */
static int test_tagged_literals_are_values(void) {
    Value base = cljn_gc_enter(6);
    cljn_gc_set(base + 1, cljn_str_from("x", 1));
    cljn_gc_set(base + 2, cljn_conj(cljn_vec_empty(), MK_FIX(1)));
    cljn_gc_set(base + 2, cljn_conj(gc_stack[base + 2], gc_stack[base + 1]));
    cljn_gc_set(base + 3, tagged_literal_from("a/b", gc_stack[base + 2]));
    cljn_gc_set(base + 4, tagged_literal_from("a/b", gc_stack[base + 2]));
    cljn_gc_set(base + 5, tagged_literal_from("a/c", gc_stack[base + 2]));
    Value a = gc_stack[base + 3], b = gc_stack[base + 4], c = gc_stack[base + 5];
    CHECK(a != b && cljn_equal_raw(a, b) && cljn_hash(a) == cljn_hash(b));
    CHECK(!cljn_equal_raw(a, c) && !cljn_equal_raw(a, gc_stack[base + 2]));
    CHECK(printed_as(a, PRINT_READABLE, "#a/b [1 \"x\"]"));
    CHECK(printed_as(a, PRINT_RAW, "#a/b [1 x]"));
    CHECK(printed_as(a, PRINT_STR, "clojure.lang.TaggedLiteral"));
    Value tag = ((HostObject *)a)->slots[0];
    CHECK(cljn_get(a, cljn_kw("tag", 3)) == tag);
    CHECK(cljn_get(a, cljn_kw("form", 4)) == gc_stack[base + 2]);
    CHECK(cljn_get(a, cljn_kw("nope", 4)) == NIL);
    CHECK(cljn_get_or(a, cljn_kw("tag", 3), MK_FIX(7)) == tag);
    CHECK(cljn_get_or(a, cljn_kw("nope", 4), MK_FIX(7)) == MK_FIX(7));
    cljn_gc_leave(base);
    return 0;
}

/* Reader conditionals retain absent-vs-nil lookup and the splice syntax. */
static int test_reader_conditionals_are_values(void) {
    Value base = cljn_gc_enter(3);
    const char name[] = "clojure.lang.ReaderConditional";
    cljn_gc_set(base, cljn_sym(name, sizeof(name) - 1));
    cljn_gc_set(base + 1, cljn_vec_pair(NIL, TRUEV));
    Value value = cljn_host_object_new(gc_stack[base], gc_stack[base + 1]);
    cljn_gc_set(base + 2, value);
    CHECK(cljn_get_or(value, cljn_kw("form", 4), MK_FIX(7)) == NIL);
    CHECK(cljn_get(value, cljn_kw("splicing?", 9)) == TRUEV);
    CHECK(cljn_get_or(value, cljn_kw("tag", 3), MK_FIX(7)) == MK_FIX(7));
    CHECK(printed_as(value, PRINT_READABLE, "#?@nil"));
    cljn_gc_leave(base);
    return 0;
}

/* Tag callback of the reader tests: `[tag value]`. */
static Value tag_pair_code(Value self, int64_t argc, Value *argv) {
    (void)self;
    (void)argc;
    return cljn_conj(cljn_conj(cljn_vec_empty(), argv[0]), argv[1]);
}

/* Tag callback that throws the keyword :boom. */
static Value tag_throw_code(Value self, int64_t argc, Value *argv) {
    (void)self;
    (void)argc;
    (void)argv;
    return cljn_throw(cljn_kw("boom", 4));
}

/* Read `text` with `cljn_read_string_tagged` and tag callback `tagfn` into
 * `*form`; returns the thrown value, or NIL on success. */
static Value read_tagged_error(const char *text, Value tagfn, Value *form) {
    Handler h;
    h.prev = handler_top;
    h.saved_sp = gc_sp;
    h.saved_gc_disabled = gc_disabled;
    if (setjmp(h.env) != 0) {
        try_restore(&h);
        return exception_value;
    }
    handler_top = &h;
    *form = cljn_read_string_tagged(cljn_str_from(text, (long)strlen(text)), tagfn);
    handler_top = h.prev;
    return NIL;
}

/* #752: `#tag value` calls the tag callback with the tag symbol and the value
 * read so far, innermost first, and uses its result as the form; without a
 * callback, or with a malformed tag, it is `:invalid-input`. A throwing callback
 * propagates its own value. */
static int test_reader_calls_the_tag_callback(void) {
    Value base = cljn_gc_enter(2);
    cljn_gc_set(base, cljn_make_fn((Value)(intptr_t)&tag_pair_code, 2, 0));
    cljn_gc_set(base + 1, cljn_make_fn((Value)(intptr_t)&tag_throw_code, 2, 0));
    Value pair = gc_stack[base], thrower = gc_stack[base + 1];
    Value form = NIL;
    int disabled = gc_disabled;
    CHECK(read_tagged_error("[#a/b {:x 1} #c 2]", pair, &form) == NIL);
    CHECK(printed_as(form, PRINT_READABLE, "[[a/b {:x 1}] [c 2]]"));
    CHECK(read_tagged_error("#a/b [1 #c/d  ,2]", pair, &form) == NIL);
    CHECK(printed_as(form, PRINT_READABLE, "[a/b [1 [c/d 2]]]"));
    CHECK(read_tagged_error("#:a{:k #t 1}", pair, &form) == NIL);
    CHECK(printed_as(form, PRINT_READABLE, "#:a{:k [t 1]}"));
    const char *invalid[] = {"#a/b", "#1 2", "#-1 2", "#_ 1", "#nil 1", "#a/ 1", "#/a 1", "# a 1", "##Inf"};
    for (size_t i = 0; i < sizeof invalid / sizeof invalid[0]; i++) {
        Value thrown = read_tagged_error(invalid[i], pair, &form);
        CHECK(thrown != NIL && obj_type(thrown) == T_MAP);
    }
    CHECK(read_string_error("#a/b 1", &form) != NIL);
    CHECK(read_tagged_error("[#a/b 1]", thrower, &form) == cljn_kw("boom", 4));
    CHECK(gc_disabled == disabled);
    cljn_gc_leave(base);
    return 0;
}

/* The version-4 formatter (#747) forces the version nibble to 4 and the
 * variant bits to 10 and spells every byte as two lower-case hex digits. */
static int test_uuid_v4_format_sets_version_and_variant(void) {
    const uint8_t zeros[16] = {0};
    const uint8_t ones[16] = {0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
                              0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff};
    const uint8_t mixed[16] = {0x55, 0x0e, 0x84, 0x00, 0xe2, 0x9b, 0x01, 0xd4,
                               0x27, 0x16, 0x44, 0x66, 0x55, 0x44, 0x00, 0x00};
    char text[UUID_TEXT_LEN + 1];
    uuid_v4_format(zeros, text);
    CHECK(strcmp(text, "00000000-0000-4000-8000-000000000000") == 0);
    uuid_v4_format(ones, text);
    CHECK(strcmp(text, "ffffffff-ffff-4fff-bfff-ffffffffffff") == 0);
    uuid_v4_format(mixed, text);
    CHECK(strcmp(text, "550e8400-e29b-41d4-a716-446655440000") == 0);
    return 0;
}

/* `cljn_random_uuid` (#747) returns fresh canonical version-4 text. */
static int test_random_uuid_is_canonical_and_fresh(void) {
    Value base = cljn_gc_enter(2);
    cljn_gc_set(base, cljn_random_uuid());
    cljn_gc_set(base + 1, cljn_random_uuid());
    Str *a = (Str *)gc_stack[base];
    CHECK(obj_type(gc_stack[base]) == T_STR && a->len == UUID_TEXT_LEN);
    CHECK(a->data[8] == '-' && a->data[13] == '-' && a->data[18] == '-' && a->data[23] == '-');
    CHECK(a->data[14] == '4');
    CHECK(strchr("89ab", a->data[19]) != NULL);
    CHECK(!cljn_equal_raw(gc_stack[base], gc_stack[base + 1]));
    cljn_gc_leave(base);
    return 0;
}

/* Whether `cljn_uuid_parse` (#896) reads `text` as the canonical `expected`.
 * Roots the input string across the parse. */
static int uuid_parses_as(const char *text, const char *expected) {
    Value base = cljn_gc_enter(2);
    cljn_gc_set(base, cljn_str_from(text, (long)strlen(text)));
    cljn_gc_set(base + 1, cljn_uuid_parse(gc_stack[base]));
    Value result = gc_stack[base + 1];
    int ok = obj_type(result) == T_STR && ((Str *)result)->len == strlen(expected) &&
             memcmp(((Str *)result)->data, expected, strlen(expected)) == 0;
    cljn_gc_leave(base);
    return ok;
}

/* Whether `cljn_uuid_parse` rejects `text` with the failure pair of exception
 * class code `class_code` and JVM message `message`. */
static int uuid_rejected_with(const char *text, int class_code, const char *message) {
    Value base = cljn_gc_enter(2);
    cljn_gc_set(base, cljn_str_from(text, (long)strlen(text)));
    cljn_gc_set(base + 1, cljn_uuid_parse(gc_stack[base]));
    Value pair = gc_stack[base + 1];
    int ok = obj_type(pair) == T_VEC && cljn_nth(pair, MK_FIX(0)) == MK_FIX(class_code);
    if (ok) {
        Value got = cljn_nth(pair, MK_FIX(1));
        ok = obj_type(got) == T_STR && ((Str *)got)->len == strlen(message) &&
             memcmp(((Str *)got)->data, message, strlen(message)) == 0;
    }
    cljn_gc_leave(base);
    return ok;
}

/* #896: the lenient JDK 21 grammar canonicalizes case, short and signed groups
 * and drops the high digits of wide groups, as the JVM does. */
static int test_uuid_parse_canonicalizes_like_the_jdk(void) {
    CHECK(uuid_parses_as("550E8400-E29B-41D4-A716-446655440000", "550e8400-e29b-41d4-a716-446655440000"));
    CHECK(uuid_parses_as("1-2-3-4-5", "00000001-0002-0003-0004-000000000005"));
    CHECK(uuid_parses_as("+1-2-3-4-5", "00000001-0002-0003-0004-000000000005"));
    CHECK(uuid_parses_as("123456789-2-3-4-5", "23456789-0002-0003-0004-000000000005"));
    CHECK(uuid_parses_as("7fffffffffffffff-0-0-0-0", "ffffffff-0000-0000-0000-000000000000"));
    return 0;
}

/* #896: each rejection carries the JVM exception class and message. */
static int test_uuid_parse_rejects_with_jvm_messages(void) {
    CHECK(uuid_rejected_with("550e8400-e29b-41d4-a716-446655440000-1", UUID_PARSE_ILLEGAL_ARGUMENT,
                             "UUID string too large"));
    CHECK(uuid_rejected_with("nope", UUID_PARSE_ILLEGAL_ARGUMENT, "Invalid UUID string: nope"));
    CHECK(uuid_rejected_with("1-2-3-4-5-6", UUID_PARSE_ILLEGAL_ARGUMENT, "Invalid UUID string: 1-2-3-4-5-6"));
    CHECK(uuid_rejected_with("1-2-3-4-", UUID_PARSE_NUMBER_FORMAT, ""));
    CHECK(uuid_rejected_with("550e8400-e29b-41d4-a716-44665544000z", UUID_PARSE_NUMBER_FORMAT,
                             "Error at index 11 in: \"44665544000z\""));
    CHECK(uuid_rejected_with("ffffffffffffffff0-1-2-3-4", UUID_PARSE_NUMBER_FORMAT,
                             "Error at index 15 in: \"ffffffffffffffff0\""));
    CHECK(uuid_rejected_with("+-2-3-4-5", UUID_PARSE_NUMBER_FORMAT, "Error at index 1 in: \"+\""));
    CHECK(uuid_rejected_with(" 1-2-3-4-5", UUID_PARSE_NUMBER_FORMAT, "Error at index 0 in: \" 1\""));
    return 0;
}

/* A java.util.Date host object (#90) whose slot 0 is the fixnum `millis`. */
static Value instant_from(Value base, int64_t millis) {
    cljn_gc_set(base, cljn_sym("java.util.Date", 14));
    cljn_gc_set(base + 1, cljn_conj(cljn_vec_empty(), MK_FIX(millis)));
    return cljn_host_object_new(gc_stack[base], gc_stack[base + 1]);
}

/* Instants (#90) compare and hash by their milliseconds and print them in the
 * hybrid Julian/Gregorian calendar of java.util.Date, in UTC. */
static int test_instants_compare_and_print_by_millis(void) {
    Value base = cljn_gc_enter(5);
    cljn_gc_set(base + 2, instant_from(base, 1767323045678LL));
    cljn_gc_set(base + 3, instant_from(base, 1767323045678LL));
    cljn_gc_set(base + 4, instant_from(base, 1767323045679LL));
    Value a = gc_stack[base + 2], b = gc_stack[base + 3], c = gc_stack[base + 4];
    CHECK(a != b && cljn_equal_raw(a, b) && cljn_hash(a) == cljn_hash(b));
    CHECK(!cljn_equal_raw(a, c) && !cljn_equal_raw(a, MK_FIX(1767323045678LL)));
    CHECK(printed_as(a, PRINT_READABLE, "#inst \"2026-01-02T03:04:05.678-00:00\""));
    CHECK(printed_as(a, PRINT_RAW, "#inst \"2026-01-02T03:04:05.678-00:00\""));
    CHECK(printed_as(a, PRINT_STR, "Fri Jan 02 03:04:05 UTC 2026"));
    static const struct { int64_t millis; const char *text; } cases[] = {
        {-1, "#inst \"1969-12-31T23:59:59.999-00:00\""},
        {-12219292800000LL, "#inst \"1582-10-15T00:00:00.000-00:00\""},
        {-12219379200000LL, "#inst \"1582-10-04T00:00:00.000-00:00\""},
        {-14825980800000LL, "#inst \"1500-02-28T00:00:00.000-00:00\""},
        {-62135769600000LL, "#inst \"0001-01-01T00:00:00.000-00:00\""},
        {-62167392000000LL, "#inst \"0001-01-01T00:00:00.000-00:00\""},
        {1709164800000LL, "#inst \"2024-02-29T00:00:00.000-00:00\""},
        {253402300799999LL, "#inst \"9999-12-31T23:59:59.999-00:00\""},
    };
    for (size_t i = 0; i < sizeof cases / sizeof cases[0]; i++) {
        cljn_gc_set(base + 4, instant_from(base, cases[i].millis));
        CHECK(printed_as(gc_stack[base + 4], PRINT_READABLE, cases[i].text));
    }
    cljn_gc_set(base + 4, instant_from(base, -14825980800000LL));
    CHECK(printed_as(gc_stack[base + 4], PRINT_STR, "Fri Feb 28 00:00:00 UTC 1500"));
    cljn_gc_leave(base);
    return 0;
}

/* Fake bridge hooks for #602: every handle is a BigDecimal, and `op` counts
 * `.close` calls (opcode 1 with member "close"). */
static int fake_java_closes;
static void fake_java_class_name(void *sb, void *ref) {
    (void)ref;
    sb_str((SB *)sb, "java.math.BigDecimal");
}
static Value fake_java_op(Value opcode, Value subject, Value payload) {
    (void)subject;
    Value member = cljn_first(payload);
    if (FIX(opcode) == 1 && obj_type(member) == T_STR && ((Str *)member)->len == 5
        && memcmp(((Str *)member)->data, "close", 5) == 0) {
        fake_java_closes++;
    }
    return NIL;
}

/* Run `(+ v 1)` under a test handler; returns the thrown value. */
static Value java_add_error(Value v) {
    Handler h;
    h.prev = handler_top;
    h.saved_sp = gc_sp;
    h.saved_gc_disabled = gc_disabled;
    if (setjmp(h.env) != 0) {
        try_restore(&h);
        return exception_value;
    }
    handler_top = &h;
    (void)cljn_add(v, MK_FIX(1));
    handler_top = h.prev;
    return NIL;
}

/* Whether string entry `key` of map `m` is `text`. Does not allocate. */
static int map_text_is(Value m, const char *key, const char *text) {
    Value v = cljn_get(m, cljn_kw(key, (long)strlen(key)));
    return obj_type(v) == T_STR && ((Str *)v)->len == strlen(text)
        && memcmp(((Str *)v)->data, text, strlen(text)) == 0;
}

/* #602: a failing core operation on a Java handle throws the catchable
 * :jvm-unsupported-operation with the operation and class, and `close` runs
 * the handle's close method through the bridge. Other values are untouched. */
static int test_java_handle_failures_are_catchable(void) {
    JvmBridgeHooks saved = jvm_hooks;
    jvm_hooks.op = fake_java_op;
    jvm_hooks.class_name = fake_java_class_name;
    Value base = cljn_gc_enter(2);
    JavaHandle *handle = (JavaHandle *)obj_alloc(sizeof(JavaHandle), T_JAVA);
    handle->ref = NULL;
    cljn_gc_set(base, (Value)handle);
    int disabled = gc_disabled;
    java_unsupported_check(MK_FIX(1), "+");
    java_unsupported_check(cljn_vec_empty(), "+");
    Value error = java_add_error((Value)handle);
    cljn_gc_set(base + 1, error);
    CHECK(gc_disabled == disabled);
    gc_disabled++;
    CHECK(cljn_get(error, cljn_kw("kind", 4)) == cljn_kw("jvm-unsupported-operation", 25));
    CHECK(map_text_is(error, "op", "+"));
    CHECK(map_text_is(error, "class", "java.math.BigDecimal"));
    CHECK(map_text_is(error, "message", "operação + não suportada em java.math.BigDecimal"));
    gc_disabled--;
    CHECK(cljn_close((Value)handle) == NIL && fake_java_closes == 1);
    CHECK(cljn_close(MK_FIX(1)) == NIL && fake_java_closes == 1);
    jvm_hooks = saved;
    cljn_gc_leave(base);
    cljn_gc_force();
    return 0;
}

/* Fake jvm_hooks.collection for #600: count is 7, get misses, `contains?` is
 * unsupported. */
static Value fake_java_collection(int op, void *ref, Value key, Value not_found) {
    (void)ref;
    (void)key;
    if (op == JAVA_COUNT) return MK_FIX(7);
    return op == JAVA_GET ? not_found : MNODEKEY;
}

/* Run `(contains? v 1)` under a test handler; returns the thrown value. */
static Value java_contains_error(Value v) {
    Handler h;
    h.prev = handler_top;
    h.saved_sp = gc_sp;
    h.saved_gc_disabled = gc_disabled;
    if (setjmp(h.env) != 0) {
        try_restore(&h);
        return exception_value;
    }
    handler_top = &h;
    (void)cljn_contains(v, MK_FIX(1));
    handler_top = h.prev;
    return NIL;
}

/* #600: count, get and contains? reach the bridge only for a Java handle, the
 * not-found value comes back unchanged, and an unsupported interface throws. */
static int test_java_collections_delegate_to_the_bridge(void) {
    JvmBridgeHooks saved = jvm_hooks;
    jvm_hooks.class_name = fake_java_class_name;
    jvm_hooks.collection = fake_java_collection;
    Value base = cljn_gc_enter(2);
    JavaHandle *handle = (JavaHandle *)obj_alloc(sizeof(JavaHandle), T_JAVA);
    handle->ref = NULL;
    cljn_gc_set(base, (Value)handle);
    Value h = (Value)handle;
    CHECK(cljn_count(h) == MK_FIX(7));
    CHECK(cljn_get(h, MK_FIX(1)) == NIL);
    CHECK(cljn_get_or(h, MK_FIX(1), MK_FIX(9)) == MK_FIX(9));
    CHECK(cljn_get_or(cljn_vec_empty(), MK_FIX(1), MK_FIX(9)) == MK_FIX(9));
    CHECK(cljn_contains(MK_FIX(1), MK_FIX(1)) == FALSEV);
    Value error = java_contains_error(h);
    cljn_gc_set(base + 1, error);
    gc_disabled++;
    CHECK(map_text_is(error, "op", "contains?"));
    gc_disabled--;
    jvm_hooks = saved;
    cljn_gc_leave(base);
    cljn_gc_force();
    return 0;
}

/* Fake jvm_hooks.items for #599: a handle whose ref is non-NULL iterates
 * 1, 2, 3 (`limit` of them when not negative); the others are not Iterable. */
static Value fake_java_items(void *ref, long limit) {
    if (!ref) return MNODEKEY;
    Value list = EMPTY;
    long n = limit < 0 || limit > 3 ? 3 : limit;
    gc_disabled++; /* fixnums need no rooting; the list is built without GC */
    for (long i = n; i >= 1; i--) list = cljn_cons(MK_FIX(i), list);
    gc_disabled--;
    return list;
}

/* #599: first and rest of an Iterable handle read its items through the
 * bridge; first asks for one item only. */
static int test_java_iterables_are_sequences(void) {
    JvmBridgeHooks saved = jvm_hooks;
    jvm_hooks.items = fake_java_items;
    Value base = cljn_gc_enter(2);
    JavaHandle *handle = (JavaHandle *)obj_alloc(sizeof(JavaHandle), T_JAVA);
    handle->ref = &saved;
    cljn_gc_set(base, (Value)handle);
    CHECK(cljn_first((Value)handle) == MK_FIX(1));
    Value rest = cljn_rest((Value)handle);
    cljn_gc_set(base + 1, rest);
    CHECK(cljn_count(rest) == MK_FIX(2) && cljn_first(rest) == MK_FIX(2));
    handle->ref = NULL;
    jvm_hooks = saved;
    cljn_gc_leave(base);
    cljn_gc_force();
    return 0;
}

/* Fake jvm_hooks.relate for #601: counts its calls; everything is equal and
 * identical, hashes to 42 and orders first. */
static int fake_java_relations;
static int64_t fake_java_relate(int op, Value a, Value b) {
    (void)a;
    (void)b;
    fake_java_relations++;
    return op == JAVA_HASH ? 42 : op == JAVA_COMPARE ? -1 : 1;
}

/* #601: =, identical?, hashing and compare consult the bridge when a handle is
 * involved, and never for two native values. */
static int test_java_relations_reach_the_bridge_only_for_handles(void) {
    JvmBridgeHooks saved = jvm_hooks;
    jvm_hooks.relate = fake_java_relate;
    Value base = cljn_gc_enter(2);
    for (int i = 0; i < 2; i++) {
        JavaHandle *handle = (JavaHandle *)obj_alloc(sizeof(JavaHandle), T_JAVA);
        handle->ref = NULL;
        cljn_gc_set(base + i, (Value)handle);
    }
    Value a = gc_stack[base], b = gc_stack[base + 1];
    CHECK(cljn_equal_raw(MK_FIX(1), MK_FIX(2)) == 0 && cljn_identical(MK_FIX(1), MK_FIX(2)) == FALSEV);
    CHECK(cljn_hash(MK_FIX(1)) != 42 && compare_raw(MK_FIX(1), MK_FIX(2)) == -1);
    CHECK(fake_java_relations == 0);
    CHECK(cljn_equal_raw(a, b) == 1 && cljn_equal_raw(MK_FIX(5), a) == 1);
    CHECK(cljn_identical(a, b) == TRUEV && cljn_identical(a, MK_FIX(5)) == FALSEV);
    CHECK(cljn_hash(a) == 42 && compare_raw(MK_FIX(9), a) == -1);
    CHECK(fake_java_relations == 5);
    jvm_hooks = saved;
    cljn_gc_leave(base);
    cljn_gc_force();
    return 0;
}

/* `cljn_bit_and` (#859) ANDs tagged fixnums as two's-complement integers, at
 * the fixnum boundaries too, and widens Bytes to Longs. */
static int test_bit_and_on_tagged_fixnums(void) {
    CHECK(FIX(cljn_bit_and(MK_FIX(12), MK_FIX(10))) == 8);
    CHECK(FIX(cljn_bit_and(MK_FIX(-2), MK_FIX(-3))) == -4);
    CHECK(FIX(cljn_bit_and(MK_FIX(-1), MK_FIX(42))) == 42);
    CHECK(FIX(cljn_bit_and(MK_FIX(FIXNUM_MIN), MK_FIX(-1))) == FIXNUM_MIN);
    CHECK(FIX(cljn_bit_and(MK_FIX(FIXNUM_MAX), MK_FIX(-1))) == FIXNUM_MAX);
    CHECK(FIX(cljn_bit_and(MK_FIX(FIXNUM_MIN), MK_FIX(FIXNUM_MAX))) == 0);
    CHECK(IS_FIX(cljn_bit_and(cljn_unchecked_byte(MK_FIX(-1)), MK_FIX(255))));
    CHECK(FIX(cljn_bit_and(cljn_unchecked_byte(MK_FIX(-1)), MK_FIX(255))) == 255);
    return 0;
}

/* The int64 value of the Long that `cljn_bits` gives for `op`, `x` and `y`. */
static int64_t bits_of(int op, int64_t x, int64_t y) {
    return num_int64(cljn_bits(MK_FIX(op), num_long(x), num_long(y)));
}

/* The thrown value of `cast` on `v`, or NIL when it returns. */
static Value cast_error(Value (*cast)(Value), Value v) {
    Handler h;
    h.prev = handler_top;
    h.saved_sp = gc_sp;
    h.saved_gc_disabled = gc_disabled;
    if (setjmp(h.env) != 0) {
        try_restore(&h);
        return exception_value;
    }
    handler_top = &h;
    (void)cast(v);
    handler_top = h.prev;
    return NIL;
}

/* Whether `cast` on `v` throws a host exception whose message is `message`. */
static int cast_throws(Value (*cast)(Value), Value v, const char *message) {
    Value error = cast_error(cast, v);
    return error != NIL && str_text_is(((HostObject *)error)->slots[0], message);
}

/* `cljn_bits` (#890) works on the full 64-bit two's complement, keeps the low
 * six bits of a shift distance and needs no undefined C shift. */
static int test_long_bits_cover_the_64_bit_range(void) {
    CHECK(bits_of(BITS_XOR, INT64_MIN, -1) == INT64_MAX);
    CHECK(bits_of(BITS_OR, INT64_MIN, 1) == INT64_MIN + 1);
    CHECK(bits_of(BITS_AND_NOT, -1, INT64_MAX) == INT64_MIN);
    CHECK(bits_of(BITS_NOT, INT64_MAX, 0) == INT64_MIN);
    CHECK(bits_of(BITS_SHIFT_LEFT, 1, 63) == INT64_MIN);
    CHECK(bits_of(BITS_SHIFT_LEFT, 1, 64) == 1 && bits_of(BITS_SHIFT_LEFT, 1, -1) == INT64_MIN);
    CHECK(bits_of(BITS_SHIFT_RIGHT, INT64_MIN, 63) == -1 && bits_of(BITS_SHIFT_RIGHT, -1, 0) == -1);
    CHECK(bits_of(BITS_UNSIGNED_SHIFT_RIGHT, -1, 1) == INT64_MAX);
    CHECK(bits_of(BITS_UNSIGNED_SHIFT_RIGHT, INT64_MIN, 63) == 1);
    CHECK(bits_of(BITS_SET, 0, 63) == INT64_MIN && bits_of(BITS_CLEAR, -1, 63) == INT64_MAX);
    CHECK(bits_of(BITS_FLIP, INT64_MIN, 63) == 0);
    CHECK(cljn_bits(MK_FIX(BITS_TEST), num_long(INT64_MIN), MK_FIX(63)) == TRUEV);
    CHECK(cljn_bits(MK_FIX(BITS_TEST), MK_FIX(1), MK_FIX(65)) == FALSEV);
    CHECK(num_int64(cljn_bit_and(num_long(INT64_MIN), MK_FIX(-1))) == INT64_MIN);
    CHECK(num_int64(cljn_bits(MK_FIX(BITS_OR), cljn_unchecked_byte(MK_FIX(-1)), MK_FIX(0))) == -1);
    CHECK(bits_count(0) == 0 && bits_count(UINT64_MAX) == 64 && bits_count(UINT64_C(1) << 63) == 1);
    CHECK(bits_leading_zeros(0) == 64 && bits_leading_zeros(1) == 63 && bits_leading_zeros(UINT64_MAX) == 0);
    CHECK(bits_trailing_zeros(0) == 64 && bits_trailing_zeros(1) == 0);
    CHECK(bits_trailing_zeros(UINT64_C(1) << 63) == 63);
    CHECK(bits_reverse(1) == UINT64_C(1) << 63 && bits_reverse(UINT64_MAX) == UINT64_MAX);
    CHECK(bits_of(BITS_REVERSE, INT64_MAX, 0) == -2 && bits_of(BITS_BIT_COUNT, -1, 0) == 64);
    CHECK(cljn_bits(MK_FIX(BITS_LEADING_ZEROS), MK_FIX(0), NIL) == MK_FIX(64));
    return 0;
}

/* The wrapping operations of the `unchecked-*` family (#1076) compute modulo
 * 2^64 without signed overflow in C. */
static int test_wrapping_arithmetic_wraps_around_64_bits(void) {
    CHECK(bits_of(BITS_WRAPPING_ADD, INT64_MAX, 1) == INT64_MIN);
    CHECK(bits_of(BITS_WRAPPING_ADD, 1, 2) == 3);
    CHECK(bits_of(BITS_WRAPPING_SUBTRACT, INT64_MIN, 1) == INT64_MAX);
    CHECK(bits_of(BITS_WRAPPING_SUBTRACT, 0, INT64_MIN) == INT64_MIN);
    CHECK(bits_of(BITS_WRAPPING_MULTIPLY, 3, INT64_C(-4658895280553007687)) == INT64_C(4470058232050528555));
    CHECK(bits_of(BITS_WRAPPING_MULTIPLY, INT64_MAX, 2) == -2);
    return 0;
}

/* `long`, `int`, `unchecked-long` and `unchecked-int` (#890) follow
 * clojure.lang.RT: range exceptions, NaN as 0 and saturating doubles. */
static int test_long_coercions_follow_clojure_rt(void) {
    Value base = cljn_gc_enter(2);
    CHECK(num_int64(cljn_long(mk_float(9.2e18))) == INT64_C(9200000000000000000));
    CHECK(cljn_long(mk_float(-3.9)) == MK_FIX(-3) && cljn_long(mk_float(NAN)) == MK_FIX(0));
    CHECK(cast_throws(cljn_long, mk_float(1e19), "Value out of range for long: 1.0E19"));
    CHECK(cast_throws(cljn_long, mk_float(-INFINITY), "Value out of range for long: -Infinity"));
    CHECK(num_int64(cljn_long(mk_float(9223372036854775808.0))) == INT64_MAX);
    CHECK(cljn_int(MK_FIX(INT32_MIN)) == MK_FIX(INT32_MIN) && cljn_int(mk_float(3.9)) == MK_FIX(3));
    CHECK(cast_throws(cljn_int, MK_FIX((intptr_t)INT32_MAX + 1), "integer overflow"));
    CHECK(cast_throws(cljn_int, num_long(INT64_MIN), "integer overflow"));
    Value big = bigint_of("18446744073709551617", 0);
    cljn_gc_set(base + 1, big);
    CHECK(cljn_unchecked_long(big) == MK_FIX(1) && cljn_unchecked_int(big) == MK_FIX(1));
    CHECK(num_int64(cljn_unchecked_long(mk_float(1e19))) == INT64_MAX);
    CHECK(num_int64(cljn_unchecked_long(mk_float(-INFINITY))) == INT64_MIN);
    CHECK(cljn_unchecked_int(MK_FIX(INT64_C(3000000000))) == MK_FIX(INT64_C(-1294967296)));
    CHECK(cljn_unchecked_int(num_long(INT64_MAX)) == MK_FIX(-1));
    CHECK(cljn_unchecked_int(mk_float(3.7e9)) == MK_FIX(INT32_MAX));
    CHECK(cljn_unchecked_int(mk_float(NAN)) == MK_FIX(0));
    cljn_gc_leave(base);
    return 0;
}

/* `Thread/sleep` (#606) returns at once for zero and waits at least the
 * requested milliseconds otherwise. */
static int test_process_sleep_waits_the_requested_time(void) {
    int64_t start = java_nano_time();
    proc_sleep_millis(0);
    CHECK(cljn_process_control(MK_FIX(PROC_SLEEP), MK_FIX(5), NIL) == NIL);
    CHECK(java_nano_time() - start >= 5 * PROC_NANOS_PER_MILLI);
    return 0;
}

/* ADR-0032 (#1381): a binary that requires POPCNT refuses a CPU whose CPUID
 * leaf 1 ECX lacks it, naming the extension, and starts without it otherwise. */
static int test_isa_check_refuses_a_cpu_without_popcnt(void) {
    FILE *out = tmpfile();
    CHECK(out != NULL);
    CHECK(isa_check(out, CPUID1_ECX_POPCNT | 1u, CPUID1_ECX_POPCNT) == 0);
    CHECK(isa_check(out, 0, 0) == 0);
    CHECK(ftell(out) == 0);
    CHECK(isa_check(out, 1u, CPUID1_ECX_POPCNT) != 0);
    char message[256] = {0};
    rewind(out);
    CHECK(fread(message, 1, sizeof message - 1, out) > 0);
    fclose(out);
    CHECK(strstr(message, "erro: ") == message);
    CHECK(strstr(message, "POPCNT") != NULL);
    return 0;
}

int main(void) {
    CHECK(test_runtime_starts_without_module_registrations() == 0);
    CHECK(test_tagged_values_and_truthiness() == 0);
    CHECK(test_process_sleep_waits_the_requested_time() == 0);
    CHECK(test_bit_and_on_tagged_fixnums() == 0);
    CHECK(test_symbol_of_a_var_is_its_qualified_name() == 0);
    CHECK(test_long_bits_cover_the_64_bit_range() == 0);
    CHECK(test_wrapping_arithmetic_wraps_around_64_bits() == 0);
    CHECK(test_long_coercions_follow_clojure_rt() == 0);
    CHECK(test_java_handle_failures_are_catchable() == 0);
    CHECK(test_java_collections_delegate_to_the_bridge() == 0);
    CHECK(test_java_iterables_are_sequences() == 0);
    CHECK(test_java_relations_reach_the_bridge_only_for_handles() == 0);
    CHECK(test_shadow_stack_frames() == 0);
    CHECK(test_allocator_reuses_swept_small_objects() == 0);
    CHECK(test_heap_bitmaps_mark_and_free_the_right_objects() == 0);
    CHECK(test_collection_frees_dead_slots_into_their_class() == 0);
    CHECK(test_dead_finalizable_object_is_finalized_by_next_collection() == 0);
    CHECK(test_string_buffer_appends_blocks() == 0);
    CHECK(test_http_serialize_allocates_only_its_result() == 0);
    CHECK(test_http_response_render_has_exact_size() == 0);
    CHECK(test_gc_budget_is_spent_by_objects_or_bytes() == 0);
    CHECK(test_gc_budget_scales_with_the_live_heap() == 0);
    CHECK(test_gc_budgets_scale_with_live_objects_and_bytes() == 0);
    CHECK(test_gc_marked_bytes_scale_the_byte_budget() == 0);
    CHECK(test_gc_mode_budget_routes_inline_allocation() == 0);
    CHECK(test_runtime_double_fast_path() == 0);
    CHECK(test_large_garbage_triggers_collection_by_bytes() == 0);
    CHECK(test_gc_marks_cycles_and_reclaims_them() == 0);
    CHECK(test_gc_root_markers_register_once_and_run_each_collection() == 0);
    CHECK(test_multimethods_register_their_roots() == 0);
    CHECK(test_multimethods_without_an_exact_method_ask_the_isa_hook() == 0);
    CHECK(test_vector_trie_boundaries_and_persistence() == 0);
    CHECK(test_vec_of_fills_one_tail() == 0);
    CHECK(test_subvec_copies_the_range() == 0);
    CHECK(test_symbol_hash_is_cached() == 0);
    CHECK(test_records_keep_their_fields_in_slots() == 0);
    CHECK(test_full_hamt_nodes_live_in_slabs() == 0);
    CHECK(test_empty_slabs_return_to_the_system() == 0);
    CHECK(test_recycled_slabs_are_not_remapped() == 0);
    CHECK(test_slabs_of_young_garbage_stay_in_their_class() == 0);
    CHECK(test_persistent_vector_metadata() == 0);
    CHECK(test_hamt_promotion_update_and_removal() == 0);
    CHECK(test_sorted_map_llrb_invariants() == 0);
    CHECK(test_exception_unwind_restores_runtime_state() == 0);
    CHECK(test_string_utf16_units() == 0);
    CHECK(test_string_unit_cache() == 0);
    CHECK(test_string_trim_rules() == 0);
    CHECK(test_to_str_reuses_an_existing_string() == 0);
    CHECK(test_str_concat_joins_surrogates_at_the_seam() == 0);
    CHECK(test_listener_queues_more_than_sixteen_handshakes() == 0);
    CHECK(test_http_keep_alive_rules() == 0);
    CHECK(test_http_decimal_digits_match_printf() == 0);
    CHECK(test_http_conns_register_clients_once() == 0);
    CHECK(test_http_conns_reuse_the_response_buffer() == 0);
    CHECK(test_server_keeps_connections_open() == 0);
    CHECK(test_server_open_collects_startup_garbage() == 0);
    CHECK(test_const_cache_keeps_sparse_registered_constants() == 0);
    CHECK(test_server_drops_truncated_and_skips_idle_clients() == 0);
    CHECK(test_server_open_host_binds_the_requested_address() == 0);
    CHECK(test_http_response_multi_value_headers() == 0);
    CHECK(test_http_response_rejects_invalid_multi_value_headers() == 0);
    CHECK(test_process_stop_handler_records_signals() == 0);
    CHECK(test_format_float_rounds_shortest_digits_half_up() == 0);
    CHECK(test_collected_keywords_release_their_text() == 0);
    CHECK(test_keywords_are_interned_weakly() == 0);
    CHECK(test_keyword_table_reuses_collected_slots() == 0);
    CHECK(test_short_text_is_stored_inline() == 0);
    CHECK(test_symbol_metadata_copies_the_symbol() == 0);
    CHECK(test_set_metadata() == 0);
    CHECK(test_sorted_comparator() == 0);
    CHECK(test_protocol_lookup_cache() == 0);
    CHECK(test_protocol_cache_keeps_two_keys_of_one_set() == 0);
    CHECK(test_capability_finds_the_method_of_a_reified_class() == 0);
    CHECK(test_map_entry_is_a_marked_vector() == 0);
    CHECK(test_stack_guard_maps_scan() == 0);
    CHECK(test_stack_guard() == 0);
    CHECK(test_list_metadata_copies_the_first_cell() == 0);
    CHECK(test_sweep_finalizes_only_owning_types() == 0);
    CHECK(test_sweep_skips_finalize_for_inline_text() == 0);
    CHECK(test_string_builder_appends_and_grows() == 0);
    CHECK(test_string_builder_edits_utf16() == 0);
    CHECK(test_throwing_catch_runs_finally() == 0);
    CHECK(test_non_function_calls_throw_through_the_hook() == 0);
    CHECK(test_missing_protocol_methods_throw_through_the_hook() == 0);
    CHECK(test_seq_coercion_of_a_non_seqable_throws_through_the_hook() == 0);
    CHECK(test_apply_spreads_a_string_through_seq() == 0);
    CHECK(test_non_number_operands_throw_through_the_cast_hook() == 0);
    CHECK(test_wrong_arity_calls_throw_through_the_arity_hook() == 0);
    CHECK(test_construction_makes_keys_unique() == 0);
    CHECK(test_readers_report_their_jvm_class() == 0);
    CHECK(test_hasheq_matches_the_jvm() == 0);
    CHECK(test_collection_hash_is_the_jvm_hasheq() == 0);
    CHECK(test_hamt_order_key_follows_the_trie() == 0);
    CHECK(test_flat_set_iterates_in_jvm_order() == 0);
    CHECK(test_wrong_receivers_throw_through_the_hooks() == 0);
    CHECK(test_map_metadata_follows_updates() == 0);
    CHECK(test_host_objects_keep_slots_and_print() == 0);
    CHECK(test_host_objects_hold_every_field_in_a_slot() == 0);
    CHECK(test_embedded_resource_slurps_its_content() == 0);
    CHECK(test_char_and_short_arrays_are_native_arrays() == 0);
    CHECK(test_refs_have_the_ideref_type_key() == 0);
    CHECK(test_class_symbols_have_the_class_protocol_key() == 0);
    CHECK(test_multi_record_finds_the_number_of_its_function() == 0);
    CHECK(test_string_writer_and_file_values() == 0);
    CHECK(test_direct_print_method_is_readable() == 0);
    CHECK(test_infinite_repeat_is_its_own_rest() == 0);
    CHECK(test_class_hierarchy_isa_and_codes() == 0);
    CHECK(test_protocol_dispatch_reaches_the_nearest_ancestor() == 0);
    CHECK(test_print_modes_quote_strings_and_name_chars() == 0);
    CHECK(test_atomic_long_slot_writes() == 0);
    CHECK(test_identity_of_values() == 0);
    CHECK(test_thread_prints_as_object() == 0);
    CHECK(test_persistent_queue_conj_and_seq() == 0);
    CHECK(test_var_prints_its_qualified_name() == 0);
    CHECK(test_special_doubles_print_like_the_jvm() == 0);
    CHECK(test_doubles_take_the_jdk_text() == 0);
    CHECK(test_namespace_maps_lift_a_shared_namespace() == 0);
    CHECK(test_namespace_maps_nest_but_skip_record_bodies() == 0);
    CHECK(test_reader_separators_decode_utf8() == 0);
    CHECK(test_reader_symbol_spellings() == 0);
    CHECK(test_process_run_captures_output_and_start_errors() == 0);
    CHECK(test_reader_integer_range_is_checked() == 0);
    CHECK(test_reader_namespaced_maps() == 0);
    CHECK(test_reader_nesting_is_bounded() == 0);
    CHECK(test_empty_names_compare_equal() == 0);
    CHECK(test_uuid_host_objects_compare_by_text() == 0);
    CHECK(test_tagged_literals_are_values() == 0);
    CHECK(test_reader_conditionals_are_values() == 0);
    CHECK(test_reader_calls_the_tag_callback() == 0);
    CHECK(test_instants_compare_and_print_by_millis() == 0);
    CHECK(test_uuid_v4_format_sets_version_and_variant() == 0);
    CHECK(test_random_uuid_is_canonical_and_fresh() == 0);
    CHECK(test_uuid_parse_canonicalizes_like_the_jdk() == 0);
    CHECK(test_uuid_parse_rejects_with_jvm_messages() == 0);
    CHECK(test_top_level_str_skips_the_print_hook() == 0);
    CHECK(test_boxed_longs_normalize_compare_and_print() == 0);
    CHECK(test_compare_of_text_returns_the_compare_to_value() == 0);
    CHECK(test_boxed_long_arithmetic_crosses_the_fixnum_edge() == 0);
    CHECK(test_bigint_limb_algorithms_carry_borrow_and_multiply() == 0);
    CHECK(test_bigint_values_compare_hash_print_and_survive_gc() == 0);
    CHECK(test_bigint_division_corrects_estimates_and_floors_mod() == 0);
    CHECK(test_integer_text_in_every_radix() == 0);
    CHECK(test_bigint_conversions_round_and_range_check() == 0);
    CHECK(test_promoting_arithmetic_and_double_integers() == 0);
    CHECK(test_math_statics_follow_java_special_cases() == 0);
    CHECK(test_ratio_reduces_compares_and_rounds_like_the_jvm() == 0);
    CHECK(test_bigdec_scales_compares_and_prints_like_the_jvm() == 0);
    CHECK(test_bigdec_hash_is_the_jvm_hasheq() == 0);
    CHECK(test_records_are_maps_for_map_p_and_conj() == 0);
    CHECK(test_numeric_zero_predicate() == 0);
    CHECK(test_seq_conversion() == 0);
    CHECK(test_lazy_constructor() == 0);
    CHECK(test_lazy_filter_cursor() == 0);
    CHECK(test_lazy_range_chunks() == 0);
    CHECK(test_isa_check_refuses_a_cpu_without_popcnt() == 0);
    puts("runtime C unit tests: ok");
    return 0;
}
