/*
 * Generational collector harness (ADR-0035, #1173, #1174).
 *
 * One translation unit with the runtime, so the tests reach the static
 * collector internals: they check that survivors become old, that a minor
 * collection keeps the young objects an old one received through the write
 * barrier or, for a transient vector's tail, by re-tracing, that a minor
 * collection reaching the major threshold chains the major one, that
 * CLJN_GC_VERIFY detects a store that bypasses the barrier, and the pure
 * generation policy. Every test leaves the heap after a major
 * collection with its shadow-stack frame released.
 */
#define _DEFAULT_SOURCE
#include <stdint.h>
#include <stdio.h>

#include "../../runtime.c"

#define CHECK(condition)                                                        \
    do {                                                                        \
        if (!(condition)) {                                                     \
            fprintf(stderr, "CHECK falhou em %s:%d: %s\n", __FILE__, __LINE__, \
                    #condition);                                                \
            return 1;                                                           \
        }                                                                       \
    } while (0)

/* Whether the slot of small object `v` is allocated. Pure. */
static int gen_allocated(Value v) {
    Obj *o = (Obj *)v;
    size_t g = heap_granule_of(o);
    return (int)((*heap_alloc_word(heap_slab_of(o), g / 64) >> (g % 64)) & 1u);
}

/* A cons cell of fixnum `n` and the empty list, allocated without a
 * collection. GC: unrooted on return. */
static Value gen_cell(int64_t n) {
    gc_disabled++;
    Value cell = cljn_cons(MK_FIX(n), EMPTY);
    gc_disabled--;
    return cell;
}

/* A minor collection after which the policy lets minor collections follow:
 * generational, with no streak of full collections and room for any old
 * generation and young budget, so the sweep keeps the marks (gc_major_due)
 * and no allocation in a test starts a collection of its own. */
static void gen_minor(void) {
    gc_gen.generational = 1;
    gc_gen.full_streak = 0;
    gc_gen.limit = (GcBudget){SIZE_MAX / 2, SIZE_MAX / 2};
    gc_gen.major = gc_gen.limit;
    alloc_since_gc = SIZE_MAX / 4; /* no promotion rate starts a streak */
    gc_collect_minor();
}

/* A survivor of a minor collection is old: marked outside a collection; a
 * major collection frees an unreachable old object a minor one keeps. */
static int test_survivors_become_old_and_majors_free_old_garbage(void) {
    cljn_gc_force();
    Value base = cljn_gc_enter(1);
    Value cell = gen_cell(1);
    cljn_gc_set(base, cell);
    CHECK(!heap_is_marked((Obj *)cell));
    gen_minor();
    CHECK(heap_is_marked((Obj *)cell));
    cljn_gc_set(base, NIL);
    gen_minor();
    CHECK(gen_allocated(cell));
    gc_collect_major();
    CHECK(!gen_allocated(cell));
    cljn_gc_leave(base);
    return 0;
}

/* A minor collection after which the old generation reaches the major
 * threshold runs the major one at the same safepoint, which frees the old
 * garbage before allocation resumes. */
static int test_minor_reaching_the_major_threshold_chains_a_major(void) {
    int saved_stress = gc_stress;
    gc_stress = 0; /* stress picks the major collections by their count */
    cljn_gc_force();
    Value base = cljn_gc_enter(1);
    Value garbage = gen_cell(1);
    cljn_gc_set(base, garbage);
    gen_minor();
    Value young = gen_cell(2);
    cljn_gc_set(base, young);
    size_t collections = gc_gen.collections;
    gc_gen.major = (GcBudget){gc_gen.old.objects + 1, SIZE_MAX / 2};
    alloc_since_gc = SIZE_MAX / 4; /* no promotion rate starts a streak */
    gc_collect();
    CHECK(gc_gen.collections == collections + 2);
    CHECK(!gen_allocated(garbage) && gen_allocated(young));
    cljn_gc_leave(base);
    gc_stress = saved_stress;
    return 0;
}

/* reset! of an old atom to a young value dirties the atom's card, so a minor
 * collection keeps the value the atom alone references. */
static int test_minor_keeps_a_young_value_stored_in_an_old_atom(void) {
    cljn_gc_force();
    Value base = cljn_gc_enter(1);
    Value atom = cljn_ref_new(MK_FIX(0), NIL);
    cljn_gc_set(base, atom);
    gen_minor();
    CHECK(heap_is_marked((Obj *)atom));
    Value cell = gen_cell(7);
    cljn_ref_put(atom, MK_FIX(0), cell);
    gen_minor();
    CHECK(gen_allocated(cell));
    CHECK(cljn_ref_get(atom) == cell && ((Cons *)cell)->head == MK_FIX(7));
    cljn_gc_leave(base);
    cljn_gc_force();
    return 0;
}

/* conj! stores into the tail of a transient vector without a barrier: every
 * collection re-traces the tail of a live transient, and a tail conj! pushes
 * into the tree is recorded then, so a minor collection keeps every young
 * value conj!ed after the transient and its tail became old. */
static int test_minor_keeps_values_conjed_into_an_old_transient(void) {
    cljn_gc_force();
    Value base = cljn_gc_enter(2);
    cljn_gc_set(base, cljn_vec_empty());
    cljn_gc_set(base, cljn_transient(gc_stack[base])); /* the argument stays rooted */
    cljn_conj_bang(gc_stack[base], MK_FIX(0));
    gen_minor();
    CHECK(heap_is_marked((Obj *)((TVec *)gc_stack[base])->tail));
    for (int64_t i = 1; i < 3 * VWIDTH; i++) {
        cljn_gc_set(base + 1, gen_cell(i));
        cljn_conj_bang(gc_stack[base], gc_stack[base + 1]);
        if (i % 8 == 0) {
            gen_minor();
        }
    }
    cljn_gc_set(base + 1, NIL);
    gen_minor();
    for (int64_t i = 1; i < 3 * VWIDTH; i++) {
        Value cell = pv_nth((PVec *)gc_stack[base], i);
        CHECK(gen_allocated(cell) && ((Cons *)cell)->head == MK_FIX(i));
    }
    cljn_gc_leave(base);
    cljn_gc_force();
    return 0;
}

/* A barriered store into an old closure too large for a slab (a direct
 * allocation: 200 captures exceed SZC_MAX) flags it OBJ_DIRTY, so a minor
 * collection keeps the value.
 * cljn_fn_set_free itself fills only young closures (its ABI contract), so
 * the store here is the GC_WRITE a runtime mutation of the closure would use. */
static int test_minor_keeps_a_capture_of_an_old_large_closure(void) {
    cljn_gc_force();
    Value base = cljn_gc_enter(1);
    Value fn = cljn_make_fn(0, 0, (Value)200);
    cljn_gc_set(base, fn);
    CHECK(((Obj *)fn)->szc == 0);
    gen_minor();
    CHECK(heap_is_marked((Obj *)fn));
    Value cell = gen_cell(9);
    GC_WRITE(fn, ((Fn *)fn)->freev[199], cell);
    gen_minor();
    CHECK(gen_allocated(cell));
    CHECK(cljn_fn_free(fn, (Value)199) == cell);
    cljn_gc_leave(base);
    cljn_gc_force();
    return 0;
}

/* The minor marking of a collection in progress, without its own check. */
static void gen_mark_minor_unchecked(void) {
    heap_trace_dirty();
    gc_mark_roots();
}

/* Abandon the collection in progress: forget its counts and collect the
 * whole heap, which clears its marks first. */
static void gen_abandon_collection(void) {
    gc_marked_objects = 0;
    gc_marked_granules = 0;
    gc_retraced_objects = 0;
    gc_retraced_granules = 0;
    gc_collect_major();
}

/* CLJN_GC_VERIFY counts the young object an old one received by a store that
 * bypassed the barrier, and none once the holder's card is dirty. */
static int test_verify_detects_a_store_without_barrier(void) {
    cljn_gc_force();
    Value base = cljn_gc_enter(1);
    Value holder = gen_cell(0);
    cljn_gc_set(base, holder);
    gen_minor();
    Value cell = gen_cell(5);
    ((Cons *)holder)->head = cell; /* deliberately no GC_WRITE */
    gen_mark_minor_unchecked();
    FILE *saved = stderr;
    stderr = fopen("/dev/null", "w"); /* the report of the missed object */
    size_t missed = gc_verify_minor_marks();
    fclose(stderr);
    stderr = saved;
    CHECK(missed == 1);
    gen_abandon_collection();
    GC_DIRTY(holder);
    gen_mark_minor_unchecked();
    CHECK(gc_verify_minor_marks() == 0);
    gen_abandon_collection();
    cljn_gc_leave(base);
    cljn_gc_force();
    return 0;
}

/* The pure policy (#1174): a small live heap keeps full collections; a large
 * one allows minor collections while the old generation stays below a third
 * of the room, with half the room left as the young budget; a minor collection that
 * promotes more than half of its allocation brings GC_FULL_STREAK full ones;
 * a major collection flags its survivors old only when a minor one may follow;
 * under stress every 64th collection is major. */
static int test_generation_policy(void) {
    GcGenerations g = {{0, 0}, {0, 0}, {0, 0}, 0, 0, 0, 0};
    g = gc_gen_after_major(g, (GcBudget){10, 160}, 1);
    CHECK(!g.generational && gc_major_due(g, 0));
    CHECK(gc_gen_young_budget(g).objects == GC_OBJECT_BUDGET);
    GcBudget live = {2 * GC_OBJECT_BUDGET, 64};
    CHECK(!gc_gen_after_major(g, live, 0).generational);
    g = gc_gen_after_major(g, live, 1);
    GcBudget b = gc_budget_after(live.objects, live.bytes);
    CHECK(g.generational && !gc_major_due(g, 0));
    CHECK(gc_gen_young_budget(g).objects == b.objects / 2);
    g = gc_gen_after_minor(g, (GcBudget){b.objects / 4, 0}, b.objects);
    CHECK(!gc_major_due(g, 0) && g.full_streak == 0);
    CHECK(gc_gen_young_budget(g).objects == (b.objects - b.objects / 4) / 2);
    g = gc_gen_after_minor(g, (GcBudget){b.objects / 3 - b.objects / 4 - 1, 0}, b.objects);
    CHECK(!gc_major_due(g, 0));
    g = gc_gen_after_minor(g, (GcBudget){1, 0}, b.objects);
    CHECK(gc_major_due(g, 0));
    g = gc_gen_after_major(g, live, 1);
    g = gc_gen_after_minor(g, (GcBudget){60, 0}, 100);
    CHECK(g.full_streak == GC_FULL_STREAK && gc_major_due(g, 0));
    for (int i = 0; i < GC_FULL_STREAK; i++) {
        g = gc_gen_after_major(g, live, 1);
    }
    CHECK(g.full_streak == 0 && !gc_major_due(g, 0));
    g = gc_gen_after_minor(g, (GcBudget){60, 0}, 100);
    CHECK(g.full_streak == 2 * GC_FULL_STREAK); /* the minor was wasted again */
    g.full_streak = 0;
    g = gc_gen_after_minor(g, (GcBudget){10, 0}, 100);
    CHECK(g.full_streak == 0 && g.streak_len == GC_FULL_STREAK);
    g.streak_len = GC_FULL_STREAK_MAX;
    g = gc_gen_after_minor(g, (GcBudget){60, 0}, 100);
    CHECK(g.full_streak == GC_FULL_STREAK_MAX && g.streak_len == GC_FULL_STREAK_MAX);
    g.full_streak = 0;
    CHECK(gc_major_sets_old(g, 0) && gc_major_sets_old((GcGenerations){{0, 0}, {0, 0}, {0, 0}, 0, 0, 0, 0}, 1));
    CHECK(!gc_major_sets_old((GcGenerations){{10, 160}, {0, 0}, {0, 0}, 0, 0, 0, 0}, 0));
    g.collections = GC_STRESS_MAJOR_EVERY - 1;
    CHECK(gc_major_due(g, 1));
    g.collections = GC_STRESS_MAJOR_EVERY;
    CHECK(!gc_major_due(g, 1));
    return 0;
}

int main(void) {
    CHECK(test_survivors_become_old_and_majors_free_old_garbage() == 0);
    CHECK(test_minor_reaching_the_major_threshold_chains_a_major() == 0);
    CHECK(test_minor_keeps_a_young_value_stored_in_an_old_atom() == 0);
    CHECK(test_minor_keeps_a_capture_of_an_old_large_closure() == 0);
    CHECK(test_minor_keeps_values_conjed_into_an_old_transient() == 0);
    CHECK(test_verify_detects_a_store_without_barrier() == 0);
    CHECK(test_generation_policy() == 0);
    puts("runtime C generational GC tests: ok");
    return 0;
}
