# ADR-0035 — Non-moving young generation with sticky mark bits and card marking

- Status: **Proposed** (2026-12-29). Merging the delivery PR of #1169 accepts this
  document. Accepting it changes no collector behavior; #1173 and #1174 implement it
  behind the gates below.
- Date: 2026-12-29
- Tracking: [#1169](https://github.com/EwertonDCSilv/clojure-compiler/issues/1169)
  (memory ADR, C1) under epic
  [#1157](https://github.com/EwertonDCSilv/clojure-compiler/issues/1157); implemented by
  [#1173](https://github.com/EwertonDCSilv/clojure-compiler/issues/1173) (card barrier),
  [#1174](https://github.com/EwertonDCSilv/clojure-compiler/issues/1174) (young generation)
  and [#1172](https://github.com/EwertonDCSilv/clojure-compiler/issues/1172) (inline
  allocation).
- Refines: [ADR-0002](0002-memory-management.md) ("generational … `[FUTURO]`"). The slab
  heap with allocation and mark bitmaps of #1316 and #1372 is the first decision #1169
  asked for, and it is already implemented (`runtime/11_gc_heap.c`).

## Context

The collector (`runtime/10_gc.c`, `runtime/11_gc_heap.c`) is a precise, non-moving,
stop-the-world mark-sweep over segregated slabs. A collection starts after an
allocation budget of about one live heap (#1010, #1105), so the heap peaks near twice
its live size. Every collection marks the whole live heap again.

A prototype counted, at each collection, the marked objects that had already survived
the previous one (*old*) and those allocated since (*young*). It was built from
`eff7ae6b` with `--ir-pipeline integral` and `CLJN_GC_PROFILE=1`; the patch and raw
data are in the measurement notes of #1169. Some of the cases:

| case | CPU ms | mark ms | sweep ms | marked old | marked young | old share |
|---|---:|---:|---:|---:|---:|---:|
| rewrite-clj `extreme-wide-vector-100k` | 9091 | 4807 | 461 | 127 845 801 | 4 827 276 | 96% |
| rewrite-clj `extreme-huge-map-20k` | 2988 | 1340 | 154 | 38 539 617 | 2 845 052 | 93% |
| rewrite-clj `extreme-long-line-positions` | 2244 | 1197 | 132 | 27 357 402 | 2 648 420 | 91% |
| rewrite-clj `extreme-big-walk-60k` | 2203 | 996 | 123 | 20 420 309 | 2 138 138 | 91% |
| rewrite-clj `extreme-deep-vector-10000` | 776 | 271 | 34 | 11 898 874 | 1 059 212 | 92% |
| lisp-bench `binary-trees` | 1818 | 1030 | 135 | 20 345 009 | 1 774 719 | 92% |
| lisp-bench `browse` | 224 | 61 | 20 | 3 015 056 | 192 307 | 94% |
| lisp-bench `hmap` | 218 | 84 | 29 | 2 939 549 | 879 356 | 77% |
| lisp-bench `hof` | 403 | 77 | 29 | 5 181 206 | 12 933 911 | 29% |
| lisp-bench `cons` | 135 | 24 | 10 | 19 687 | 7 079 452 | 0% |
| conformance `lazy-sequence-functions-million-items` | 1362 | 590 | 168 | 50 861 145 | 12 213 448 | 81% |
| conformance `lazy-concat-family-large` | 1107 | 306 | 154 | 34 821 225 | 15 501 901 | 69% |

In the cases where GC time dominates, from 81% to 96% of the marking work goes into
objects that survived the previous collection. A collection that skips old objects
would avoid that work. In `hof` and `cons`, most survivors are young, so a young
generation gains little there.

SBCL, the reference engine of the lisp-bench, collects the nursery by default and
older generations only when their own budgets are spent (*SBCL User Manual*, §7.6
"Garbage Collection", pp. 83–84: `sb-ext:gc`, `bytes-consed-between-gcs`,
`generation-bytes-consed-between-gcs`). SBCL's nursery copies objects; this runtime
cannot move them, because C code holds raw pointers across allocations.

## Decision

1. **Young generation without moving objects (sticky mark bits).**
   - A *minor* collection keeps the mark bits of old objects set and marks only young
     objects reachable from the roots and from the remembered set.
   - It sweeps only young objects: allocated, not old and unmarked.
   - Every survivor of a minor collection is promoted at once, so no age bits are
     needed.
   - A *major* collection clears every mark and is the current full collection.
2. **Card marking write barrier.**
   - Every store of a pointer into a field of an object that already existed before
     the store marks the 512-byte card that holds the field. The card table is one byte
     per card in the slab header (2048 bytes per 1 MiB slab). A large object gets one
     dirty bit in its header.
   - A minor collection scans the old objects of dirty cards and dirty large objects,
     then clears those cards.
   - The store is unconditional: one mask and one byte store, with no test of the
     target's age.
   - Stores that initialize a newly allocated object need no barrier.
   - The barrier is one runtime macro, `GC_WRITE(obj, field, value)`, plus its
     inline form in generated code. A missing barrier frees a live young object, so
     the verification below is mandatory.
3. **Policy.**
   - A minor collection runs when the young budget is spent: the current object and
     byte budgets, without scaling by the live heap.
   - A major collection runs when the old heap has grown by the current factor since
     the last major (about one live heap), so the peak heap stays at the current one
     plus one young budget. The RSS gate of D72 (no case above +3%) decides the final
     factors.
   - `CLJN_GC_STRESS=1` makes every safepoint a minor collection, and every 64th a
     major one.
4. **Verification.**
   - `CLJN_GC_VERIFY=1` runs a full mark after each minor collection. It aborts if a
     young object reachable from an old one was not marked by the minor collection,
     which detects missing barriers.
   - The conformance matrix runs under GC stress with the verifier, and
     `make test-runtime-sanitize` runs ASan over the same paths.
   - The HTTP server soak (#333) runs before merging #1174.
5. **Inline allocation (#1172)** stays a later, separate step. Generated code bumps or
   pops the free list of a fixed size class inline, sets the allocation bit and calls
   the runtime only on the slow path.
6. **Moving collection and stack maps** (#1383) are reconsidered only if one of
   these holds after #1174:
   - the minor sweep of young dead objects exceeds 20% of the GC time in a measured
     case;
   - fragmentation leaves RSS above 1.5× the live heap.
   - Either one needs precise interior pointers from the C runtime and Cranelift stack
     maps.
7. **Threads (#49).** Card marking is an idempotent byte store, safe from concurrent
   mutators. Per-thread allocation buffers and a stop-the-world handshake for both
   kinds of collection are the planned extension; none is implemented now.

## Consequences

- Every mutation point of the runtime must use `GC_WRITE`, and so must every
  generated mutation (`set!` of a mutable field, `aset` of an object array). Known
  categories:
  - transients;
  - atoms, volatiles and Var roots;
  - LazySeq, delay and promise realization;
  - chunk buffers;
  - mutable `deftype` fields;
  - host objects (`98_host_objects.c`);
  - protocol and multimethod caches that live in heap objects.
  The verifier finds a missing one.
- Old garbage survives until the next major collection, which bounds the RSS cost to
  about one young budget.
- In `cons` and `hof`, where most survivors are young, the barrier and the card scan
  can cost more than they save. D72 measures them per case before merge.
- The `Obj` header layout gains only the large-object dirty bit. The ABI of
  `cljn_alloc`, the shadow stack and the safepoints is unchanged.

## Implementation notes (#1173, #1174)

The implementation (`runtime/10_gc.c`, `11_gc_heap.c`, `12_gc_generations.c`)
departs from the decision above where measurement required it:

- **Conditional barrier.** `GC_WRITE` dirties a card only when the target is
  flagged old (`OBJ_OLD` in the `mark` byte of the header). The unconditional
  store dirtied the cards of young objects too, and each minor collection then
  re-traced the old objects that shared them.
- **Flagging.** A marking flags each object it marks `OBJ_OLD` only when a minor
  collection may follow it (`gc_mark_sets_old`), so the full collections of a
  small heap write no headers. `gc_mark` has one instance per case, so neither
  tests the flag per object.
- **Cards** are the last 2 KiB of each slab, which hold no object. Objects keep the
  addresses they had before cards existed, and the page of the cards is touched
  only once a card is dirtied or scanned.
- **Policy.**
  - Every collection is major while the last major one kept less than one base
    budget (100000 objects or 3 MiB).
  - Otherwise the young budget is half the room under the heap limit, the
    survivors of the last major collection plus the budget B they scale
    (`gc_budget_after`). A major collection runs once the old generation reaches
    those survivors plus B/3, at the same safepoint as the minor collection that
    makes it due. With the whole room as the young budget and the major at B/2,
    the D72 battery measured up to +258% RSS (rewrite-clj extremes, string-build):
    the old garbage that minor collections promote held size-class slabs, and a
    major collection that waited for a further young budget let it grow.
  - A minor collection that promotes more than half of what was allocated since
    the previous collection starts a streak of 8 full collections. The streak
    doubles, up to 256, while such minor collections end each streak.
  - When the next collection is known to be major, the sweep clears the marks, as
    the full collector did, and that collection skips its own clearing pass.
- **Stores that need no barrier** (`GC_INIT`):
  - `cljn_fn_set_free`, `cljn_set_push` and the new `cljn_map_init` fill only an
    object that generated code allocated just before, with no safepoint between.
    `cljn_map_set` keeps the barrier for runtime callers that allocate in between.
  - `node_assoc` copies nodes only inside a no-GC region.
  - Permutations of the members a flat set already holds.
  - The tail of a transient vector: every collection traces it again and dirties
    the transient's card, and a tail that leaves the transient is dirtied.
- **Header.** The `mark` byte holds `OBJ_MARK` (the mark of a direct allocation),
  `OBJ_DIRTY`, `OBJ_SNAP` (the `CLJN_GC_VERIFY` snapshot) and `OBJ_OLD`. The ABI
  gains only `cljn_map_init`.
