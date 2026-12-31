/*
 * Instances of registered host classes without a dedicated runtime type
 * (ADR-0021): the Throwable family and java.lang.StackTraceElement (#325),
 * java.util.concurrent.atomic.AtomicLong (#326), java.lang.Thread (#358) and
 * clojure.lang.PersistentQueue (#363), whose slot 0 holds its items as a
 * persistent vector, front first, so `conj` appends and the sequence primitives
 * read the vector, clojure.lang.Repeat (#415), the infinite `(repeat x)` whose
 * slot 0 is `x`, java.net.URL (#409), an embedded resource whose slots are
 * its name and content, which `slurp` returns, java.util.UUID (#91), whose
 * slot 0 is the canonical lower-case text a `#uuid` literal reads as, and
 * java.util.Date (#90), whose slot 0 is the fixnum milliseconds since the Unix
 * epoch of an `#inst` literal, and clojure.lang.TaggedLiteral (#752), whose
 * slots are the tag symbol and the form. ReaderConditional (#851) holds its
 * form and Boolean splice flag. `cljn_random_uuid` draws random UUID text
 * from the operating system (#747), and `cljn_uuid_parse` reads UUID text as
 * `UUID/fromString` does (#896).
 *
 * A T_HOST object holds its fully qualified class name symbol and HOST_SLOTS
 * Values, or one per field of a deftype with more fields (#1387). The compiled core assigns the slots per class (Throwable: message,
 * cause, data; StackTraceElement: class, method, file and line; AtomicLong: its
 * value) and dispatches host members on the class symbol, which is also the
 * object's type key, so `type` returns it. Only mutable classes such as AtomicLong
 * write slots after construction (single-threaded runtime: no atomicity is
 * needed). UUIDs, instants and reader values compare and hash by their first
 * two slots. Other objects compare by identity.
 *
 * GC: the class symbol and every slot are edges (gc_mark); only the constructor
 * allocates. The collector is non-moving and non-generational, so a slot write
 * needs no barrier. ABI: counterparts in clojure-codegen/src/runtime_abi.rs
 * (`host_object_*` fields).
 */

#include <sys/random.h>

/* Abort unless `v` is a host object; generated callers guarantee the type. */
static HostObject *host_object_require(Value v) {
    if (obj_type(v) != T_HOST) {
        die("objeto do host: receptor inválido");
    }
    /* SAFETY: the type tag was checked above. */
    return (HostObject *)v;
}

/* The host object of class `cls` for the `n` items of vector `items`, more
 * than HOST_SLOTS, one slot each, with the count in `h.hash` (#1387). Kept out
 * of line so the common constructor keeps its constant-size path.
 * GC: roots `cls` and `items` across the allocation; every slot is initialized
 * before any later allocation. O(n). */
static __attribute__((noinline)) Value host_object_new_wide(Value cls, Value items, int64_t n) {
    gc_stack[gc_sp++] = cls;
    gc_stack[gc_sp++] = items;
    HostObject *o = (HostObject *)obj_alloc(HOST_OBJECT_BYTES(n), T_HOST);
    gc_sp -= 2;
    o->h.hash = (uint32_t)n;
    GC_INIT(o->cls, cls);
    for (int64_t i = 0; i < n; i++) {
        GC_INIT(o->slots[i], pv_nth((PVec *)items, i)); /* pv_nth allocates nothing (#1477) */
    }
    return (Value)o;
}

/*
 * Allocate an instance of class `cls` (a symbol) whose slots are the items of
 * vector `fields`, in order. It has HOST_SLOTS slots, the missing ones nil, or
 * one per item when there are more, as a deftype with more fields (#1387).
 *
 * GC: roots `cls` and `fields` across the allocation; every slot is initialized
 * before any later allocation. Fatal for a non-symbol class or a field vector
 * that is not a vector of at most HOST_MAX_SLOTS items. O(slots).
 */
Value cljn_host_object_new(Value cls, Value fields) {
    if (obj_type(cls) != T_SYM) {
        die("objeto do host: classe deve ser um símbolo");
    }
    if (!cljn_truthy(cljn_vectorp(fields))) {
        die("objeto do host: campos devem ser um vetor");
    }
    /* A transient vector shares the PVec element layout (00_types.c). */
    PVec *items = (PVec *)fields;
    int64_t n = items->count;
    if (n > HOST_SLOTS) {
        if (n > HOST_MAX_SLOTS) {
            die("objeto do host: campos demais");
        }
        return host_object_new_wide(cls, fields, n);
    }
    gc_stack[gc_sp++] = cls;
    gc_stack[gc_sp++] = fields;
    HostObject *o = (HostObject *)obj_alloc(HOST_OBJECT_BYTES(HOST_SLOTS), T_HOST);
    gc_sp -= 2;
    GC_INIT(o->cls, cls);
    for (int64_t i = 0; i < HOST_SLOTS; i++) {
        GC_INIT(o->slots[i], i < n ? pv_nth(items, i) : NIL); /* pv_nth allocates nothing (#1477) */
    }
    return (Value)o;
}

/* Slot 2: pending filter (pred in slot 0, collection in slot 1). */
#define LAZY_FILTER_PENDING MK_FIX(1)
/* Slot 2: pending fixnum range (next item in slot 0, end in slot 1, step in
 * slot 3), all immediates (#1515). */
#define LAZY_RANGE_PENDING MK_FIX(2)
static Value host_lazy_allocate(Value first, Value second, Value state);
static Value lazy_filter_step(Value pred, Value coll);
static __attribute__((noinline)) Value lazy_range_step(Value next, Value end, Value step);

/* Allocate a LazySeq around a compiler-generated zero-arity thunk without
 * an intermediate vector. The constructor roots body across allocation.
 * ABI: Runtime::lazy_seq in runtime_abi.rs. */
Value cljn_lazy_seq(Value body) {
    if (obj_type(body) != T_FN) die("lazy-seq: corpo deve ser uma função");
    return host_lazy_allocate(body, NIL, TRUEV);
}

/* The class name symbol of host object `v`, or nil for any other value. Does not
 * allocate. */
Value cljn_host_object_class(Value v) {
    return obj_type(v) == T_HOST ? ((HostObject *)v)->cls : NIL;
}

/* Whether `index` is a fixnum naming a slot of `o`: below HOST_SLOTS, which
 * every host object has, or below its larger count (#1387). Pure. */
static inline int host_slot_index_p(const HostObject *o, Value index) {
    if (!IS_FIX(index) || FIX(index) < 0) {
        return 0;
    }
    return FIX(index) < HOST_SLOTS || FIX(index) < (int64_t)host_slot_count(o);
}

/* Slot `index` (a fixnum below host_slot_count) of host object `v`. Fatal for
 * any other receiver or index. Does not allocate. */
Value cljn_host_object_slot(Value v, Value index) {
    HostObject *o = host_object_require(v);
    if (!host_slot_index_p(o, index)) {
        die("objeto do host: índice de campo inválido");
    }
    return o->slots[FIX(index)];
}

/* Store `value` in slot `index` (a fixnum below host_slot_count) of host object
 * `v` and return `value`; backs mutable classes such as AtomicLong and the
 * mutable fields of a deftype (#1387). GC: writes through the barrier. Fatal
 * for any other receiver or index. Does not allocate. */
Value cljn_host_object_set(Value v, Value index, Value value) {
    HostObject *o = host_object_require(v);
    if (!host_slot_index_p(o, index)) {
        die("objeto do host: índice de campo inválido");
    }
    GC_WRITE(o, o->slots[FIX(index)], value);
    return value;
}

/* Name of the PersistentQueue class symbol, compared by text. */
#define HOST_QUEUE_CLASS "clojure.lang.PersistentQueue"

/* Name of the class of embedded resources (#409), compared by text. */
#define HOST_URL_CLASS "java.net.URL"

/* Whether `v` is a host object of class `name` (a NUL-terminated qualified class
 * name). Does not allocate. */
static int host_class_p(Value v, const char *name) {
    if (obj_type(v) != T_HOST) {
        return 0;
    }
    /* SAFETY: the type tag was checked above, and cljn_host_object_new only
     * stores a symbol, which shares the Str layout, as the class. */
    const Str *cls = (const Str *)((HostObject *)v)->cls;
    return cls->len == strlen(name) && memcmp(cls->data, name, cls->len) == 0;
}

/* Whether v is a native Object, long (#1092), char or short (#1313) array or an ArrayList
 * (#1345), whose slot 0 holds its items as a transient vector. Does not allocate. */
static int host_object_array_p(Value v) {
    return host_class_p(v, "[Ljava.lang.Object;") || host_class_p(v, "[J") ||
           host_class_p(v, "[C") || host_class_p(v, "[S") || host_class_p(v, "java.util.ArrayList");
}

/* The private mutable storage of a checked native object array. No allocation. */
static Value host_object_array_items(Value v) {
    return ((HostObject *)v)->slots[0];
}

/* Whether `v` is a PersistentQueue host object. Does not allocate. */
static int host_queue_p(Value v) {
    return host_class_p(v, HOST_QUEUE_CLASS);
}

/* Name of the UUID class (#91), compared by text. */
#define HOST_UUID_CLASS "java.util.UUID"

/* Whether `v` is a java.util.UUID host object, whose slot 0 is its canonical
 * lower-case text, as `#uuid` literals build it. Does not allocate. */
static int host_uuid_p(Value v) {
    return host_class_p(v, HOST_UUID_CLASS);
}

/* Name of the instant class (#90), compared by text. */
#define HOST_INST_CLASS "java.util.Date"

/* Whether `v` is a java.util.Date host object, whose slot 0 is its fixnum
 * milliseconds since the Unix epoch, as `#inst` literals build it. Does not
 * allocate. */
static int host_inst_p(Value v) {
    return host_class_p(v, HOST_INST_CLASS);
}

/* Name of the tagged literal class (#752), compared by text. */
#define HOST_TAGGED_CLASS "clojure.lang.TaggedLiteral"

/* Whether `v` is a clojure.lang.TaggedLiteral host object, whose slots are its
 * tag symbol and its form. Does not allocate. */
static int host_tagged_p(Value v) {
    return host_class_p(v, HOST_TAGGED_CLASS);
}

/* Reader conditionals hold the form in slot 0 and a Boolean splice flag in
 * slot 1 (#851). Identifies the nominal host class without allocation. */
static int host_reader_conditional_p(Value v) {
    return host_class_p(v, "clojure.lang.ReaderConditional");
}

/* Whether `key` is the simple keyword spelled by the NUL-terminated `name`.
 * Does not allocate. */
static int host_keyword_is(Value key, const char *name) {
    if (obj_type(key) != T_KW) {
        return 0;
    }
    const Str *s = (const Str *)key;
    return s->len == strlen(name) && memcmp(s->data, name, s->len) == 0;
}

/* Looks up the keyword fields of the two reader value classes. Returns nf for
 * unsupported receivers and missing keys. Does not allocate. */
static Value host_reader_get(Value v, Value key, Value nf) {
    if (host_tagged_p(v)) {
        /* SAFETY: the nominal lookup checked the host object tag. */
        const HostObject *o = (const HostObject *)v;
        if (host_keyword_is(key, "tag")) {
            return o->slots[0];
        }
        return host_keyword_is(key, "form") ? o->slots[1] : nf;
    }
    if (host_reader_conditional_p(v)) {
        /* SAFETY: the nominal lookup checked the host object tag. */
        const HostObject *o = (const HostObject *)v;
        if (host_keyword_is(key, "form")) {
            return o->slots[0];
        }
        return host_keyword_is(key, "splicing?") ? o->slots[1] : nf;
    }
    return nf;
}

/* Whether v is a host object whose slots 0 and 1 participate in structural
 * equality and hashing: also java.io.File and its Path (#970), equal by path as
 * on the JVM. Does not allocate. */
static int host_value_class_p(Value v) {
    return host_uuid_p(v) || host_inst_p(v) || host_tagged_p(v) || host_reader_conditional_p(v)
           || host_class_p(v, "java.io.File") || host_class_p(v, "sun.nio.fs.UnixPath");
}

/* Whether `a` and `b` are host objects of the same value class. Does not
 * allocate. */
static int host_same_value_class(Value a, Value b) {
    return host_value_class_p(a) && host_value_class_p(b) &&
           cljn_equal_raw(((HostObject *)a)->cls, ((HostObject *)b)->cls);
}

/* Length of the canonical 8-4-4-4-12 UUID text, without the terminator. */
#define UUID_TEXT_LEN 36

/*
 * Write into `out` the canonical lower-case text of the version-4 UUID whose
 * random bits are `bytes` (#747): byte 6 takes version nibble 4 and byte 8 the
 * IETF variant bits 10, as java.util.UUID/randomUUID sets them. `out` holds
 * UUID_TEXT_LEN characters and a terminating NUL. Pure; does not allocate.
 */
static void uuid_v4_format(const uint8_t bytes[16], char out[UUID_TEXT_LEN + 1]) {
    static const char hex[] = "0123456789abcdef";
    char *p = out;
    for (int i = 0; i < 16; i++) {
        uint8_t b = bytes[i];
        if (i == 6) {
            b = (uint8_t)((b & 0x0f) | 0x40);
        } else if (i == 8) {
            b = (uint8_t)((b & 0x3f) | 0x80);
        }
        if (i == 4 || i == 6 || i == 8 || i == 10) {
            *p++ = '-';
        }
        *p++ = hex[b >> 4];
        *p++ = hex[b & 0x0f];
    }
    *p = '\0';
}

/*
 * `(__cljn-random-uuid)`: the canonical text of a fresh version-4 UUID (#747),
 * whose 122 random bits come from the operating system's CSPRNG through
 * getentropy(3), like the JVM's SecureRandom. The compiled core wraps the text
 * in a java.util.UUID host object.
 *
 * Errors: fatal (`die`) when the system cannot supply entropy, which on Linux
 * happens only without the getrandom syscall; nothing is returned in that case.
 * GC: allocates only the result string. ABI: runtime_abi.rs `random_uuid`
 * (nullary).
 */
Value cljn_random_uuid(void) {
    uint8_t bytes[16];
    char text[UUID_TEXT_LEN + 1];
    if (getentropy(bytes, sizeof bytes) != 0) {
        die("java.util.UUID/randomUUID: o sistema não forneceu bytes aleatórios");
    }
    uuid_v4_format(bytes, text);
    return cljn_str_from(text, UUID_TEXT_LEN);
}

/*
 * UUID text parsing for `UUID/fromString` (#896).
 *
 * `cljn_uuid_parse` applies the lenient JDK 21 `UUID.fromString` grammar that
 * the compiler reader applies to `#uuid` literals (clojure-reader
 * `uuid_literal.rs`): at most 36 UTF-16 units, exactly four dashes, and five
 * groups that each parse as `Long.parseLong(group, 16)` does, with an optional
 * `+`, whose low 32, 16, 16, 16 and 48 bits form the UUID. The result is the
 * canonical lower-case text a java.util.UUID host object keeps in slot 0, or
 * the JVM exception class and message of the failure.
 *
 * Only ASCII hexadecimal digits are accepted; the JDK also accepts other
 * Unicode decimal digits, which the reader rejects too.
 */

/* Exception class codes of a cljn_uuid_parse failure pair. ABI: the compiled
 * core's `__cljn-host-UUID-fromString-1` maps them to class symbols. */
#define UUID_PARSE_ILLEGAL_ARGUMENT 0
#define UUID_PARSE_NUMBER_FORMAT 1

/* Number of dash-separated groups in a UUID text. */
#define UUID_GROUPS 5

/* Capacity of a failure message: the longest has a 21-byte prefix and a text of
 * at most 36 UTF-16 units, that is, 108 UTF-8 bytes. */
#define UUID_MESSAGE_MAX 192

/* Bit width of each group, most significant first. */
static const int UUID_GROUP_BITS[UUID_GROUPS] = {32, 16, 16, 16, 48};

/* The number of UTF-16 units of the UTF-8 text `s[0..n)`: one per scalar value,
 * two for one outside the Basic Multilingual Plane. Pure. */
static size_t uuid_utf16_units(const char *s, size_t n) {
    size_t units = 0;
    for (size_t i = 0; i < n; i++) {
        unsigned char c = (unsigned char)s[i];
        if ((c & 0xC0) != 0x80) {
            units += c >= 0xF0 ? 2 : 1;
        }
    }
    return units;
}

/* The value of ASCII hexadecimal digit `c`, or -1. Pure. */
static int uuid_hex_digit(unsigned char c) {
    if (c >= '0' && c <= '9') {
        return c - '0';
    }
    if (c >= 'a' && c <= 'f') {
        return c - 'a' + 10;
    }
    if (c >= 'A' && c <= 'F') {
        return c - 'A' + 10;
    }
    return -1;
}

/*
 * Parse group `g[0..len)` as JDK 21 `Long.parseLong(s, begin, end, 16)` does,
 * accumulating negatively against -Long.MAX_VALUE so that overflow is caught at
 * the same digit. Returns -1 and stores the value in `*value` on success, -2 for
 * an empty group, or the index of the offending unit, which the JVM reports in
 * its NumberFormatException. A group never holds `-`, so it is non-negative.
 * Every unit before the offending one is ASCII, so the byte index is the
 * UTF-16 index. Pure.
 */
static int64_t uuid_parse_group(const char *g, size_t len, int64_t *value) {
    if (len == 0) {
        return -2;
    }
    size_t i = 0;
    if ((unsigned char)g[0] < '0') {
        if (g[0] != '+' || len == 1) {
            return g[0] == '+' ? 1 : 0;
        }
        i = 1;
    }
    const int64_t limit = -INT64_MAX;
    const int64_t multmin = limit / 16;
    int64_t result = 0;
    for (; i < len; i++) {
        int digit = uuid_hex_digit((unsigned char)g[i]);
        if (digit < 0 || result < multmin) {
            return (int64_t)i;
        }
        result *= 16;
        if (result < limit + digit) {
            return (int64_t)i;
        }
        result -= digit;
    }
    *value = -result;
    return -1;
}

/* Store in `start[0..UUID_GROUPS]` the byte offset of each group of `s[0..n)`
 * and, last, `n + 1`, so group `k` spans `start[k]..start[k + 1] - 1`. Returns
 * whether the text has exactly four dashes. Pure. */
static int uuid_group_starts(const char *s, size_t n, size_t start[UUID_GROUPS + 1]) {
    int dashes = 0;
    start[0] = 0;
    for (size_t i = 0; i < n; i++) {
        if (s[i] != '-') {
            continue;
        }
        if (++dashes == UUID_GROUPS) {
            return 0;
        }
        start[dashes] = i + 1;
    }
    start[UUID_GROUPS] = n + 1;
    return dashes == UUID_GROUPS - 1;
}

/* The failure pair `[class-code message]` of `cljn_uuid_parse`, where `length`
 * is the snprintf result for `message`, clamped to the UUID_MESSAGE_MAX buffer.
 * GC: allocates the message and the vector; the vector is built with collection
 * deferred, so the unrooted message survives it. */
static Value uuid_parse_failure(int class_code, const char *message, int length) {
    long bounded = length < 0 ? 0 : (length >= UUID_MESSAGE_MAX ? UUID_MESSAGE_MAX - 1 : length);
    Value text = cljn_str_from(message, bounded);
    return vec_two(MK_FIX(class_code), text);
}

/* Write the canonical text of the UUID whose groups hold `values` into `out`,
 * keeping the low UUID_GROUP_BITS of each group. Pure. */
static void uuid_canonical_text(const int64_t values[UUID_GROUPS], char out[UUID_TEXT_LEN + 1]) {
    uint64_t masked[UUID_GROUPS];
    for (int k = 0; k < UUID_GROUPS; k++) {
        uint64_t mask = (UINT64_C(1) << UUID_GROUP_BITS[k]) - 1;
        masked[k] = (uint64_t)values[k] & mask;
    }
    snprintf(out, UUID_TEXT_LEN + 1, "%08llx-%04llx-%04llx-%04llx-%012llx", (unsigned long long)masked[0],
             (unsigned long long)masked[1], (unsigned long long)masked[2], (unsigned long long)masked[3],
             (unsigned long long)masked[4]);
}

/*
 * `(__cljn-uuid-parse text)` for string `text`: the canonical lower-case UUID
 * text, as `UUID/fromString` reads it, or the vector `[class-code message]` of
 * the exception the JVM throws: UUID_PARSE_ILLEGAL_ARGUMENT with `UUID string
 * too large` or `Invalid UUID string: <text>`, or UUID_PARSE_NUMBER_FORMAT with
 * `` (empty group) or `Error at index <i> in: "<group>"`.
 *
 * Precondition: `text` is a T_STR; the compiled core checks it. GC: allocates
 * only the result; reads `text` before allocating. Complexity: O(length).
 * ABI: runtime_abi.rs `uuid_parse` (unary).
 */
Value cljn_uuid_parse(Value text) {
    const Str *s = (const Str *)text;
    char message[UUID_MESSAGE_MAX];
    size_t start[UUID_GROUPS + 1];
    if (uuid_utf16_units(s->data, s->len) > UUID_TEXT_LEN) {
        return uuid_parse_failure(UUID_PARSE_ILLEGAL_ARGUMENT, "UUID string too large", 21);
    }
    if (!uuid_group_starts(s->data, s->len, start)) {
        int n = snprintf(message, sizeof message, "Invalid UUID string: %.*s", (int)s->len, s->data);
        return uuid_parse_failure(UUID_PARSE_ILLEGAL_ARGUMENT, message, n);
    }
    int64_t values[UUID_GROUPS];
    for (int k = 0; k < UUID_GROUPS; k++) {
        const char *group = s->data + start[k];
        int len = (int)(start[k + 1] - 1 - start[k]);
        int64_t error = uuid_parse_group(group, (size_t)len, &values[k]);
        if (error == -2) {
            return uuid_parse_failure(UUID_PARSE_NUMBER_FORMAT, "", 0);
        }
        if (error >= 0) {
            int n = snprintf(message, sizeof message, "Error at index %lld in: \"%.*s\"", (long long)error, len,
                             group);
            return uuid_parse_failure(UUID_PARSE_NUMBER_FORMAT, message, n);
        }
    }
    char canonical[UUID_TEXT_LEN + 1];
    uuid_canonical_text(values, canonical);
    return cljn_str_from(canonical, UUID_TEXT_LEN);
}

/* Fixed dates (day 1 = proleptic Gregorian 0001-01-01) of the Unix epoch and
 * of 1582-10-15, the first Gregorian day of java.util.GregorianCalendar. */
#define INST_UNIX_EPOCH_FIXED 719163
#define INST_GREGORIAN_CUTOVER_FIXED 577736
#define INST_DAY_MILLIS 86400000LL

/* A civil date with an astronomical year (year 0 is 1 BC). */
typedef struct {
    int64_t year, month, day;
} InstDate;

/* The Gregorian date `shifted` days after 0000-03-01 (H. Hinnant's
 * civil_from_days, with 400-year cycles of 146097 days). */
static InstDate inst_gregorian_date(int64_t shifted) {
    int64_t era = (shifted >= 0 ? shifted : shifted - 146096) / 146097;
    int64_t doe = shifted - era * 146097;
    int64_t yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    int64_t doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    int64_t mp = (5 * doy + 2) / 153;
    InstDate date = {0, mp < 10 ? mp + 3 : mp - 9, doy - (153 * mp + 2) / 5 + 1};
    date.year = yoe + era * 400 + (date.month <= 2);
    return date;
}

/* The Julian date `shifted` days after Julian 0000-03-01: the same algorithm
 * with 4-year cycles of 1461 days and no century rule. */
static InstDate inst_julian_date(int64_t shifted) {
    int64_t era = (shifted >= 0 ? shifted : shifted - 1460) / 1461;
    int64_t doe = shifted - era * 1461;
    int64_t yoe = (doe - doe / 1460) / 365;
    int64_t doy = doe - 365 * yoe;
    int64_t mp = (5 * doy + 2) / 153;
    InstDate date = {0, mp < 10 ? mp + 3 : mp - 9, doy - (153 * mp + 2) / 5 + 1};
    date.year = yoe + era * 4 + (date.month <= 2);
    return date;
}

/* The date of fixed date `fixed` in the hybrid calendar of java.util.Date:
 * Gregorian from the 1582-10-15 cutover on, Julian before it. Gregorian
 * 0000-03-01 is fixed date -305 and Julian 0000-03-01 is fixed date -307. */
static InstDate inst_date_of(int64_t fixed) {
    if (fixed >= INST_GREGORIAN_CUTOVER_FIXED) {
        return inst_gregorian_date(fixed + 305);
    }
    return inst_julian_date(fixed + 307);
}

/* Append the text of an instant at epoch milliseconds `millis` in UTC: the
 * `#inst "yyyy-MM-ddTHH:mm:ss.SSS-00:00"` literal for pr and print, and the
 * `java.util.Date.toString` form `EEE MMM dd HH:mm:ss UTC yyyy` for str, whose
 * zone is always UTC natively. The year is the year of the era, as
 * SimpleDateFormat prints it, so year 0 prints as 0001. Does not allocate
 * beyond the growth of `b`. */
static void write_instant(SB *b, int64_t millis, int mode) {
    static const char *const weekdays[] = {"Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"};
    static const char *const months[] = {"Jan", "Feb", "Mar", "Apr", "May", "Jun",
                                         "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"};
    int64_t days = (millis >= 0 ? millis : millis - (INST_DAY_MILLIS - 1)) / INST_DAY_MILLIS;
    int64_t ms = millis - days * INST_DAY_MILLIS;
    int64_t fixed = days + INST_UNIX_EPOCH_FIXED;
    InstDate date = inst_date_of(fixed);
    long long year = (long long)(date.year > 0 ? date.year : 1 - date.year);
    int hour = (int)(ms / 3600000), minute = (int)(ms / 60000 % 60), second = (int)(ms / 1000 % 60);
    char text[64];
    if (mode == PRINT_STR) {
        /* Fixed date 1 is a Monday; the week does not depend on the calendar. */
        int weekday = (int)(((fixed % 7) + 7) % 7);
        snprintf(text, sizeof text, "%s %s %02d %02d:%02d:%02d UTC %lld", weekdays[weekday],
                 months[date.month - 1], (int)date.day, hour, minute, second, year);
    } else {
        snprintf(text, sizeof text, "#inst \"%04lld-%02d-%02dT%02d:%02d:%02d.%03d-00:00\"", year,
                 (int)date.month, (int)date.day, hour, minute, second, (int)(ms % 1000));
    }
    sb_str(b, text);
}

/* Name of the infinite repeat's class (#415), compared by text. */
#define HOST_REPEAT_CLASS "clojure.lang.Repeat"

/* Whether v has the lazy sequence representation from __cljn-lazy-seq. */
static int host_lazy_p(Value v) {
    return host_class_p(v, "clojure.lang.LazySeq");
}

/* Whether v is a known-nonempty Iterate sequence, independent of realization. */
static int host_iterate_p(Value v) {
    return host_class_p(v, "clojure.lang.Iterate");
}

/* Closure call implementation in 100_exceptions.c. */
CLJN_INTERNAL Value call_fn0(Value f);

/* Whether `v` is a clojure.core.Eduction from the compiled core's `eduction`
 * (#885): slot 0 holds its transducer, slot 1 its source and slot 2 a thunk
 * of a fresh `sequence` of them. Does not allocate. */
static int host_eduction_p(Value v) {
    return host_class_p(v, "clojure.core.Eduction");
}

/* A fresh seq of eduction `v`: () or a cons cell. Calls its thunk, so the
 * transducers run anew at every use, as the JVM's Eduction iterator does.
 * GC: the caller roots `v`; the result is neither cached nor rooted, so a
 * caller that allocates while it walks the result roots it first. Throws
 * what the transducers throw. */
static Value host_eduction_seq(Value v) {
    return call_fn0(((HostObject *)v)->slots[2]);
}

/* Whether `v` is a clojure.lang.Var host object (#366). Does not allocate. */
static int host_var_p(Value v) {
    return host_class_p(v, "clojure.lang.Var");
}

/* The current value of Var `v`: its getter (slot 1) called with no arguments,
 * which reads an active dynamic binding first. GC: the caller roots `v`; the
 * value stays reachable from the Var's root or binding. */
static Value host_var_value(Value v) {
    return call_fn0(((HostObject *)v)->slots[1]);
}

/* Realize the pending value of `seq` by its state marker: a filter cursor, a
 * fixnum range chunk or a thunk call. GC: the caller roots `seq`. */
static Value host_seq_pending(HostObject *seq, Value state) {
    if (state == LAZY_FILTER_PENDING) return lazy_filter_step(seq->slots[0], seq->slots[1]);
    if (state == LAZY_RANGE_PENDING) return lazy_range_step(seq->slots[0], seq->slots[1], seq->slots[3]);
    return call_fn0(seq->slots[0]);
}

/* Realize and cache one thunk, filter cursor or range chunk; normalize raw
 * bodies before caching. GC: the caller roots its owner, and a fresh non-seq
 * is rooted during conversion. */
static Value host_seq_value(HostObject *seq) {
    Value state = seq->slots[2];
    if (seq->slots[0] == NIL && state != LAZY_FILTER_PENDING) return seq->slots[1];
    Value result = host_seq_pending(seq, state);
    if (state == TRUEV && cljn_seqp(result) != TRUEV) {
        cljn_gc_push(result);
        result = cljn_seq(result);
        cljn_gc_popn(1);
    }
    GC_WRITE(seq, seq->slots[1], result);
    seq->slots[0] = NIL;
    seq->slots[2] = NIL; /* A range's immediate step may stay in slot 3. */
    return result;
}

/* Force `v`, the lazy seq that lazy seq `root` realized to, and cache the
 * concrete seq it yields in `root` too. Out of line, so the common single
 * level of host_lazy_force keeps no extra registers. GC: the caller roots
 * `root`, which links to `v`. */
static __attribute__((noinline)) Value host_lazy_force_nested(Value root, Value v) {
    do {
        v = host_seq_value((HostObject *)v);
    } while (host_lazy_p(v));
    GC_WRITE(((HostObject *)root), ((HostObject *)root)->slots[1], v);
    return v;
}

/* host_lazy_force for lazy seq `v`. Out of line, so each caller inlines only
 * the lazy test, as the compiler did before the write barrier grew this body.
 * One level needs no store here, as host_seq_value cached its value already.
 * GC: the root links to every nested lazy object and its thunk during calls.
 * A thrown value bypasses the current store; cljn_try restores the roots. */
static __attribute__((noinline)) Value host_lazy_force_lazy(Value v) {
    HostObject *seq = (HostObject *)v;
    if (seq->slots[0] == NIL && seq->slots[2] == NIL && !host_lazy_p(seq->slots[1])) return seq->slots[1];
    Value root = v;
    cljn_gc_push(root);
    v = host_seq_value(seq);
    if (host_lazy_p(v)) {
        v = host_lazy_force_nested(root, v);
    }
    cljn_gc_popn(1);
    return v;
}

/* Force a lazy seq up to the first concrete seq and memoize each successful
 * thunk call. Nil in slot 0 marks a completed thunk, including empty results.
 * Any other value is returned as is. GC: as host_lazy_force_lazy. */
static inline Value host_lazy_force(Value v) {
    return host_lazy_p(v) ? host_lazy_force_lazy(v) : v;
}

/* Realize the cell needed for first or rest. Looking up an Iterate as a
 * sequence may leave it pending; reading its cell is the forcing operation. */
static Value host_seq_cell(Value v) {
    if (host_eduction_p(v)) return host_eduction_seq(v);
    v = host_lazy_force(v);
    if (!host_iterate_p(v)) return v;
    cljn_gc_push(v);
    Value cell = host_seq_value((HostObject *)v);
    cljn_gc_popn(1);
    return cell;
}

/* Whether `v` is an infinite `(repeat x)` sequence (#415): a clojure.lang.Repeat
 * host object whose slot 0 is `x`; its first item is `x` and its rest is
 * itself. Does not allocate. */
static int host_repeat_p(Value v) {
    return host_class_p(v, HOST_REPEAT_CLASS);
}

/* Throw `{:kind :infinite-sequence :operation <operation>}` for an operation
 * that would never end on a known infinite sequence, where the JVM does not
 * terminate. GC: allocates the map with collection disabled. Does not return. */
static void host_infinite_sequence(const char *operation) {
    maybe_gc();
    gc_disabled++;
    Value m = cljn_map_alloc(2);
    cljn_map_set(m, 0, cljn_kw("kind", 4), cljn_kw("infinite-sequence", 17));
    cljn_map_set(m, 1, cljn_kw("operation", 9), cljn_kw(operation, (long)strlen(operation)));
    gc_disabled--;
    cljn_throw(m);
}

/*
 * Throw `{:kind :jvm-unsupported-operation :message m :op op :class c}` when `v`
 * is a Java handle (#602), where `c` is the binary name of its class; return
 * for any other value. Core operations call it only on their failure path,
 * after every supported type, so the fast paths pay nothing.
 *
 * GC: reads the class name before allocating; the map is built with
 * collection disabled. `v` is not used once the map exists.
 */
static void java_unsupported_check(Value v, const char *op) {
    if (obj_type(v) != T_JAVA || !jvm_hooks.class_name) {
        return;
    }
    SB name;
    sb_init(&name);
    jvm_hooks.class_name(&name, ((JavaHandle *)v)->ref);
    SB message;
    sb_init(&message);
    sb_str(&message, "operação ");
    sb_str(&message, op);
    sb_str(&message, " não suportada em ");
    sb_write(&message, name.p, name.len);
    maybe_gc();
    gc_disabled++;
    Value m = cljn_map_alloc(4);
    cljn_map_set(m, 0, cljn_kw("kind", 4), cljn_kw("jvm-unsupported-operation", 25));
    cljn_map_set(m, 1, cljn_kw("message", 7), cljn_str_from(message.p, (long)message.len));
    cljn_map_set(m, 2, cljn_kw("op", 2), cljn_str_from(op, (long)strlen(op)));
    cljn_map_set(m, 3, cljn_kw("class", 5), cljn_str_from(name.p, (long)name.len));
    gc_disabled--;
    free(name.p);
    free(message.p);
    cljn_throw(m);
}

/* Whether `v` is an embedded resource: a java.net.URL host object whose slot 0
 * is its resource name and slot 1 its UTF-8 content string (#409), built by the
 * compiled core's `__cljn-resource`. Does not allocate. */
CLJN_INTERNAL int host_url_p(Value v) {
    return host_class_p(v, HOST_URL_CLASS);
}

/* The path string of `v` when it is a java.io.File host object (#431), whose
 * slot 0 is its normalized path, else `v` itself: `slurp` and `spit` accept a
 * File as clojure.java.io does (#970). Does not allocate. */
CLJN_INTERNAL Value host_file_path_or_self(Value v) {
    return host_class_p(v, "java.io.File") ? ((HostObject *)v)->slots[0] : v;
}

/* The item vector of PersistentQueue `q`. Does not allocate. */
static Value host_queue_items(Value q) {
    return ((HostObject *)q)->slots[0];
}

/*
 * A new PersistentQueue holding the items of `q` followed by `x`; `q` is
 * unchanged. GC: roots `q` and `x` across the vector append and the allocation.
 * O(log32 n) for the append.
 */
static Value host_queue_conj(Value q, Value x) {
    gc_stack[gc_sp++] = q;
    gc_stack[gc_sp++] = x;
    Value items = cljn_vec_conj(host_queue_items(q), x);
    gc_stack[gc_sp - 1] = items;
    HostObject *o = (HostObject *)obj_alloc(HOST_OBJECT_BYTES(HOST_SLOTS), T_HOST);
    GC_INIT(o->cls, ((HostObject *)gc_stack[gc_sp - 2])->cls);
    GC_INIT(o->slots[0], gc_stack[gc_sp - 1]);
    for (int i = 1; i < HOST_SLOTS; i++) {
        o->slots[i] = NIL;
    }
    gc_sp -= 2;
    return (Value)o;
}

/* ---- Generic JVM bridge seam (ADR-0024 amendment, #459) ---- */

/* Opcodes of `__cljn-jvm` that the analyzer emits (clojure-analyzer
 * jvm_interop.rs). ABI: keep in sync with JvmOp. */
enum { JVM_OP_CALL = 1, JVM_OP_HANDLE_P = 5, JVM_OP_HANDLE_INSTANCE_P = 6,
       JVM_OP_ENABLED_P = 7 };

/*
 * Core collection operation `op` (JAVA_COUNT … JAVA_EMPTY) on Java handle
 * `coll` (#600): `count`, `get`, `nth`, `contains?` or `empty?` by the rules
 * of clojure.lang.RT, through the bridge. Returns `not_found` for an absent key
 * or index; throws :jvm-unsupported-operation when `coll` has no matching
 * interface (#602).
 *
 * GC: `coll`, `key` and `not_found` stay rooted across the bridge call, which
 * allocates the converted result. Requires the bridge hooks, as every handle.
 */
static Value java_collection(int op, Value coll, Value key, Value not_found) {
    static const char *const names[] = {"count", "get", "nth", "contains?", "empty?"};
    cljn_gc_push(coll);
    cljn_gc_push(key);
    cljn_gc_push(not_found);
    Value r = jvm_hooks.collection(op, ((JavaHandle *)coll)->ref, key, not_found);
    cljn_gc_popn(3);
    if (r == MNODEKEY) {
        java_unsupported_check(coll, names[op]);
    }
    return r;
}

/*
 * The first `limit` items (all when negative) of Java handle `coll` as a
 * native list, EMPTY when it has none (#599): the elements of an Iterable, or
 * `[k v]` vectors of a Map's entries, as RT.seq walks them. The list is eager:
 * it holds every requested item. An object that is neither throws
 * :jvm-unsupported-operation naming `op` (#602).
 *
 * GC: `coll` stays rooted across the bridge call, which allocates the list.
 */
static Value java_items(Value coll, long limit, const char *op) {
    cljn_gc_push(coll);
    Value items = jvm_hooks.items(((JavaHandle *)coll)->ref, limit);
    cljn_gc_popn(1);
    if (items == MNODEKEY) {
        java_unsupported_check(coll, op);
    }
    return items;
}

/*
 * `(.close handle)` for `close` and `with-open` on a Java handle (#602); nil.
 * A Java exception from close propagates as a Java handle, as on the JVM.
 *
 * GC: allocates the member payload; `handle` and the payload stay rooted on
 * the shadow stack across the bridge call. Requires the bridge hooks.
 */
CLJN_INTERNAL Value java_close(Value handle) {
    cljn_gc_push(handle);
    Value payload = cljn_str_from("close", 5);
    cljn_gc_push(payload);
    payload = cljn_cons(payload, EMPTY);
    gc_stack[gc_sp - 1] = payload;
    jvm_hooks.op(MK_FIX(JVM_OP_CALL), handle, payload);
    cljn_gc_popn(2);
    return NIL;
}

/*
 * `(__cljn-jvm opcode subject payload)`: one generic JVM-bridge operation.
 *
 * Opcode 5 (is `subject` a Java handle?) and opcode 6 on a non-handle answer
 * natively, so `catch` and guarded member calls never start the JVM for
 * native values. Opcode 7 tests whether a bridge is installed. Without it,
 * a request for a Java operation throws `{:kind :jvm-interop-disabled}`.
 *
 * GC: `subject` and `payload` are rooted by the generated caller. Allocation and
 * rooting of results belong to the bridge. ABI: runtime_abi.rs `jvm` (ternary).
 */
Value cljn_jvm(Value opcode, Value subject, Value payload) {
    if (FIX(opcode) == JVM_OP_ENABLED_P) return b2v(jvm_hooks.op != NULL);
    if (FIX(opcode) == JVM_OP_HANDLE_P) {
        return obj_type(subject) == T_JAVA ? TRUEV : FALSEV;
    }
    if (FIX(opcode) == JVM_OP_HANDLE_INSTANCE_P
        && obj_type(cljn_nth(payload, MK_FIX(0))) != T_JAVA) {
        return FALSEV;
    }
    if (!jvm_hooks.op) {
        Value m = cljn_map_alloc(2);
        cljn_map_set(m, 0, cljn_kw("kind", 4), cljn_kw("jvm-interop-disabled", 20));
        const char *msg = "interop JVM não habilitado neste build";
        cljn_map_set(m, 1, cljn_kw("message", 7), cljn_str_from(msg, (long)strlen(msg)));
        return cljn_throw(m);
    }
    return jvm_hooks.op(opcode, subject, payload);
}
