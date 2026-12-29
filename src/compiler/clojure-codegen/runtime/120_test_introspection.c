
/*
 * Test-only GC introspection ABI.
 *
 * These functions expose collector state to the C harness and are not emitted
 * as language primitives.
 */
/* Return the number of heap objects alive as of the last collection plus those
 * allocated since (heap_live_objects, #1316). O(slab bitmap words). */
long cljn_gc_live_objects(void) { return heap_live_objects(); }
/* Force a complete (major) collection immediately: each dead object, young or
 * old, is finalized and freed before it returns (#1316, #1372, ADR-0035). */
void cljn_gc_force(void) {
    gc_collect_major();
}
