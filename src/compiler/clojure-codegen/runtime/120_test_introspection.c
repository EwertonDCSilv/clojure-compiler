
/*
 * Test-only GC introspection ABI.
 *
 * These functions expose collector state to the C harness and are not emitted
 * as language primitives.
 */
/* Return the number of heap objects alive as of the last collection plus those
 * allocated since (heap_live_objects, #1316). O(slab bitmap words). */
long cljn_gc_live_objects(void) { return heap_live_objects(); }
/* Force a complete collection immediately, sweeping every slab at once so that
 * each dead object is finalized and freed before it returns (#1316). */
void cljn_gc_force(void) {
    gc_collect();
    heap_sweep_all();
}
