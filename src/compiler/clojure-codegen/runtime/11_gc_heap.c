/*
 * Segregated slab heap with bitmap sweeping (#1316, #1372).
 *
 * Responsibility: the memory of heap objects. An object of at most SZC_MAX
 * bytes lives in a slab of its 16-byte size class: a HEAP_SLAB_BYTES block,
 * aligned to its size, whose header holds one allocation and one mark bit per
 * 16-byte granule, set at the granule where an object starts. A larger object
 * is a direct allocation (`szc == 0`) on the large-object list, with its mark
 * in its header. Slabs are never returned to the system.
 *
 * Marks are sticky (ADR-0035, #1173): a collection marks (gc_mark through
 * heap_test_and_mark), then sweeps every slab by its bitmaps (heap_after_mark):
 * each allocated, unmarked object is finalized when its type owns a native
 * resource, so such a resource is released by the collection that finds its
 * object dead, and its slot goes on its class's free list; the marks of the
 * survivors stay set, so a set mark outside a collection means "old". A major
 * collection first clears every mark (heap_clear_marks); a minor one keeps
 * them, so its marking stops at old objects. When the policy has made the
 * next collection major (gc_major_due), the sweep clears the marks of the
 * survivors instead, in the pass it makes anyway, and that collection skips
 * its clearing pass (heap_marks_clear), as the collector before ADR-0035 did. The sweep reads only the
 * bitmap words and the headers of the dead and never visits a live object.
 * An allocation pops its class's free list, else bumps into the newest slab of
 * the class. Slabs are mapped with mmap, so their zeroed bitmaps cost memory
 * only for the granules in use.
 *
 * INVARIANT: outside a collection an object is marked exactly when it survived
 * a collection (old) and heap_marks_clear is zero, and every slot of a slab below its `limit` is either
 * allocated (its alloc bit set) or on its class's free list exactly once.
 * GC: no function here is a safepoint; heap_alloc runs after obj_alloc's.
 * ABI: none; the Obj header layout of 00_types.c is unchanged.
 */

#include <sys/mman.h>

/* HEAP_SLAB_BYTES (00_types.c) is the size of a slab, also its alignment, so
 * `o & ~(HEAP_SLAB_BYTES - 1)` is the slab of a small object. */
/* Granules (SZC_GRAN bytes) of a slab, and 64-bit bitmap words to cover them. */
#define HEAP_GRANULES (HEAP_SLAB_BYTES / SZC_GRAN)
#define HEAP_WORDS (HEAP_GRANULES / 64)

/* Bitmap words of one block: one page holding the allocation and the mark
 * words of the same 256 KiB of a slab (#1374), each contiguous, so marking
 * keeps whole cache lines of mark bits while a slab whose objects fill its
 * first 256 KiB touches a single page of bitmaps. */
#define HEAP_BLOCK_WORDS 256
typedef struct {
    uint64_t alloc[HEAP_BLOCK_WORDS]; /* bit set at the first granule of an allocated object */
    uint64_t mark[HEAP_BLOCK_WORDS];  /* bit set at the first granule of a marked object */
} HeapBitBlock;

/* A slab of one size class; its header is at its start and its cards, written
 * by gc_card_mark (00_types.c), are its last GC_CARDS bytes (heap_cards).
 * ABI: none. */
typedef struct HeapSlab {
    HeapBitBlock bits[HEAP_WORDS / HEAP_BLOCK_WORDS]; /* word w in block w / HEAP_BLOCK_WORDS */
    struct HeapSlab *next;    /* next slab of the same class, newest first */
    uint32_t granules;        /* granules per object: the size class */
    uint32_t first;           /* granule index of the first object */
    uint32_t limit;           /* granule index past the last object bumped */
} HeapSlab;

/* ABI: src/inline_alloc.rs sets allocation bits inline with this layout (#1172). */
_Static_assert(sizeof(HeapBitBlock) == 4096 && offsetof(HeapSlab, bits) == 0 && HEAP_BLOCK_WORDS == 256
                   && HEAP_SLAB_BYTES == ((size_t)1 << 20),
               "inline allocation-bit layout");
/* The allocation word `w` of slab `s`: bits of granules 64w..64w+63. Pure. */
static inline uint64_t *heap_alloc_word(HeapSlab *s, size_t w) {
    return &s->bits[w / HEAP_BLOCK_WORDS].alloc[w % HEAP_BLOCK_WORDS];
}
/* The mark word `w` of slab `s`, as heap_alloc_word. Pure. */
static inline uint64_t *heap_mark_word(HeapSlab *s, size_t w) {
    return &s->bits[w / HEAP_BLOCK_WORDS].mark[w % HEAP_BLOCK_WORDS];
}

/* Granules one card covers. */
#define HEAP_CARD_GRANULES (GC_CARD_BYTES / SZC_GRAN)
/* Granules objects may occupy: those before the cards. */
#define HEAP_OBJECT_GRANULES (HEAP_CARDS_OFFSET / SZC_GRAN)
_Static_assert(HEAP_CARDS_OFFSET % SZC_GRAN == 0, "the cards start on a granule");

/* The cards of slab `s`: card c set means an old object starting in bytes
 * [c*512, c*512+512) of `s` was written since the last collection. Pure. */
static inline uint8_t *heap_cards(HeapSlab *s) {
    return (uint8_t *)s + HEAP_CARDS_OFFSET;
}

static HeapSlab *heap_slabs[NSZC]; /* every slab of each class, newest first */
/* Each class's free slots, in cljn_alloc_state for the inline allocation (#1172). */
#define freelist (cljn_alloc_state.freelist)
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

/* Whether `o` is marked: by the collection in progress, or, outside a
 * collection, because it is old. Pure. */
static int heap_is_marked(const Obj *o) {
    if (o->szc == 0) {
        return o->mark & OBJ_MARK;
    }
    size_t g = heap_granule_of(o);
    return (int)((*heap_mark_word(heap_slab_of(o), g / 64) >> (g % 64)) & 1u);
}
/* Mark `o`; returns whether it was already marked. */
static int heap_test_and_mark(Obj *o) {
    if (o->szc == 0) {
        int was = o->mark & OBJ_MARK;
        o->mark |= OBJ_MARK;
        return was;
    }
    size_t g = heap_granule_of(o);
    uint64_t *word = heap_mark_word(heap_slab_of(o), g / 64);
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
    s->next = heap_slabs[granules];
    heap_slabs[granules] = s;
    return s;
}

/* Free the dead objects of `s`, those allocated and unmarked: finalize each
 * that owns a native resource, clear its allocation bit and put its slot on
 * the class's free list. The marks stay, as the survivors are old, unless
 * `clear`, a constant in each of the two instances heap_sweep_slab selects
 * between. One pass over the bitmap words, touching only the headers of the
 * dead (#1372). The slots freed go in
 * address order before the slots already listed, so allocation reuses them
 * lowest first and new objects stay close together, as the old lazy sweep did.
 * INVARIANT: a finalizer allocates nothing on the GC heap, so the free list
 * can be built in a local and stored once. */
static inline __attribute__((always_inline)) void heap_sweep_slab_with(HeapSlab *s, const int clear) {
    Obj *head = freelist[s->granules];
    Obj **tail = &head;
    Obj *listed = head;
    size_t words = (s->limit + 63) / 64;
    for (size_t w = 0; w < words; w++) {
        uint64_t *alloc = heap_alloc_word(s, w);
        uint64_t *mark = heap_mark_word(s, w);
        uint64_t dead = *alloc & ~*mark;
        *alloc ^= dead;
        if (clear) {
            *mark = 0;
        }
        char *chunk = (char *)s + w * 64 * SZC_GRAN;
        while (dead) {
            Obj *o = (Obj *)(chunk + (size_t)__builtin_ctzll(dead) * SZC_GRAN);
            dead &= dead - 1;
            if (gc_needs_finalize(o)) {
                gc_finalize(o);
            }
            *tail = o;
            tail = &o->next_all;
        }
    }
    *tail = listed;
    freelist[s->granules] = head;
}
/* heap_sweep_slab_with with `clear` a constant, so no word tests it. */
static void heap_sweep_slab(HeapSlab *s, int clear) {
    if (clear) {
        heap_sweep_slab_with(s, 1);
    } else {
        heap_sweep_slab_with(s, 0);
    }
}

/* Free the unmarked large objects, finalizing them first; the others keep
 * their marks, as they are old, unless `clear` drops their flags as
 * heap_clear_marks would. Returns how many survive. O(large objects). */
static size_t heap_sweep_large(int clear) {
    Obj **pp = &heap_large;
    size_t live = 0;
    while (*pp) {
        Obj *o = *pp;
        if (o->mark & OBJ_MARK) {
            if (clear) {
                o->mark &= OBJ_SNAP;
            }
            live++;
            pp = &o->next_all;
            continue;
        }
        *pp = o->next_all;
        if (gc_needs_finalize(o)) {
            gc_finalize(o);
        }
        free(o);
    }
    heap_large_count = live;
    return live;
}

/* Whether the last sweep cleared every mark, so the major collection the
 * policy made next needs no clearing pass. INVARIANT: set by heap_after_mark
 * and read only by gc_collect_major, with no marking between. */
static int heap_marks_clear = 0;

/* After a collection marks: sweep the large objects and every slab, so each
 * dead object is finalized and its slot is on its class's free list; every
 * survivor stays marked, old, unless `clear`, when the next collection is
 * major. O(slab bitmap words plus dead objects). */
static void heap_after_mark(int clear) {
    heap_sweep_large(clear);
    for (unsigned c = 1; c < NSZC; c++) {
        for (HeapSlab *s = heap_slabs[c]; s; s = s->next) {
            heap_sweep_slab(s, clear);
        }
    }
    heap_marks_clear = clear;
}

/* A free slot of class `c` when its free list is empty, bumped from the
 * class's newest slab or a new one. Kept out of line so the free-list fast
 * path of heap_alloc_small stays small (#1371). Fatal on OOM. */
static __attribute__((noinline)) Obj *heap_bump_slot(unsigned c) {
    HeapSlab *s = heap_slabs[c];
    if (!s || s->limit + c > HEAP_OBJECT_GRANULES) {
        s = heap_new_slab(c);
    }
    Obj *o = heap_object_at(s, s->limit);
    s->limit += c;
    return o;
}

/* Allocate the memory of an object of size class `c` (1..NSZC-1) and set its
 * allocation bit; the header is left to obj_alloc. The fast path pops the
 * class's free list in line (#1371). */
static inline Obj *heap_alloc_small(unsigned c) {
    Obj *o = freelist[c];
    if (o) {
        freelist[c] = o->next_all;
    } else {
        o = heap_bump_slot(c);
    }
    size_t g = heap_granule_of(o);
    *heap_alloc_word(heap_slab_of(o), g / 64) |= (uint64_t)1 << (g % 64);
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
 * allocated objects of every slab and the large objects. O(bitmap words).
 * Test introspection. */
static long heap_live_objects(void) {
    long n = (long)heap_large_count;
    for (unsigned c = 1; c < NSZC; c++) {
        for (HeapSlab *s = heap_slabs[c]; s; s = s->next) {
            size_t words = (s->limit + 63) / 64;
            for (size_t w = 0; w < words; w++) {
                n += __builtin_popcountll(*heap_alloc_word(s, w));
            }
        }
    }
    return n;
}
