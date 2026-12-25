/*
 * Segregated slab heap with lazy sweeping (#1316).
 *
 * Responsibility: the memory of heap objects. An object of at most SZC_MAX
 * bytes lives in a slab of its 16-byte size class: a HEAP_SLAB_BYTES block,
 * aligned to its size, whose header holds one allocation and one mark bit per
 * 16-byte granule, set at the granule where an object starts. A larger object
 * is a direct allocation (`szc == 0`) on the large-object list, with its mark
 * in its header. Slabs are never returned to the system.
 *
 * A collection marks (gc_mark through heap_test_and_mark), then frees every
 * allocated, unmarked object by the bitmaps, finalizing it when its type owns
 * a native resource, so such a resource is released by the collection that
 * finds its object dead (heap_after_mark). It leaves every slab unswept and
 * empties the free lists: an allocation whose free list is empty sweeps the
 * next unswept slab of its class, which returns the slab's unmarked slots to
 * that class's free list and clears its marks, before it bumps into a slab.
 * Freeing reads only the headers of dead objects, and a sweep only touches a
 * slab's bitmaps and free slots, both when its class allocates; neither
 * visits a live object. The next collection clears the marks of the slabs
 * still unswept (heap_retire_unswept). Slabs are mapped with mmap, so their
 * zeroed bitmaps cost memory only for the granules in use.
 *
 * INVARIANT: an unswept slab's mark bits are those of the last collection,
 * and an object allocated into it is marked at allocation (allocated black),
 * so its sweep returns exactly the slots free since that collection. A swept
 * slab's mark bits are all clear, and no slab holds an allocated, unmarked
 * object between a collection and the sweep of its slab.
 * INVARIANT: a free-list entry is a free slot of a slab swept in the current
 * cycle, on the list once; the free lists are emptied at every collection.
 * GC: no function here is a safepoint; heap_alloc runs after obj_alloc's.
 * ABI: none; the Obj header layout of 00_types.c is unchanged.
 */

#include <sys/mman.h>

/* Bytes of a slab, also its alignment, so `o & ~(HEAP_SLAB_BYTES - 1)` is the
 * slab of a small object. */
#define HEAP_SLAB_BYTES ((size_t)1 << 20)
/* Granules (SZC_GRAN bytes) of a slab, and 64-bit bitmap words to cover them. */
#define HEAP_GRANULES (HEAP_SLAB_BYTES / SZC_GRAN)
#define HEAP_WORDS (HEAP_GRANULES / 64)

/* A slab of one size class; its header is at its start. */
typedef struct HeapSlab {
    uint64_t alloc[HEAP_WORDS]; /* bit set at the first granule of an allocated object */
    uint64_t mark[HEAP_WORDS];  /* bit set at the first granule of a marked object */
    struct HeapSlab *next;      /* next slab of the same class, newest first */
    uint32_t granules;          /* granules per object: the size class */
    uint32_t first;             /* granule index of the first object */
    uint32_t limit;             /* granule index past the last object bumped */
    uint32_t swept;             /* whether swept since the last collection */
} HeapSlab;

/* The slabs of one size class. INVARIANT: `unswept` is null or a slab of
 * `slabs`, and every slab after it in the list is unswept too. */
typedef struct {
    HeapSlab *slabs;   /* every slab of the class, newest first */
    HeapSlab *unswept; /* next slab to sweep, or NULL when all are swept */
} HeapClass;

static HeapClass heap_classes[NSZC];
static Obj *freelist[NSZC];
static Obj *heap_large = NULL; /* direct allocations, linked by next_all */
static size_t heap_large_count = 0;

/* The slab of small object `o`. Pure. */
static HeapSlab *heap_slab_of(const Obj *o) {
    return (HeapSlab *)((uintptr_t)o & ~(uintptr_t)(HEAP_SLAB_BYTES - 1));
}
/* The granule index of `o` in its slab. Pure. */
static size_t heap_granule_of(const Obj *o) {
    return ((uintptr_t)o & (HEAP_SLAB_BYTES - 1)) / SZC_GRAN;
}
/* The object at granule `g` of slab `s`. Pure. */
static Obj *heap_object_at(HeapSlab *s, size_t g) {
    return (Obj *)((char *)s + g * SZC_GRAN);
}
/* Whether bit `g` of `bits` is set. Pure. */
static int heap_bit(const uint64_t *bits, size_t g) {
    return (int)((bits[g / 64] >> (g % 64)) & 1u);
}

/* Whether `o` was marked by the current or last collection. Pure. */
static int heap_is_marked(const Obj *o) {
    if (o->szc == 0) {
        return o->mark;
    }
    return heap_bit(heap_slab_of(o)->mark, heap_granule_of(o));
}
/* Mark `o`; returns whether it was already marked. */
static int heap_test_and_mark(Obj *o) {
    if (o->szc == 0) {
        int was = o->mark;
        o->mark = 1;
        return was;
    }
    size_t g = heap_granule_of(o);
    uint64_t *word = &heap_slab_of(o)->mark[g / 64];
    uint64_t bit = (uint64_t)1 << (g % 64);
    int was = (*word & bit) != 0;
    *word |= bit;
    return was;
}

/* Map a zeroed, HEAP_SLAB_BYTES-aligned region of HEAP_SLAB_BYTES bytes:
 * twice the size, then the misaligned head and the tail are unmapped. Its
 * pages are resident only once written, so a slab's bitmaps cost memory only
 * for the granules in use. Fatal when the mapping fails.
 * Ownership: the heap keeps the region for the program's life. */
static void *heap_map_slab(void) {
    size_t span = 2 * HEAP_SLAB_BYTES;
    char *raw = mmap(NULL, span, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (raw == MAP_FAILED) {
        die("memória insuficiente");
    }
    uintptr_t start = ((uintptr_t)raw + HEAP_SLAB_BYTES - 1) & ~(uintptr_t)(HEAP_SLAB_BYTES - 1);
    size_t head = (size_t)(start - (uintptr_t)raw);
    size_t tail = span - head - HEAP_SLAB_BYTES;
    if ((head && munmap(raw, head) != 0) || (tail && munmap((char *)start + HEAP_SLAB_BYTES, tail) != 0)) {
        die("munmap do heap falhou");
    }
    return (void *)start;
}

/* A new empty slab for objects of `granules` granules, pushed on its class.
 * Fatal on OOM. Ownership: the heap keeps the slab for the program's life. */
static HeapSlab *heap_new_slab(unsigned granules) {
    HeapSlab *s = (HeapSlab *)heap_map_slab(); /* Zeroed: empty bitmaps. */
    s->granules = granules;
    s->first = (uint32_t)((sizeof *s + SZC_GRAN - 1) / SZC_GRAN);
    s->limit = s->first;
    s->swept = 1; /* Nothing in it was alive at the last collection. */
    HeapClass *k = &heap_classes[granules];
    s->next = k->slabs;
    k->slabs = s;
    return s;
}

/* Clear the mark words of `s` that cover its objects. */
static void heap_clear_marks(HeapSlab *s) {
    size_t words = (s->limit + 63) / 64;
    memset(s->mark, 0, words * sizeof s->mark[0]);
}

/* Free object `o` at granule `g` of `s`: finalize it when its type owns a
 * native resource and clear its allocation bit. */
static void heap_free_object(HeapSlab *s, size_t g) {
    Obj *o = heap_object_at(s, g);
    if (gc_type_needs_finalizer(o->type)) {
        gc_finalize(o);
    }
    s->alloc[g / 64] &= ~((uint64_t)1 << (g % 64));
}

/* Sweep unswept slab `s`: push every unmarked slot on its class's free list,
 * highest address first so the lowest is reused first, freeing any object
 * still allocated there, and clear its marks. O(objects of the slab), touching
 * the free slots only. */
static void heap_sweep_slab(HeapSlab *s) {
    size_t step = s->granules;
    Obj **list = &freelist[step];
    for (size_t g = s->limit; g >= s->first + step; ) {
        g -= step;
        if (heap_bit(s->mark, g)) {
            continue;
        }
        if (heap_bit(s->alloc, g)) {
            heap_free_object(s, g);
        }
        Obj *o = heap_object_at(s, g);
        o->next_all = *list;
        *list = o;
    }
    heap_clear_marks(s);
    s->swept = 1;
}

/* Free the dead objects of `s`, those allocated and unmarked, finalizing
 * them; the marks stay for the lazy sweep. O(bitmap words plus dead
 * objects), reading only the headers of the dead. */
static void heap_free_dead(HeapSlab *s) {
    size_t words = (s->limit + 63) / 64;
    for (size_t w = 0; w < words; w++) {
        uint64_t dead = s->alloc[w] & ~s->mark[w];
        while (dead) {
            size_t g = w * 64 + (size_t)__builtin_ctzll(dead);
            dead &= dead - 1;
            heap_free_object(s, g);
        }
    }
}
/* Before a collection marks: clear the marks of the slabs the last cycle left
 * unswept, whose dead objects heap_after_mark already freed. */
static void heap_retire_unswept(void) {
    for (unsigned c = 1; c < NSZC; c++) {
        for (HeapSlab *s = heap_classes[c].unswept; s; s = s->next) {
            heap_clear_marks(s);
            s->swept = 1;
        }
        heap_classes[c].unswept = NULL;
    }
}

/* Free the unmarked large objects, finalizing them first, and clear the
 * marks of the others; returns how many survive. O(large objects). */
static size_t heap_sweep_large(void) {
    Obj **pp = &heap_large;
    size_t live = 0;
    while (*pp) {
        Obj *o = *pp;
        if (o->mark) {
            o->mark = 0;
            live++;
            pp = &o->next_all;
            continue;
        }
        *pp = o->next_all;
        if (gc_type_needs_finalizer(o->type)) {
            gc_finalize(o);
        }
        free(o);
    }
    heap_large_count = live;
    return live;
}

/* After a collection marks: sweep the large objects, free the dead objects of
 * every slab, leave every slab unswept for the allocations to sweep lazily and
 * empty the free lists. O(slab bitmap words plus dead objects). */
static void heap_after_mark(void) {
    heap_sweep_large();
    for (unsigned c = 1; c < NSZC; c++) {
        HeapClass *k = &heap_classes[c];
        for (HeapSlab *s = k->slabs; s; s = s->next) {
            heap_free_dead(s);
            s->swept = 0;
        }
        k->unswept = k->slabs;
        freelist[c] = NULL;
    }
}

/* Sweep every unswept slab now, refilling the free lists, as a forced
 * collection does so that it finalizes and frees every dead object. */
static void heap_sweep_all(void) {
    for (unsigned c = 1; c < NSZC; c++) {
        HeapClass *k = &heap_classes[c];
        while (k->unswept) {
            HeapSlab *s = k->unswept;
            k->unswept = s->next;
            heap_sweep_slab(s);
        }
    }
}

/* A free slot of class `c`: from its free list, else from sweeping its next
 * unswept slabs, else bumped from its newest slab or a new one. */
static Obj *heap_take_slot(unsigned c) {
    HeapClass *k = &heap_classes[c];
    while (!freelist[c] && k->unswept) {
        HeapSlab *s = k->unswept;
        k->unswept = s->next;
        heap_sweep_slab(s);
    }
    Obj *o = freelist[c];
    if (o) {
        freelist[c] = o->next_all;
        return o;
    }
    HeapSlab *s = k->slabs;
    if (!s || s->limit + c > HEAP_GRANULES) {
        s = heap_new_slab(c);
    }
    o = heap_object_at(s, s->limit);
    s->limit += c;
    return o;
}

/* Allocate the memory of an object of size class `c` (1..NSZC-1): sets its
 * allocation bit, and its mark bit in an unswept slab (allocated black). The
 * header is left to obj_alloc. */
static Obj *heap_alloc_small(unsigned c) {
    Obj *o = heap_take_slot(c);
    HeapSlab *s = heap_slab_of(o);
    size_t g = heap_granule_of(o);
    uint64_t bit = (uint64_t)1 << (g % 64);
    s->alloc[g / 64] |= bit;
    if (!s->swept) {
        s->mark[g / 64] |= bit;
    }
    return o;
}
/* Allocate a large object of `size` bytes on the large-object list. Fatal on
 * OOM. */
static Obj *heap_alloc_large(size_t size) {
    Obj *o = (Obj *)xalloc(size);
    o->next_all = heap_large;
    heap_large = o;
    heap_large_count++;
    return o;
}

/* Objects alive as of the last collection plus those allocated since: the
 * allocated objects of swept slabs, the marked ones of unswept slabs and the
 * large objects. O(bitmap words). Test introspection. */
static long heap_live_objects(void) {
    long n = (long)heap_large_count;
    for (unsigned c = 1; c < NSZC; c++) {
        for (HeapSlab *s = heap_classes[c].slabs; s; s = s->next) {
            size_t words = (s->limit + 63) / 64;
            for (size_t w = 0; w < words; w++) {
                uint64_t bits = s->swept ? s->alloc[w] : (s->alloc[w] & s->mark[w]);
                n += __builtin_popcountll(bits);
            }
        }
    }
    return n;
}
