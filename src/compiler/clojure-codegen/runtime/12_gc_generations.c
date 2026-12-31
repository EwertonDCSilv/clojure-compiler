/*
 * Generations of the non-moving heap (ADR-0035, #1173, #1174).
 *
 * Responsibility: which objects a collection must trace. An object is young
 * from its allocation until the first collection it survives, and old after:
 * marks are sticky (11_gc_heap.c), so an old object is one whose mark is set
 * outside a collection. A minor collection keeps the marks, so its marking
 * stops at old objects; it reaches the young ones from the roots and from the
 * old objects written since the previous collection, which the write barrier
 * (GC_WRITE, 00_types.c) recorded in the card bytes of their slabs or in the
 * OBJ_DIRTY flag of a direct allocation. A major collection clears every mark
 * and card first and traces the whole heap.
 *
 * CLJN_GC_VERIFY checks the barrier: after the minor marking it marks the heap
 * again from scratch and stops the program, naming the object, when the full
 * mark reaches an object the minor marking missed.
 *
 * INVARIANT: outside a collection every old object that holds a young one is
 * on a dirty card or flagged OBJ_DIRTY.
 * GC: no function here allocates on the GC heap; all run inside a collection.
 * ABI: none.
 */

/* Clear every mark of every slab and the flags of every direct allocation, so
 * the next marking traces the whole heap. The cards stay: a card dirtied
 * before a major collection makes the next minor one re-trace the old objects
 * on it, which is redundant but safe, and leaving them keeps the cards' page
 * of a slab no minor collection scanned untouched. O(bitmap words). */
static void heap_clear_marks(void) {
    for (unsigned c = 1; c < NSZC; c++) {
        for (HeapSlab *s = heap_slabs[c]; s; s = s->next) {
            size_t words = (s->limit + 63) / 64;
            for (size_t w = 0; w < words; w++) {
                *heap_mark_word(s, w) = 0;
            }
        }
    }
    for (Obj *o = heap_large; o; o = o->next_all) {
        o->mark &= OBJ_SNAP; /* a verification snapshot survives the clearing */
    }
}

/* Trace the children of old object `o` again: clear its mark and mark it, so
 * gc_mark follows its fields and stops at the old objects they reach. */
static void gc_retrace(Obj *o) {
    gc_retraced_objects++;
    gc_retraced_granules += o->szc;
    if (o->szc == 0) {
        o->mark &= (uint8_t)~OBJ_MARK;
    } else {
        size_t g = heap_granule_of(o);
        *heap_mark_word(heap_slab_of(o), g / 64) &= ~((uint64_t)1 << (g % 64));
    }
    gc_mark((Value)o);
}

/* Re-trace the old objects that start in card `card` of slab `s`, the
 * allocated and marked ones of its HEAP_CARD_GRANULES granules. */
static void heap_trace_card(HeapSlab *s, size_t card) {
    size_t g0 = card * HEAP_CARD_GRANULES;
    size_t w = g0 / 64;
    uint64_t half = (((uint64_t)1 << HEAP_CARD_GRANULES) - 1) << (g0 % 64);
    uint64_t old = *heap_alloc_word(s, w) & *heap_mark_word(s, w) & half;
    while (old) {
        size_t g = w * 64 + (size_t)__builtin_ctzll(old);
        old &= old - 1;
        gc_retrace(heap_object_at(s, g));
    }
}

/* Re-trace the old objects of the dirty cards among the eight from `base` of
 * slab `s` and clean them. */
static void heap_trace_eight_cards(HeapSlab *s, size_t base) {
    for (size_t card = base; card < base + sizeof(uint64_t); card++) {
        if (heap_cards(s)[card]) {
            heap_cards(s)[card] = 0;
            heap_trace_card(s, card);
        }
    }
}

/* Re-trace the old objects of every dirty card of `s` and clean the cards,
 * reading eight cards at a time so clean stretches cost one load per eight.
 * O(cards in use / 8 plus the objects on dirty cards). */
static void heap_trace_dirty_slab(HeapSlab *s) {
    size_t used = ((size_t)s->limit * SZC_GRAN + GC_CARD_BYTES - 1) / GC_CARD_BYTES;
    for (size_t base = 0; base < used; base += sizeof(uint64_t)) {
        uint64_t eight;
        memcpy(&eight, heap_cards(s) + base, sizeof eight);
        if (eight != 0) {
            heap_trace_eight_cards(s, base);
        }
    }
}

/* Re-trace every old object written since the previous collection: those on
 * the dirty cards of every slab and the direct allocations flagged OBJ_DIRTY,
 * and clean them. Runs before the roots are marked, so a set mark still means
 * old. O(cards in use plus large objects plus the objects re-traced). */
static void heap_trace_dirty(void) {
    for (unsigned c = 1; c < NSZC; c++) {
        for (HeapSlab *s = heap_slabs[c]; s; s = s->next) {
            heap_trace_dirty_slab(s);
        }
    }
    for (Obj *o = heap_large; o; o = o->next_all) {
        if (o->mark & OBJ_DIRTY) {
            o->mark &= (uint8_t)~OBJ_DIRTY;
            if (o->mark & OBJ_MARK) {
                gc_retrace(o);
            }
        }
    }
}

/* Mark word count of every slab, the size of a verification snapshot. */
static size_t heap_mark_words(void) {
    size_t n = 0;
    for (unsigned c = 1; c < NSZC; c++) {
        for (HeapSlab *s = heap_slabs[c]; s; s = s->next) {
            n += (s->limit + 63) / 64;
        }
    }
    return n;
}

/* Copy the marks of slab `s` into `snap`, or back when `restore` is set;
 * returns the words copied. */
static size_t heap_slab_snapshot(HeapSlab *s, uint64_t *snap, int restore) {
    size_t words = (s->limit + 63) / 64;
    for (size_t w = 0; w < words; w++) {
        uint64_t *mark = heap_mark_word(s, w);
        if (restore) {
            *mark = snap[w];
        } else {
            snap[w] = *mark;
        }
    }
    return words;
}

/* Copy every mark into `snap` (heap_mark_words words, slab order), or, when
 * `restore` is set, copy `snap` back into the marks. A direct allocation keeps
 * its snapshot in its OBJ_SNAP flag. */
static void heap_snapshot(uint64_t *snap, int restore) {
    for (unsigned c = 1; c < NSZC; c++) {
        for (HeapSlab *s = heap_slabs[c]; s; s = s->next) {
            snap += heap_slab_snapshot(s, snap, restore);
        }
    }
    for (Obj *o = heap_large; o; o = o->next_all) {
        uint8_t keep = o->mark & (uint8_t)~(OBJ_MARK | OBJ_SNAP);
        int marked = restore ? (o->mark & OBJ_SNAP) != 0 : (o->mark & OBJ_MARK) != 0;
        o->mark = (uint8_t)(keep | (marked ? (restore ? OBJ_MARK : OBJ_MARK | OBJ_SNAP) : 0));
    }
}

/* Whether small object `o`, of `c` granules, holds the Value `child` in any
 * of its words. Pure. */
static int heap_object_holds(const Obj *o, unsigned c, Value child) {
    const Value *words = (const Value *)o;
    for (size_t i = 0; i < c * SZC_GRAN / sizeof(Value); i++) {
        if (words[i] == child) {
            return 1;
        }
    }
    return 0;
}

/* The type of a marked object of slab `s` that holds `child`, or 0. */
static int heap_slab_holder(HeapSlab *s, Value child) {
    unsigned c = s->granules;
    for (size_t g = s->first; g + c <= s->limit; g += c) {
        Obj *o = heap_object_at(s, g);
        if (heap_is_marked(o) && heap_object_holds(o, c, child)) {
            return o->type;
        }
    }
    return 0;
}

/* The type of a small object marked now whose memory holds `child`, the first
 * found, or 0: a diagnostic of a missed barrier. O(marked heap). */
static int heap_find_holder(Value child) {
    for (unsigned c = 1; c < NSZC; c++) {
        for (HeapSlab *s = heap_slabs[c]; s; s = s->next) {
            int type = heap_slab_holder(s, child);
            if (type != 0) {
                return type;
            }
        }
    }
    return 0;
}

/* Report object `o`, marked by the full mark and missed by the minor one. */
static void gc_report_missed(Obj *o) {
    fprintf(stderr, "erro: CLJN_GC_VERIFY: objeto jovem do tipo %d sem barreira de escrita (guardado num objeto do tipo %d)\n",
            o->type, heap_find_holder((Value)o));
}

/* Count the objects of slab `s` marked now but unmarked in `snap`, its part
 * of the snapshot, reporting them while `*missed` stays below four; returns
 * the snapshot words of the slab. */
static size_t heap_slab_missed(HeapSlab *s, const uint64_t *snap, size_t *missed) {
    size_t words = (s->limit + 63) / 64;
    for (size_t w = 0; w < words; w++) {
        for (uint64_t lost = *heap_mark_word(s, w) & ~snap[w]; lost; lost &= lost - 1) {
            if ((*missed)++ < 4) {
                gc_report_missed(heap_object_at(s, w * 64 + (size_t)__builtin_ctzll(lost)));
            }
        }
    }
    return words;
}

/* Count the objects marked now but unmarked in `snap`, reporting the first
 * few. O(bitmap words plus large objects). */
static size_t heap_snapshot_missed(const uint64_t *snap) {
    size_t missed = 0;
    for (unsigned c = 1; c < NSZC; c++) {
        for (HeapSlab *s = heap_slabs[c]; s; s = s->next) {
            snap += heap_slab_missed(s, snap, &missed);
        }
    }
    for (Obj *o = heap_large; o; o = o->next_all) {
        if ((o->mark & OBJ_MARK) && !(o->mark & OBJ_SNAP)) {
            missed++;
        }
    }
    return missed;
}

/* After a minor marking: mark the heap again from scratch and count the
 * objects reached that the minor marking missed, then restore its marks and
 * counters. Zero means the write barrier recorded every old-to-young edge.
 * O(heap). Ownership: the snapshot is a temporary malloc block. */
static size_t gc_verify_minor_marks(void) {
    size_t objects = gc_marked_objects;
    size_t granules = gc_marked_granules;
    size_t retraced = gc_retraced_objects;
    size_t retraced_granules = gc_retraced_granules;
    size_t text = gc_marked_text_bytes;
    uint64_t *snap = (uint64_t *)xalloc((heap_mark_words() + 1) * sizeof *snap);
    heap_snapshot(snap, 0);
    heap_clear_marks();
    gc_mark_roots();
    size_t missed = heap_snapshot_missed(snap);
    heap_snapshot(snap, 1);
    free(snap);
    gc_marked_objects = objects;
    gc_marked_granules = granules;
    gc_retraced_objects = retraced;
    gc_retraced_granules = retraced_granules;
    gc_marked_text_bytes = text;
    return missed;
}

/* Mark the young objects reachable from the roots and from the old objects
 * written since the previous collection; with CLJN_GC_VERIFY, stop the program
 * when a full mark reaches an object this marking missed. */
static void gc_mark_minor(void) {
    heap_trace_dirty();
    gc_mark_roots();
    if (gc_verify > 0 && gc_verify_minor_marks() != 0) {
        die("CLJN_GC_VERIFY: barreira de escrita ausente");
    }
}

/*
 * Generation policy (#1174). A major collection that keeps `live` sets the
 * heap limit to `live` plus the full-collection budget scaled by it, B
 * (gc_budget_after), as the former full collection did. A minor collection
 * then may run while the old generation stays below `live + B/3`
 * (GC_MAJOR_ROOM_DIV), and its young budget is half the room left under the
 * heap limit (GC_YOUNG_ROOM_DIV): minor collections promote garbage that only
 * a major collection frees, and with the whole room as the young budget that
 * garbage pinned the size-class slabs the young objects then needed, so the
 * resident set grew past the full collector's. A minor collection after which
 * the old generation reaches the major threshold runs the major one at the
 * same safepoint (gc_collect). The policy keeps full collections
 * while the live heap is below one base budget, where minor collections save
 * no marking, and for a streak of GC_FULL_STREAK collections after a minor
 * collection that promoted more than half of what was allocated since the
 * previous one, doubled while such minor collections end each streak.
 * Under CLJN_GC_STRESS every collection is minor but every
 * GC_STRESS_MAJOR_EVERY-th.
 */
#define GC_STRESS_MAJOR_EVERY 64
#define GC_FULL_STREAK 8      /* the first streak of full collections */
#define GC_FULL_STREAK_MAX 256 /* the longest, after repeated wasted minors */
#define GC_MAJOR_ROOM_DIV 3    /* old growth past live, in B, that makes a major due */
#define GC_YOUNG_ROOM_DIV 2    /* the share of the room a minor's young budget gets */
typedef struct {
    GcBudget old;      /* old objects and their size-class bytes */
    GcBudget limit;    /* heap limit: the last major's survivors plus B */
    GcBudget major;    /* old size from which the next collection is major */
    int generational;  /* the last major's survivors reach one base budget */
    int full_streak;   /* full collections still to take before a minor one */
    size_t collections;
    int streak_len;    /* length of the next streak; below GC_FULL_STREAK means GC_FULL_STREAK */
} GcGenerations;
/* INVARIANT: changed only by gc_policy_after_collection. */
static GcGenerations gc_gen = {{0, 0}, {GC_OBJECT_BUDGET, GC_BYTE_BUDGET}, {0, 0}, 0, 0, 0, GC_FULL_STREAK};

/* Pure policy: whether a major collection of `g` flags its survivors OBJ_OLD:
 * under stress, and when a minor collection may follow it, its old generation
 * (an upper bound of its survivors before the young ones) reaching one base
 * budget outside a streak of full collections. */
static int gc_major_sets_old(GcGenerations g, int stress) {
    int large = g.old.objects >= GC_OBJECT_BUDGET || g.old.bytes >= GC_BYTE_BUDGET;
    return stress || (large && g.full_streak <= 1);
}

/* Pure policy: `g` after a major collection that kept `live` and, when
 * `flagged`, flagged it OBJ_OLD; minor collections may follow only then. */
static GcGenerations gc_gen_after_major(GcGenerations g, GcBudget live, int flagged) {
    GcBudget b = gc_budget_after(live.objects, live.bytes);
    g.old = live;
    g.limit = (GcBudget){live.objects + b.objects, live.bytes + b.bytes};
    g.major = (GcBudget){live.objects + b.objects / GC_MAJOR_ROOM_DIV,
                         live.bytes + b.bytes / GC_MAJOR_ROOM_DIV};
    g.generational = flagged && (live.objects >= GC_OBJECT_BUDGET || live.bytes >= GC_BYTE_BUDGET);
    g.full_streak = g.full_streak > 0 ? g.full_streak - 1 : 0;
    return g;
}

/* Pure policy: `g` after a minor collection that promoted `promoted` objects
 * and bytes of the `allocated` objects allocated since the previous one. A
 * minor collection that promotes more than half starts a streak of full
 * collections, twice as long as the previous one when that one also ended in
 * such a minor collection, up to GC_FULL_STREAK_MAX, so a program whose young
 * objects survive wastes O(log) minor collections, not one per streak. */
static GcGenerations gc_gen_after_minor(GcGenerations g, GcBudget promoted, size_t allocated) {
    g.old = (GcBudget){g.old.objects + promoted.objects, g.old.bytes + promoted.bytes};
    int len = g.streak_len < GC_FULL_STREAK ? GC_FULL_STREAK : g.streak_len;
    if (promoted.objects * 2 > allocated) {
        g.full_streak = len;
        g.streak_len = len * 2 > GC_FULL_STREAK_MAX ? GC_FULL_STREAK_MAX : len * 2;
    } else {
        g.streak_len = GC_FULL_STREAK;
    }
    return g;
}

/* Pure policy: the young budget of `g`, the room under its heap limit, of
 * which a minor collection gets 1/GC_YOUNG_ROOM_DIV; at least one object and
 * byte. */
static GcBudget gc_gen_young_budget(GcGenerations g) {
    size_t objects = g.limit.objects > g.old.objects ? g.limit.objects - g.old.objects : 1;
    size_t bytes = g.limit.bytes > g.old.bytes ? g.limit.bytes - g.old.bytes : 1;
    if (g.generational && g.full_streak == 0) {
        objects = objects > GC_YOUNG_ROOM_DIV ? objects / GC_YOUNG_ROOM_DIV : 1;
        bytes = bytes > GC_YOUNG_ROOM_DIV ? bytes / GC_YOUNG_ROOM_DIV : 1;
    }
    return (GcBudget){objects, bytes};
}

/* Pure policy: whether the next collection of `g` is major. */
static int gc_major_due(GcGenerations g, int stress) {
    if (stress) {
        return (g.collections + 1) % GC_STRESS_MAJOR_EVERY == 0;
    }
    if (!g.generational || g.full_streak > 0) {
        return 1;
    }
    return g.old.objects >= g.major.objects || g.old.bytes >= g.major.bytes;
}

/* A minor collection: mark the young objects that survive and sweep the dead
 * young ones; the survivors become old. Old garbage waits for a major one. */
static void gc_collect_minor(void) {
    gc_mark_sets_old = 1;
    gc_mark_minor();
    gc_finish_collection(0);
}

/* A major collection: clear every mark, unless the previous sweep did, mark
 * the whole heap from the roots and sweep every dead object. */
static void gc_collect_major(void) {
    gc_mark_sets_old = gc_major_sets_old(gc_gen, gc_stress > 0);
    if (!heap_marks_clear) {
        heap_clear_marks();
    }
    gc_mark_roots();
    gc_finish_collection(1);
}

/* Update the policy after a collection and set the young budget. Returns
 * whether the next collection is major: gc_gen changes only at a collection,
 * so gc_collect then takes one, and the sweep may clear the marks. */
static int gc_policy_after_collection(int major, size_t objects, size_t bytes, size_t allocated) {
    GcBudget marked = {objects, bytes};
    gc_gen = major ? gc_gen_after_major(gc_gen, marked, gc_mark_sets_old)
                   : gc_gen_after_minor(gc_gen, marked, allocated);
    gc_gen.collections++;
    gc_budget = gc_mode_budget(gc_gen_young_budget(gc_gen));
    return gc_major_due(gc_gen, gc_stress > 0);
}

/* The collection an allocation safepoint takes: minor, or major when the
 * policy says so (gc_major_due), also right after a minor collection that
 * makes it due, whose sweep already cleared the marks. */
static void gc_collect(void) {
    if (!gc_major_due(gc_gen, gc_stress > 0)) {
        gc_collect_minor();
        if (!gc_major_due(gc_gen, gc_stress > 0)) {
            return;
        }
    }
    gc_collect_major();
}
