/*
 * Native Value ABI, heap layouts, and shared runtime declarations.
 *
 * A Value is one machine word. Fixnums use `(n << 1) | 1`, aligned heap
 * pointers have low bits 000, and NIL/TRUE/FALSE/EMPTY are reserved immediates.
 * Character code points use low bits 100.
 *
 * ABI: tag numbers, immediate constants, field order, and offsets must match
 * clojure-codegen/src/lib.rs. All generated callable entries use
 * `(self, argc, argv) -> Value`.
 *
 * GC: heap objects begin with Obj and never move. Generated code owns the
 * precise shadow stack. CLJN_GC_STRESS=1 collects at every allocation to test
 * rooting contracts.
 */
/* POSIX and BSD declarations (sigaction, sigaltstack) under strict -std=c11.
 * Harnesses that include system headers first define it themselves. */
#ifndef _DEFAULT_SOURCE
#define _DEFAULT_SOURCE
#endif
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
#include <stddef.h>
#include <setjmp.h>
#include <unistd.h>
#include <errno.h>

/*
 * Linkage of the runtime's internal entry points (#1210). The runtime is
 * one translation unit of fragments, where an internal function or object
 * shared between fragments is `static`. Built per module
 * (CLJN_SPLIT_RUNTIME), each module is its own translation unit, and the
 * internal entry points one module uses from another (02_internal.c) are
 * hidden globals: visible to the other objects of the executable, never
 * exported from it. CLJN_INTERNAL marks such a definition and its
 * prototypes; CLJN_INTERNAL_DATA declares such an object without defining
 * it in the split build.
 */
#ifdef CLJN_SPLIT_RUNTIME
#define CLJN_INTERNAL __attribute__((visibility("hidden")))
#define CLJN_INTERNAL_DATA extern __attribute__((visibility("hidden")))
#else
#define CLJN_INTERNAL static
#define CLJN_INTERNAL_DATA static
#endif

typedef intptr_t Value;

#define NIL    ((Value)2)
#define FALSEV ((Value)6)
#define TRUEV  ((Value)10)
#define EMPTY  ((Value)18)

#define IS_FIX(v)  ((v) & 1) /* Nonzero when `v` is a fixnum. */
/* Shift through unsigned arithmetic to avoid signed-negative shift UB. */
#define MK_FIX(n)  ((Value)(((uintptr_t)(intptr_t)(n) << 1) | 1u))
#define FIX(v)     ((intptr_t)(v) >> 1) /* Integer of fixnum `v`. */
#define IS_PTR(v)  (((v) & 7) == 0) /* Heap pointer or the null Value. */

/* Characters are immediate Unicode scalar values and are invisible to GC. */
#define IS_CHAR(v)  (((v) & 7) == 4)
#define MK_CHAR(cp) ((Value)(((uintptr_t)(uint32_t)(cp) << 3) | 4u)) /* Char of code point `cp`. */
#define CHAR_CP(v)  ((uint32_t)((uintptr_t)(v) >> 3)) /* Code point of Char `v`. */

/* Bytes (java.lang.Byte, #461) are immediate signed 8-bit integers: the octet
 * of the value's two's complement in bits 4..11 above low bits 1110, every
 * other bit zero. They are invisible to GC and distinct from every reserved
 * immediate (NIL, FALSEV, TRUEV, EMPTY, MNODEKEY, MNOTFOUND); generated fast
 * paths test the fixnum bit only, so Bytes always reach the runtime slow paths.
 * INVARIANT: only MK_BYTE creates Bytes, so a Byte is never a fixnum. */
#define BYTE_TAG 14
#define BYTE_PAYLOAD_MASK 0xFF0u
#define IS_BYTE(v)  ((((uintptr_t)(v)) & ~(uintptr_t)BYTE_PAYLOAD_MASK) == BYTE_TAG) /* Whether `v` is a Byte. */
#define MK_BYTE(n)  ((Value)(((uintptr_t)(uint8_t)(n) << 4) | BYTE_TAG)) /* Byte of the low octet of `n`. */
#define BYTE_VAL(v) ((intptr_t)(int8_t)(uint8_t)(((uintptr_t)(v)) >> 4)) /* Value of Byte `v`, -128..127. */
/* `v` with a Byte replaced by the fixnum of the same value, as Clojure widens a
 * Byte operand to long; every other Value is returned unchanged. Pure. */
static inline Value num_unbyte(Value v) { return IS_BYTE(v) ? MK_FIX(BYTE_VAL(v)) : v; }

/* ABI: 64-bit fixnum range must match the Rust backend. */
#define FIXNUM_MIN (-((intptr_t)1 << 62))
#define FIXNUM_MAX (((intptr_t)1 << 62) - 1)

/* Heap object type tags, stored in `Obj.type`. Tag 0 is never used, so obj_type
 * returns 0 for immediates. ABI: the Rust backend mirrors the tags it tests
 * inline (`T_VEC`, `T_HOST`) in clojure-codegen/src/constants.rs. */
enum { T_STR = 1, T_CONS = 2, T_FN = 3, T_KW = 4, T_VEC = 5, T_MAP = 6, T_SET = 7, T_RECORD = 8,
       T_VNODE = 9, T_HMAP = 10, T_MNODE = 11, T_MCOLL = 12, T_HSET = 13,
       T_TNODE = 14, T_SMAP = 15, T_SSET = 16, T_TVEC = 17, T_TBOX = 18, T_EDIT = 19,
       T_WRITER = 20, T_READER = 21, T_BYTES = 22, T_FLOAT = 23, T_HTTP_SERVER = 24,
       T_SYM = 25, T_REF = 26, T_SBUILDER = 27, T_HOST = 28, T_JAVA = 29, T_LONG = 30,
       T_BIGINT = 31, T_RATIO = 32, T_BIGDEC = 33,
       T_TYPE_END /* one past the last tag; sizes per-type tables */ };

/* Header of every heap object: `type` is its T_* tag, `mark` its OBJ_* flags
 * (OBJ_OLD for every object; the mark of a small object is in its slab's bitmap),
 * `szc` the size class whose free list recycles it (0 for a direct
 * allocation), `hash` the cached hasheq of a keyword or plain symbol, and
 * `next_all` links the free slots of a class and the large objects. */
typedef struct Obj {
    uint8_t type;
    uint8_t mark;
    uint16_t szc;         /* classe de tamanho (para reciclar no free-list) */
    uint32_t hash;        /* T_KW: JVM hasheq cached at interning (#478, #1112); plain T_SYM: hasheq cached on first hash (#1477); T_STR: UTF-16 unit cache (#1099); MetaSym/MetaCons: meta flag; T_VEC: VEC_ENTRY_FLAG */
    struct Obj *next_all; /* lista global de objetos, para o sweep */
} Obj;

/* Non-moving allocator (11_gc_heap.c, #1316): objects of at most SZC_MAX bytes
 * live in slabs segregated by 16-byte size class and swept by bitmap; larger ones
 * are direct allocations with szc == 0. SZC_MAX covers a full HAMT node (an
 * MNode of 64 slots, 536 bytes), so building and dropping maps and sets needs
 * no malloc and free (#1175), and no more: each size class costs a slab's
 * bitmap and object pages once it holds an object, so a program whose objects
 * span many sizes, such as a growing string, would pay that per class. */
#define SZC_GRAN 16
#define SZC_MAX 544
#define NSZC (SZC_MAX / SZC_GRAN + 1)
/* Object and byte counts: an allocation budget or the allocations charged to it. */
typedef struct { size_t objects, bytes; } GcBudget;
/*
 * The allocation state that obj_alloc keeps and generated code's inline
 * allocation reads and writes (#1172): the objects and bytes allocated since
 * the last collection, the budget that starts the next one, and the free list
 * of every size class.
 * ABI: data `cljn_alloc_state` of runtime/abi.tsv; src/inline_alloc.rs reads
 * these offsets, fixed by the asserts below.
 * INVARIANT: `budget` is {0, 0} under CLJN_GC_STRESS, so every inline
 * allocation reaches obj_alloc, and unlimited under CLJN_GC_OFF.
 */
typedef struct {
    size_t objects;      /* allocations since the last collection */
    size_t bytes;        /* their bytes, size-class rounded */
    GcBudget budget;     /* a collection is due when either count reaches it */
    Obj *freelist[NSZC]; /* free slots of each class, linked by next_all */
} CljnAllocState;
_Static_assert(offsetof(CljnAllocState, objects) == 0, "inline allocation layout");
_Static_assert(offsetof(CljnAllocState, bytes) == 8, "inline allocation layout");
_Static_assert(offsetof(CljnAllocState, budget) == 16, "inline allocation layout");
_Static_assert(offsetof(CljnAllocState, freelist) == 32, "inline allocation layout");
_Static_assert(offsetof(Obj, next_all) == 8, "inline allocation layout");

/*
 * Generational write barrier (ADR-0035, #1173).
 *
 * A heap slab (11_gc_heap.c) is HEAP_SLAB_BYTES bytes aligned to its size and
 * starts with one card byte per GC_CARD_BYTES of its memory. GC_WRITE stores a
 * Value into a field of a heap object and dirties the card of the object's
 * first byte, or sets OBJ_DIRTY on a direct allocation, so the next minor
 * collection re-traces every object written since the previous collection.
 * GC_INIT documents a store into an object allocated in the same function with
 * no safepoint since the allocation: such an object is young, and a young
 * object needs no barrier.
 * INVARIANT: every store of a Value into a heap object goes through GC_WRITE
 * or GC_INIT; `make gc-write-inventory-check` enforces this.
 */
#define HEAP_SLAB_BYTES ((size_t)1 << 20) /* bytes of a slab, also its alignment */
#define GC_CARD_SHIFT 9                     /* log2 of the bytes one card covers */
#define GC_CARD_BYTES ((size_t)1 << GC_CARD_SHIFT)
#define GC_CARDS (HEAP_SLAB_BYTES / GC_CARD_BYTES) /* card bytes of a slab */
/* Offset of a slab's cards: its last GC_CARDS bytes, which hold no object, so
 * objects keep the addresses they had before cards existed and the cards'
 * page is touched only once a card is dirtied or scanned. */
#define HEAP_CARDS_OFFSET (HEAP_SLAB_BYTES - GC_CARDS)
#define OBJ_MARK 1u  /* `mark` flag of a direct allocation: marked, so old after a collection */
#define OBJ_DIRTY 2u /* `mark` flag of a direct allocation: written since the last collection */
#define OBJ_SNAP 4u  /* `mark` flag of a direct allocation: marked in a CLJN_GC_VERIFY snapshot */
#define OBJ_OLD 8u   /* `mark` flag of any object: some collection marked it, so it is old */
/* Record that heap object `o` was written: dirty its card, or flag a direct
 * allocation, when `o` is old; a young object needs no record, and dirtying
 * its card would make the next minor collection re-trace the old objects
 * that share the card. Does not allocate; O(1). */
static inline void gc_card_mark(Obj *o) {
    if (!(o->mark & OBJ_OLD)) {
        return;
    }
    if (o->szc != 0) {
        uintptr_t a = (uintptr_t)o;
        uint8_t *cards = (uint8_t *)(a & ~(uintptr_t)(HEAP_SLAB_BYTES - 1)) + HEAP_CARDS_OFFSET;
        cards[(a & (HEAP_SLAB_BYTES - 1)) >> GC_CARD_SHIFT] = 1;
        return;
    }
    o->mark |= OBJ_DIRTY;
}
/* Store `v` in `lvalue`, a Value field of heap object `obj`, and dirty the card
 * of `obj`. `v` is evaluated before the store, so it may allocate. */
#define GC_WRITE(obj, lvalue, v) ((void)((lvalue) = (v)), gc_card_mark((Obj *)(obj)))
/* Dirty the card of heap object `obj` once after several plain stores into it
 * with no safepoint between them, as after a memcpy of Values. */
#define GC_DIRTY(obj) gc_card_mark((Obj *)(obj))
/* Store `v` in `lvalue`, a Value field of a young heap object: one allocated in
 * the same function with no possible collection since, also while `v` is
 * evaluated (no safepoint, or a no-GC region). */
#define GC_INIT(lvalue, v) ((void)((lvalue) = (v)))
/* memcpy of Values into a young heap object, under the condition of GC_INIT. */
#define GC_INIT_COPY(dst, src, bytes) memcpy((dst), (src), (bytes))
/* Text object for T_STR, T_SYM and T_KW. `data` points just past the header
 * when the text is at most STR_INLINE_MAX bytes (#479); otherwise it is an owned
 * buffer that the sweep frees. INVARIANT: `data` never changes after creation. */
typedef struct { Obj h; size_t len; char *data; } Str;
/* ABI: the inline string indexing of #1386 reads these offsets (constants.rs). */
_Static_assert(offsetof(Obj, hash) == 4, "Obj hash layout");
_Static_assert(offsetof(Str, len) == 16, "Str length layout");
_Static_assert(offsetof(Str, data) == 24, "Str data layout");
/* A T_SYM carrying metadata (ADR-0028 G7, #987): a Str followed by its metadata
 * map, marked by SYM_META_FLAG in `h.hash`. Inline text follows this struct
 * instead of the Str header. INVARIANT: `h.hash` of a plain symbol, including
 * the interned constants of generated code, is 0 or its cached hasheq, which
 * is above SYM_META_FLAG (symbol_hasheq in 86_hasheq.c, #1477). */
typedef struct { Str s; Value meta; } MetaSym;
#define SYM_META_FLAG 1u
typedef struct { Obj h; Value head; Value tail; } Cons; /* T_CONS cell; both fields are GC edges. */
/* ABI: src/inline_alloc.rs allocates cells inline at these offsets (#1172). */
_Static_assert(sizeof(Cons) == 32 && offsetof(Cons, head) == 16 && offsetof(Cons, tail) == 24,
               "inline cons layout");
/* A T_CONS cell carrying metadata (ADR-0028, #978): the first cell of a list or
 * cons with metadata, marked by CONS_META_FLAG in `h.hash`, which cons cells do
 * not otherwise use. Its tail is shared with the plain list. INVARIANT: plain
 * cells keep hash 0, as obj_alloc clears it. */
typedef struct { Cons c; Value meta; } MetaCons;
#define CONS_META_FLAG 1u
/* ABI: negative method IDs reserve the core capabilities; program method IDs
 * are positive. They match clojure-analyzer/src/core_interfaces.rs. -1 to -4
 * serve records and deftypes; the rest, the `clojure.lang` interfaces and
 * `Object` methods of a `reify` (#1366). */
#define CORE_ASSOC_ONE ((Value)(-1))
#define CORE_NTH ((Value)(-2))
#define CORE_NTH_OR ((Value)(-3))
#define CORE_RECORD_TO_STRING ((Value)(-4))
#define CORE_COUNT ((Value)(-5))
#define CORE_LOOKUP ((Value)(-6))
#define CORE_LOOKUP_OR ((Value)(-7))
#define CORE_SEQ ((Value)(-8))
#define CORE_INVOKE ((Value)(-9))
#define CORE_APPLY_TO ((Value)(-10))
#define CORE_DEREF ((Value)(-11))
#define CORE_HASHEQ ((Value)(-12))
#define CORE_EQUALS ((Value)(-13))
#define CORE_HASH_CODE ((Value)(-14))
#define CORE_META ((Value)(-15))
#define CORE_WITH_META ((Value)(-16))
/* The first interface capability: registering it or a later one turns on
 * cljn_capability. */
#define CORE_CAPABILITY_FIRST_INTERFACE (-5)
/* First-class function: entry address, canonical arity, and captured Values. */
typedef struct { Obj h; void *code; int64_t arity; int64_t nfree; Value freev[]; } Fn;
/* ABI: src/callables.rs reads `code` of a T_FN callee inline (#1180). */
_Static_assert(offsetof(Fn, code) == 16, "inline Fn.code offset");
/* Small immutable collections stored as flat arrays. */
typedef struct { Obj h; int64_t len; Value items[]; } Vec;    /* flat set, members in the JVM iteration order (#1112) */
/* `meta` (#962) is the map's metadata or NIL; it never takes part in equality or hash. */
typedef struct { Obj h; int64_t n; Value meta; Value kv[]; } Map; /* array-map: kv[2n] (mantém ordem, <=8) */
/* ABI: the inline keyword read of `(:k m)` (#1168) reads `n` and `kv` at the
 * `MAP_*` offsets of clojure-codegen/src/constants.rs. */
_Static_assert(offsetof(Map, n) == 16 && offsetof(Map, kv) == 32, "inline array-map layout");
/* defrecord (ADR-0036): `vals[i]` holds declared field `keys[i]`, where `keys`
 * is the vector of the field keywords, shared by the records of one site, or NIL
 * when `n` is 0. `map` holds the extension entries `assoc` adds, NIL when there
 * are none. INVARIANT: no extension key is a declared field; `meta` is the
 * record's metadata or NIL. */
typedef struct { Obj h; Value type_name; Value map; Value keys; Value meta; int64_t n; Value vals[]; } Record;
/* ABI: the inline keyword read of `(:k r)` (#1168) reads `keys`, `n` and `vals`
 * at the `REC_*` offsets of clojure-codegen/src/constants.rs. */
_Static_assert(offsetof(Record, keys) == 32 && offsetof(Record, n) == 48 && offsetof(Record, vals) == 56,
               "inline record field layout");
/* Large map HAMT: HMap owns count/root, MNode is bitmap-indexed, and MColl is a
 * same-hash collision node. Maps promote after MAP_ARRAY_MAX pairs. */
#define MAP_ARRAY_MAX 8
typedef struct { Obj h; int64_t count; Value root; Value meta; } HMap; /* T_HMAP/T_HSET: count, root MNode, metadata (#962). */
typedef struct { Obj h; uint32_t bitmap; Value arr[]; } MNode; /* 2*popcount slots */
_Static_assert(sizeof(MNode) + 64 * sizeof(Value) <= SZC_MAX, "a full HAMT node fits a size class (#1175)");
typedef struct { Obj h; uint32_t hash; int64_t n; Value pairs[]; } MColl; /* 2n */
#define MNODEKEY ((Value)26)  /* imediato reservado: "este slot guarda um sub-nó" */
#define MNOTFOUND ((Value)42) /* sentinela interno de "não encontrado" */
/* Persistent left-leaning red-black tree. Sorted sets store value == key and
 * ordering is defined by cljn_compare. */
typedef struct { Obj h; Value key; Value val; Value left; Value right; int64_t red; } TNode;
/* T_SMAP / T_SSET: count, LLRB root, metadata (#962) and comparator (#1103),
 * NIL for the natural order of compare_raw or a function of two arguments. */
typedef struct { Obj h; int64_t count; Value root; Value meta; Value cmp; } Sorted;
/* Structural vector transients own editable trie nodes through a unique token.
 * Map/set transients are mutable boxes around persistent values. */
typedef struct { Obj h; } Edit;
/* Writer destination for standard streams, string capture, or FILE*. */
enum { WR_STDOUT = 0, WR_STDERR = 1, WR_STRING = 2, WR_FILE = 3, WR_BYTES = 4 };
typedef struct { Obj h; int64_t kind; char *buf; size_t len; size_t cap; void *fp; int64_t closed; } Writer; /* T_WRITER; fp=FILE* p/ WR_FILE */
/* Reader source for stdin, an in-memory Str cursor, or FILE*. */
enum { RD_STDIN = 0, RD_STRING = 1, RD_FILE = 2, RD_BYTES = 3 };
/* `pushback` holds one unread immediate Char (or NIL); `closed` gates further I/O.
 * `jclass` is the JVM class name symbol that `class`, `instance?` and protocol
 * dispatch report for a character reader (#1085), or NIL for java.lang.Object;
 * a GC edge. `kind` and `closed` share one word, keeping the 64-byte layout:
 * a larger Reader changed GCC's constant-propagation clones of obj_alloc and
 * slowed allocation-heavy programs by up to 4% (#1085). */
typedef struct { Obj h; int32_t kind; int32_t closed; Value src; int64_t pos; void *fp; Value pushback; Value jclass; } Reader; /* T_READER; fp=FILE* p/ RD_FILE */
/* Binary array, mutable only through `aset` (#452). GC treats it as a leaf and
 * sweep frees `data`. */
typedef struct { Obj h; int64_t len; uint8_t *data; } Bytes; /* T_BYTES */
/* Boxed IEEE-754 double. GC leaf; arithmetic promotes fixnums to this. */
typedef struct { Obj h; double d; } Float; /* T_FLOAT */
_Static_assert(sizeof(Float) == 24 && offsetof(Float, d) == 16, "inline float box layout (#1172)");
/* Boxed 64-bit Long outside the fixnum range (ADR-0026). GC leaf. */
typedef struct { Obj h; int64_t v; } Long; /* T_LONG */
/* Arbitrary-precision integer (ADR-0027): `sign` (-1, 0 or 1), the class
 * `flavor` and a magnitude of `len` little-endian base-2^32 limbs stored inline.
 * GC leaf without owned buffers. INVARIANT: no leading zero limb; zero has
 * `len == 0` and `sign == 0`. */
enum { BIG_CLOJURE = 0 /* clojure.lang.BigInt */, BIG_JAVA = 1 /* java.math.BigInteger */ };
typedef struct { Obj h; int8_t sign; uint8_t flavor; uint32_t len; uint32_t limbs[]; } BigInt; /* T_BIGINT */
/* clojure.lang.Ratio (ADR-0027, #912): BIG_JAVA T_BIGINT parts. INVARIANT:
 * gcd(num, den) == 1, den > 1, and num carries the sign. Immutable; gc_mark
 * traces both edges. */
typedef struct { Obj h; Value num; Value den; } Ratio; /* T_RATIO */
/* java.math.BigDecimal (ADR-0027, #914): unscaled · 10^-scale, `unscaled` a
 * BIG_JAVA T_BIGINT. Unnormalized: 1.0M and 1.00M keep their scales. Immutable;
 * gc_mark traces `unscaled`. */
typedef struct { Obj h; Value unscaled; int32_t scale; } BigDec; /* T_BIGDEC */
/* java.lang.StringBuilder (#324): owned WTF-8 buffer `buf[0..len)` of `cap`
 * bytes, `units` UTF-16 units of content and the JVM logical `capacity`. GC leaf;
 * sweep frees `buf`. */
typedef struct { Obj h; char *buf; size_t len; size_t cap; int64_t units; int64_t capacity; } StrBuilder; /* T_SBUILDER */
/* Instance of a registered host class without its own runtime type (#325): the
 * class name symbol and at least HOST_SLOTS Values whose meaning the compiled
 * core assigns per class. A deftype instance holds one slot per field (#1387),
 * so it may have more; `h.hash` then holds the slot count, and 0 means
 * HOST_SLOTS (host_slot_count). GC: `cls` and every slot are edges. */
#define HOST_SLOTS 4
/* The most slots cljn_host_object_new gives an instance (#1387). */
#define HOST_MAX_SLOTS 1024
typedef struct { Obj h; Value cls; Value slots[]; } HostObject; /* T_HOST */
/* Bytes of a host object with `n` slots. */
#define HOST_OBJECT_BYTES(n) (sizeof(HostObject) + (size_t)(n) * sizeof(Value))
/* The slot count of host object `o`: HOST_SLOTS, or the larger count of a
 * deftype instance kept in `h.hash` (#1387). Pure. */
static inline uint32_t host_slot_count(const HostObject *o) {
    return o->h.hash > HOST_SLOTS ? o->h.hash : HOST_SLOTS;
}
/* JVM object handle (ADR-0024, #459): owns one opaque JNI global reference.
 * GC leaf; the sweep releases the reference through jvm_hooks.release. Only a
 * program built with --jvm-interop links the bridge fragment (jvm_bridge.c),
 * which installs the hooks and is the only creator of handles. */
typedef struct { Obj h; void *ref; } JavaHandle; /* T_JAVA */
/* Bridge entry points installed by jvm_bridge.c before main; all NULL in a
 * program without interop, which then never loads libjvm. `write` renders a
 * handle into a print buffer (an `SB *`) in print mode `mode`; `class_name`
 * writes the binary name of the handle's class into one. `collection` runs a
 * JAVA_* core operation on a handle: its result, `not_found` for an absent key
 * or index, or MNODEKEY when the object has no matching interface. `items`
 * lists the first `limit` items of an Iterable or Map handle (all when
 * negative), or answers MNODEKEY for any other object. `relate` answers a
 * JAVA_EQUIV/SAME/HASH/COMPARE relation of two values, at least one a handle. */
typedef struct {
    Value (*op)(Value opcode, Value subject, Value payload);
    void (*release)(void *ref);
    void (*write)(void *sb, void *ref, int mode);
    void (*class_name)(void *sb, void *ref);
    Value (*collection)(int op, void *ref, Value key, Value not_found);
    Value (*items)(void *ref, long limit);
    int64_t (*relate)(int op, Value a, Value b);
} JvmBridgeHooks;
CLJN_INTERNAL_DATA JvmBridgeHooks jvm_hooks; /* defined in 10_gc.c */
/* Core operations call this on their failure path (#602): it throws the
 * catchable :jvm-unsupported-operation for a Java handle and returns for any
 * other value, which keeps its fatal diagnostic. Defined in 98_host_objects.c. */
static void java_unsupported_check(Value v, const char *op);
/* Throw the JVM's exception of operand `v` of numeric operation `op`, which is
 * not a number (100_exceptions.c, #1062). Does not return. */
static void throw_not_number(Value v, const char *op);
/* Throw the JVM's ClassCastException of using `v` as an instance of class
 * `target`, or for nil the NullPointerException `null_message`, through the
 * core's cast hook (100_exceptions.c, #1063). A NULL `null_message` keeps the
 * fatal diagnostic `fatal` for nil, as does a missing hook. Does not return. */
static void die_cast(const char *target, const char *null_message, Value v, const char *fatal);
/* Throw the JVM's catchable type error of `receiver` whose message starts with
 * `missing` (60_records_and_dispatch.c, #1061). Does not return. */
static void throw_type_error(const char *missing, Value receiver, const char *fatal);
/* Core collection operations on a Java handle (#600), defined in
 * 98_host_objects.c. ABI: the operation codes of Invoke.collection. */
enum { JAVA_COUNT = 0, JAVA_GET = 1, JAVA_NTH = 2, JAVA_CONTAINS = 3, JAVA_EMPTY = 4 };
static Value java_collection(int op, Value coll, Value key, Value not_found);
/* The items of an Iterable or Map handle as a native list (#599), defined in
 * 98_host_objects.c. */
static Value java_items(Value coll, long limit, const char *op);
/* Relations of jvm_hooks.relate (#601): `=`, `identical?`, the hash of the
 * first operand, and `compare`. Equality, hashing and ordering call it only
 * where a Java handle reaches their generic path. */
enum { JAVA_EQUIV = 0, JAVA_SAME = 1, JAVA_HASH = 2, JAVA_COMPARE = 3 };
/* clojure.lang.PersistentQueue (#363) is a host object whose slot 0 is the
 * persistent vector of its items, front first; the collection primitives below
 * 98_host_objects.c consult these helpers. */
static int host_queue_p(Value v);
/* Object[] uses a private transient vector, traced through host slot 0. */
static int host_object_array_p(Value v);
static Value host_object_array_items(Value v);
/* UUID, Date, TaggedLiteral and ReaderConditional are host value classes.
 * Their first two slots determine equality and hashing in 98_host_objects.c. */
static int host_value_class_p(Value v);
static int host_same_value_class(Value a, Value b);
/* Lookup of a tagged literal or reader conditional, or nf when absent. */
static Value host_reader_get(Value v, Value key, Value nf);
static Value host_queue_items(Value q);
static Value host_queue_conj(Value q, Value x);
/* The infinite one-argument repeat (#415) is a clojure.lang.Repeat host object
 * whose slot 0 is the repeated value; first, rest, seq? and count below
 * 98_host_objects.c consult these helpers. */
static int host_repeat_p(Value v);
/* Qualified class-name predicate, defined in 98_host_objects.c. */
static int host_class_p(Value v, const char *name);
static void host_infinite_sequence(const char *operation);
/* The LazySeq slots own either a pending thunk or its cached sequence (#812).
 * Forcing returns the non-lazy result through 98_host_objects.c. */
static int host_lazy_p(Value v);
static Value host_lazy_force(Value v);
/* Iterate caches one Cons in the same slots as LazySeq, but is nonempty
 * even before its successor thunk runs. */
static int host_iterate_p(Value v);
/* An Eduction (#885) builds a fresh seq at every use; nothing caches it. */
static int host_eduction_p(Value v);
static Value host_eduction_seq(Value v);
static Value host_seq_cell(Value v);
Value cljn_throw(Value v); /* 100_exceptions.c */
typedef struct HttpConns HttpConns; /* 155_http_connections.c */
/* Loopback HTTP server (T_HTTP_SERVER, ADR-0013 Gate 4): listener, the descriptor
 * of the request being answered (-1 between requests) and the owned connection
 * table of persistent connections (ADR-0025). GC leaf; the sweep closes and frees
 * all. No Clojure closure or OS address escapes into a Value. */
typedef struct { Obj h; int listen_fd; int conn_fd; HttpConns *conns; } HttpServer;
typedef struct { Obj h; Value inner; } TBox; /* T_TBOX (mapa/set transiente) */
/* T_REF: atom (kind 0), volatile (1), pending delay holding its thunk (2) or
 * realized delay holding its value (3) (issue #280). `meta` is the metadata
 * map of an atom, or NIL (#903). `watches` is the map of an atom's watch keys to
 * their functions, or NIL when it has none (#1129). `value`, `meta` and
 * `watches` are GC edges. */
typedef struct { Obj h; int64_t kind; Value value; Value meta; Value watches; } Ref;
/* Persistent 32-way bitmapped vector trie. A tail of up to 32 values gives
 * amortized O(1) conj; tree access and updates are O(log32 n). VNode.edit is NIL
 * for persistent nodes or an ownership token for transient nodes. */
#define VBITS 5
#define VWIDTH 32
#define VMASK 31
typedef struct { Obj h; Value edit; Value slots[VWIDTH]; } VNode; /* T_VNODE: children or elements. */
/* Persistent vector (T_VEC): element count, bit shift of the root level, root
 * and tail VNodes, the number of tail elements, and metadata (a GC edge). */
/* `h.hash` of a two-item vector that a map produced as an entry, the JVM's
 * clojure.lang.MapEntry (#1116): its class and dispatch key differ from a
 * vector's, its value and `=` do not. INVARIANT: only map_entry_new sets it;
 * every vector operation allocates an unmarked vector, as obj_alloc clears
 * `h.hash`, so conj, assoc, pop and with-meta give a plain vector. */
#define VEC_ENTRY_FLAG 1u
typedef struct {
    Obj h;
    int64_t count, shift;
    Value root, tail;
    int64_t tail_len;
    Value meta;
} PVec;
/* Transients share the element layout through tail_len and drop metadata. */
typedef struct { Obj h; int64_t count; int64_t shift; Value root; Value tail; int64_t tail_len; Value edit; } TVec; /* T_TVEC */
/* ABI: inline vector reads share the offsets declared in constants.rs. */
_Static_assert(offsetof(PVec, count) == offsetof(TVec, count), "vector count layout");
_Static_assert(offsetof(PVec, shift) == offsetof(TVec, shift), "vector shift layout");
_Static_assert(offsetof(PVec, root) == offsetof(TVec, root), "vector root layout");
_Static_assert(offsetof(PVec, tail) == offsetof(TVec, tail), "vector tail layout");
_Static_assert(offsetof(PVec, tail_len) == offsetof(TVec, tail_len), "vector tail length layout");
CLJN_INTERNAL Value pv_nth(PVec *v, int64_t i); /* fwd */

/* Types shared by the runtime modules (#1210). */
typedef struct { char *p; size_t len, cap; } SB;

typedef void (*GcFinalizer)(Obj *o);

/* One active cljn_try frame, linked to the enclosing one. `env` is the longjmp
 * target of cljn_throw; `saved_sp` and `saved_gc_disabled` restore the
 * shadow-stack depth and the no-GC nesting when an exception unwinds to it. */
typedef struct Handler {
    jmp_buf env;
    struct Handler *prev;
    size_t saved_sp;
    int saved_gc_disabled;
} Handler;

/* ABI: built-in dynamic Var IDs shared with the analyzer. VAR_PRINT_NS_MAPS is
 * *print-namespace-maps* (#642). */
enum {
    VAR_OUT = 0,
    VAR_ERR = 1,
    VAR_FLUSH = 2,
    VAR_IN = 3,
    VAR_ARGS = 4,
    VAR_PRINT_NS_MAPS = 5,
    NDYNVAR = 6
};
