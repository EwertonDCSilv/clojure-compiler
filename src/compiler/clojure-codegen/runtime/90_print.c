
/*
 * Deterministic Value formatting and output.
 *
 * Formatting first builds an owned temporary byte buffer. print writes through
 * the current *out* Writer; string conversion copies the bytes into a GC object.
 * Ownership: every temporary SB buffer is freed by its caller.
 */
/* Start an empty buffer with a 32-byte owned allocation. */
CLJN_INTERNAL void sb_init(SB *b) { b->cap = 32; b->len = 0; b->p = xalloc(b->cap); }
/*
 * Ensure room for `extra` more bytes, growing the buffer at most once (#475).
 *
 * Capacity doubles until it fits, so repeated appends stay amortized O(1).
 * Ownership: the caller keeps owning `b->p`. Fatal on size overflow or OOM.
 */
CLJN_INTERNAL void sb_reserve(SB *b, size_t extra) {
    if (extra > SIZE_MAX - b->len) {
        die("sem memória");
    }
    size_t need = b->len + extra;
    if (need <= b->cap) {
        return;
    }
    size_t cap = b->cap ? b->cap : 32; /* INVARIANT: doubling needs cap > 0. */
    while (cap < need) {
        cap = (cap > SIZE_MAX / 2) ? need : cap * 2;
    }
    b->p = xrealloc(b->p, cap);
    b->cap = cap;
}
/* Append `n` bytes from `s` with one capacity check and one memcpy. */
CLJN_INTERNAL void sb_write(SB *b, const char *s, size_t n) {
    if (n == 0) {
        return;
    }
    sb_reserve(b, n);
    memcpy(b->p + b->len, s, n);
    b->len += n;
}
/* Append the NUL-terminated string `s`. */
CLJN_INTERNAL void sb_str(SB *b, const char *s) { sb_write(b, s, strlen(s)); }

/* Formatting styles of the printer (#350). A nested value is printed in
 * PRINT_READABLE under PRINT_STR, as the JVM prints collection elements for str. */
enum print_mode {
    PRINT_RAW = 0,      /* print/println: strings and chars raw at every level */
    PRINT_STR = 1,      /* str: raw string/char and "" for nil at the top level */
    PRINT_READABLE = 2, /* pr/prn/pr-str: quoted strings and named chars */
};
static void write_val(SB *b, Value v, int mode);
/* -- Map entries and namespace maps (#642) -------------------------------- */

/* Visitor over one map entry; a nonzero result stops the traversal. */
typedef int (*MapVisit)(void *ctx, Value k, Value v);

/* Visit the entries of HAMT subtree `node` in print order; returns 1 when `f`
 * stopped the traversal. Does not allocate. */
static int map_visit_hamt(Value node, MapVisit f, void *ctx) {
    if (obj_type(node) == T_MCOLL) {
        MColl *c = (MColl *)node;
        for (int64_t i = 0; i < c->n; i++) {
            if (f(ctx, c->pairs[2 * i], c->pairs[2 * i + 1])) return 1;
        }
        return 0;
    }
    MNode *nd = (MNode *)node;
    int cnt = __builtin_popcount(nd->bitmap);
    for (int idx = 0; idx < cnt; idx++) {
        Value k = nd->arr[2 * idx];
        int stop = k == MNODEKEY ? map_visit_hamt(nd->arr[2 * idx + 1], f, ctx)
                                 : f(ctx, k, nd->arr[2 * idx + 1]);
        if (stop) return 1;
    }
    return 0;
}

/* Visit the entries of sorted-map subtree `node` in ascending key order. */
static int map_visit_tree(Value node, MapVisit f, void *ctx) {
    if (node == NIL) return 0;
    TNode *h = (TNode *)node;
    if (map_visit_tree(h->left, f, ctx)) return 1;
    if (f(ctx, h->key, h->val)) return 1;
    return map_visit_tree(h->right, f, ctx);
}

/* Visit the entries of map `m` (T_MAP, T_HMAP or T_SMAP) in print order;
 * returns 1 when `f` stopped the traversal. Does not allocate. O(n). */
static int map_visit(Value m, MapVisit f, void *ctx) {
    switch (obj_type(m)) {
        case T_MAP: {
            Map *x = (Map *)m;
            for (int64_t i = 0; i < x->n; i++) {
                if (f(ctx, x->kv[2 * i], x->kv[2 * i + 1])) return 1;
            }
            return 0;
        }
        case T_HMAP: return map_visit_hamt(((HMap *)m)->root, f, ctx);
        default: return map_visit_tree(((Sorted *)m)->root, f, ctx);
    }
}

/* The namespace that every key of a map shares, collected by lift_visit_key:
 * `ns` is the first qualified key and `slash` the length of its namespace. */
typedef struct { const Str *ns; size_t slash; } NsLift;

/* Record key `k` in the NsLift `ctx`; stops (returns 1) at a key that is not a
 * namespaced keyword or symbol, or whose namespace differs, as `lift-ns` does. */
static int lift_visit_key(void *ctx, Value k, Value v) {
    (void)v;
    NsLift *l = (NsLift *)ctx;
    if (!is_named(k)) return 1;
    const Str *s = (const Str *)k;
    size_t slash = named_slash(s);
    if (slash >= s->len) return 1;
    if (l->ns == NULL) {
        l->ns = s;
        l->slash = slash;
        return 0;
    }
    return slash != l->slash || memcmp(s->data, l->ns->data, slash) != 0;
}

/* When *print-namespace-maps* is true and every key of non-empty map `m` is a
 * keyword or symbol of one namespace, store that namespace's key in `*ns` and
 * return the byte length of its `ns/` prefix; otherwise return 0. As Clojure
 * 1.12.5 `lift-ns`, the entries keep the map's own order. Does not allocate. */
static size_t map_lift_prefix(Value m, const Str **ns) {
    Value on = dynvar_get(VAR_PRINT_NS_MAPS);
    if (on == NIL || on == FALSEV) return 0;
    NsLift l = {NULL, 0};
    if (map_visit(m, lift_visit_key, &l) || l.ns == NULL) return 0;
    *ns = l.ns;
    return l.slash + 1;
}

/* Output state of one map's entries: `strip` is the shared `ns/` prefix length
 * removed from every key (0 keeps keys whole); `first` is 1 before any entry. */
typedef struct { SB *b; int mode; size_t strip; int first; } MapOut;

/* Append entry `k v` of the MapOut `ctx`, after a `, ` separator when due.
 * A stripped key is a keyword or symbol printed without its namespace. */
static int map_out_entry(void *ctx, Value k, Value v) {
    MapOut *o = (MapOut *)ctx;
    if (!o->first) sb_str(o->b, ", ");
    o->first = 0;
    if (o->strip == 0) {
        write_val(o->b, k, o->mode);
    } else {
        const Str *s = (const Str *)k;
        if (obj_type(k) == T_KW) sb_putc(o->b, ':');
        sb_write(o->b, s->data + o->strip, s->len - o->strip);
    }
    sb_putc(o->b, ' ');
    write_val(o->b, v, o->mode);
    return 0;
}

static Value record_key(const Record *r, int64_t i); /* fwd (60_records_and_dispatch.c) */
/* Append record `r` as `#Type{k v, ...}`: the fields in declaration order, then
 * the extension entries, as the JVM's print-map of a record (ADR-0036), which
 * never lifts a namespace. GC: values may run print-method hooks that collect;
 * the caller roots `r`. */
static void write_record(SB *b, const Record *r, int mode) {
    sb_putc(b, '#');
    if (obj_type(r->type_name) == T_KW) {
        const Str *n = (const Str *)r->type_name;
        sb_write(b, n->data, n->len);
    }
    MapOut o = {b, mode, 0, 1};
    sb_putc(b, '{');
    for (int64_t i = 0; i < r->n; i++) map_out_entry(&o, record_key(r, i), r->vals[i]);
    if (r->map != NIL) map_visit(r->map, map_out_entry, &o);
    sb_putc(b, '}');
}

/* Append map `m` as `{k v, ...}`, or as `#:ns{...}` when `lift` is set and
 * map_lift_prefix finds a shared namespace (#642); write_record prints a
 * record's body itself, without lifting.
 * GC: values may run print-method hooks that collect; `m` must be rooted by the
 * caller, which also keeps alive the key that `ns` points into. */
static void write_map(SB *b, Value m, int mode, int lift) {
    MapOut o = {b, mode, 0, 1};
    const Str *ns = NULL;
    if (lift) o.strip = map_lift_prefix(m, &ns);
    if (o.strip) {
        sb_str(b, "#:");
        sb_write(b, ns->data, o.strip - 1);
    }
    sb_putc(b, '{');
    map_visit(m, map_out_entry, &o);
    sb_putc(b, '}');
}
/* Append the elements of HAMT subtree `node` separated by spaces; `*first`
 * records across recursive calls whether a separator is due. */
static void sb_write_hset(SB *b, Value node, int mode, int *first) {
    if (obj_type(node) == T_MCOLL) {
        MColl *c = (MColl *)node;
        for (int64_t i = 0; i < c->n; i++) {
            if (!*first) sb_putc(b, ' ');
            *first = 0;
            write_val(b, c->pairs[2 * i], mode);
        }
        return;
    }
    MNode *nd = (MNode *)node;
    int cnt = __builtin_popcount(nd->bitmap);
    for (int idx = 0; idx < cnt; idx++) {
        Value k = nd->arr[2 * idx];
        if (k == MNODEKEY) { sb_write_hset(b, nd->arr[2 * idx + 1], mode, first); }
        else {
            if (!*first) sb_putc(b, ' ');
            *first = 0;
            write_val(b, k, mode);
        }
    }
}
/* In-order traversal prints a sorted set in ascending order. */
static void sb_write_tree(SB *b, Value node, int mode, int *first) {
    if (node == NIL) return;
    TNode *h = (TNode *)node;
    sb_write_tree(b, h->left, mode, first);
    if (!*first) sb_putc(b, ' ');
    *first = 0;
    write_val(b, h->key, mode);
    sb_write_tree(b, h->right, mode, first);
}
/* Render a StringBuilder (#324): `str` yields its content; print shows a JVM-like
 * #object without the identity hash, which has no native counterpart. Appends to
 * the temporary buffer `b` only; does not allocate GC objects. */
static void write_string_builder(SB *b, const StrBuilder *x, int mode) {
    if (mode != PRINT_STR) {
        sb_str(b, "#object[java.lang.StringBuilder \"");
    }
    sb_write(b, x->buf, x->len);
    if (mode != PRINT_STR) {
        sb_str(b, "\"]");
    }
}
/* Host object slots (#325), as assigned by the compiled core. */
enum { THROWABLE_MESSAGE = 0, THROWABLE_CAUSE = 1, THROWABLE_DATA = 2 };
/* Slots of a java.lang.StackTraceElement host object. */
enum { FRAME_CLASS = 0, FRAME_METHOD = 1, FRAME_FILE = 2, FRAME_LINE = 3 };
/* Bound on the cause chain walked by print, against cycles. */
enum { THROWABLE_CHAIN_MAX = 64 };

/* Whether class name symbol `cls` is exactly `name`. Pure. */
static int print_class_is(Value cls, const char *name) {
    const Str *s = (const Str *)cls;
    return s->len == strlen(name) && memcmp(s->data, name, s->len) == 0;
}

/* Render a java.lang.StackTraceElement (#325): `str` gives the JVM toString
 * `class.method(file:line)` (`(file)` without a line, `(Unknown Source)` without a
 * file); print gives Clojure's `[class method file line]`. Appends to `b` only. */
static void write_stack_frame(SB *b, const HostObject *x, int mode) {
    Value file = x->slots[FRAME_FILE], line = x->slots[FRAME_LINE];
    if (mode != PRINT_STR) {
        sb_putc(b, '[');
        write_val(b, x->slots[FRAME_CLASS], PRINT_RAW);
        sb_putc(b, ' ');
        write_val(b, x->slots[FRAME_METHOD], PRINT_RAW);
        sb_putc(b, ' ');
        write_val(b, file, mode);
        sb_putc(b, ' ');
        write_val(b, line, mode);
        sb_putc(b, ']');
        return;
    }
    write_val(b, x->slots[FRAME_CLASS], 1);
    sb_putc(b, '.');
    write_val(b, x->slots[FRAME_METHOD], 1);
    if (file == NIL) {
        sb_str(b, "(Unknown Source)");
        return;
    }
    sb_putc(b, '(');
    write_val(b, file, 1);
    if (IS_FIX(line) && FIX(line) >= 0) {
        sb_putc(b, ':');
        write_val(b, line, 1);
    }
    sb_putc(b, ')');
}

/* The JVM toString of a throwable: its class, then ": message" when the message
 * is non-nil; an ExceptionInfo adds " " and its data map. Appends to `b` only. */
static void write_throwable_text(SB *b, const HostObject *x) {
    write_val(b, x->cls, 1);
    if (x->slots[THROWABLE_MESSAGE] != NIL) {
        sb_str(b, ": ");
        write_val(b, x->slots[THROWABLE_MESSAGE], 1);
    }
    if (print_class_is(x->cls, "clojure.lang.ExceptionInfo")) {
        sb_putc(b, ' ');
        write_val(b, x->slots[THROWABLE_DATA], PRINT_READABLE);
    }
}

/* One `{:type class :message m}` entry of a printed throwable's `:via`, with
 * `:data` when present; the message and data use `mode`. Appends to `b` only. */
static void write_throwable_via(SB *b, const HostObject *x, int mode) {
    sb_str(b, "{:type ");
    write_val(b, x->cls, PRINT_RAW);
    sb_str(b, ", :message ");
    write_val(b, x->slots[THROWABLE_MESSAGE], mode);
    if (x->slots[THROWABLE_DATA] != NIL) {
        sb_str(b, ", :data ");
        write_val(b, x->slots[THROWABLE_DATA], mode);
    }
    sb_putc(b, '}');
}

/* The innermost cause of throwable `x`, following at most THROWABLE_CHAIN_MAX
 * links (a guard against cycles). Pure. */
static const HostObject *throwable_root(const HostObject *x) {
    for (int i = 0; i < THROWABLE_CHAIN_MAX; i++) {
        Value cause = x->slots[THROWABLE_CAUSE];
        if (obj_type(cause) != T_HOST) {
            break;
        }
        x = (const HostObject *)cause;
    }
    return x;
}

/* Print a throwable as one line `#error {:cause m :data d :via [...] :trace []}`:
 * the root cause's message and data, then the cause chain outermost first (at
 * most THROWABLE_CHAIN_MAX entries). `:trace` is empty because native frames are
 * not reported; the JVM prints the same keys over several lines with frames.
 * Messages and data use `mode` (raw or readable). Appends to `b` only. */
static void write_throwable(SB *b, const HostObject *x, int mode) {
    const HostObject *root = throwable_root(x);
    sb_str(b, "#error {:cause ");
    write_val(b, root->slots[THROWABLE_MESSAGE], mode);
    if (root->slots[THROWABLE_DATA] != NIL) {
        sb_str(b, ", :data ");
        write_val(b, root->slots[THROWABLE_DATA], mode);
    }
    sb_str(b, ", :via [");
    for (int i = 0; i < THROWABLE_CHAIN_MAX; i++) {
        write_throwable_via(b, x, mode);
        if (x == root) {
            break;
        }
        sb_putc(b, ' ');
        x = (const HostObject *)x->slots[THROWABLE_CAUSE];
    }
    sb_str(b, "], :trace []}");
}

/* Render a host object shown as `#object[cls "text"]` (#326, #358), slot 0
 * holding the value of AtomicLong and AtomicReference (#1079), the text of Thread,
 * java.net.URI (#1309) and java.time.Instant (#1314), the path of java.io.File
 * (#431) and sun.nio.fs.UnixPath (#970), or the name of clojure.lang.Namespace
 * (#901). `str` gives the slot alone; print adds the JVM-like frame without the
 * identity hash. Appends to `b` only. */
static void write_object_form(SB *b, const HostObject *x, int mode) {
    if (mode != PRINT_STR) {
        sb_str(b, "#object[");
        write_val(b, x->cls, 1);
        sb_str(b, " \"");
    }
    write_val(b, x->slots[0], 1);
    if (mode != PRINT_STR) {
        sb_str(b, "\"]");
    }
}

/* Render native writer `w`: a string writer (#970) is a java.io.StringWriter, so
 * `str` gives its text and print the `#object[java.io.StringWriter "text"]` frame
 * without the identity hash; other writers keep `#<obj>`. Appends to `b` only. */
static void write_writer(SB *b, const Writer *w, int mode) {
    if (w->kind != WR_STRING) {
        sb_str(b, "#<obj>");
        return;
    }
    if (mode != PRINT_STR) {
        sb_str(b, "#object[java.io.StringWriter \"");
    }
    sb_write(b, w->buf, w->len);
    if (mode != PRINT_STR) {
        sb_str(b, "\"]");
    }
}

/* Append a host object's class name as text, or the readable object form.
 * The JVM includes an identity hash in these forms. No GC allocation. */
static void write_class_object(SB *b, Value cls, int mode) {
    if (mode == PRINT_STR) {
        write_val(b, cls, PRINT_STR);
        return;
    }
    sb_str(b, "#object[");
    write_val(b, cls, PRINT_STR);
    sb_str(b, " \"");
    write_val(b, cls, PRINT_STR);
    sb_str(b, "\"]");
}

/* Append the text of the instant at epoch milliseconds `millis` (#90). */
static void write_instant(SB *b, int64_t millis, int mode); /* fwd: 98_host_objects.c */

/* Prints reader value classes, returning 1 if handled. The caller keeps x
 * rooted while recursively rendering its form to the borrowed buffer. */
static int write_host_reader_value(SB *b, const HostObject *x, int mode) {
    if (print_class_is(x->cls, "clojure.lang.ReaderConditional")) {
        if (mode == PRINT_STR) {
            sb_str(b, "clojure.lang.ReaderConditional");
            return 1;
        }
        sb_str(b, x->slots[1] == TRUEV ? "#?@" : "#?");
        write_val(b, x->slots[0], mode);
        return 1;
    }
    if (!print_class_is(x->cls, "clojure.lang.TaggedLiteral")) {
        return 0;
    }
    if (mode == PRINT_STR) {
        sb_str(b, "clojure.lang.TaggedLiteral");
        return 1;
    }
    sb_putc(b, '#');
    write_val(b, x->slots[0], mode);
    sb_putc(b, ' ');
    write_val(b, x->slots[1], mode);
    return 1;
}

/* Render host object `x` (#325) in print mode `mode`. A Var (#366)
 * prints as #'ns/name; Object (#810) and PersistentQueue (#363) omit the
 * JVM identity hash; a Pattern (ADR-0022) as #"source", or its
 * source for str; an instant (#90) and a UUID (#91) as their #inst and #uuid
 * literals, or Date.toString and the UUID text for str; a tagged literal
 * (#752) or reader conditional (#851) with its reader syntax, or its class
 * name for str. */
static void write_host_object(SB *b, const HostObject *x, int mode) {
    if (print_class_is(x->cls, "clojure.lang.Var")) {
        sb_str(b, "#'"); /* a Var (#366) prints #'ns/name for str and print */
        write_val(b, x->slots[0], 1);
        return;
    }
    if (host_object_array_p((Value)x) || print_class_is(x->cls, "java.lang.Object") ||
        print_class_is(x->cls, "clojure.lang.PersistentQueue")) {
        write_class_object(b, x->cls, mode);
        return;
    }
    if (print_class_is(x->cls, "java.util.regex.Pattern")) {
        /* ADR-0022: str gives the source; pr and print the #"source" literal. */
        sb_str(b, mode == PRINT_STR ? "" : "#\"");
        write_val(b, x->slots[0], 1);
        sb_str(b, mode == PRINT_STR ? "" : "\"");
        return;
    }
    if (print_class_is(x->cls, "java.util.Date")) {
        write_instant(b, FIX(x->slots[0]), mode); /* #90 */
        return;
    }
    if (write_host_reader_value(b, x, mode)) {
        return;
    }
    if (print_class_is(x->cls, "java.util.UUID")) {
        /* A UUID (#91): str gives the text; pr and print the #uuid literal. */
        sb_str(b, mode == PRINT_STR ? "" : "#uuid \"");
        write_val(b, x->slots[0], 1);
        sb_str(b, mode == PRINT_STR ? "" : "\"");
        return;
    }
    if (print_class_is(x->cls, "clojure.lang.Repeat")) {
        /* An infinite repeat (#415) never finishes printing on the JVM. The
         * throw leaks the temporary buffer `b`, as a throwing print-method does. */
        host_infinite_sequence("print");
    }
    if (print_class_is(x->cls, "java.lang.StackTraceElement")) {
        write_stack_frame(b, x, mode);
        return;
    }
    if (print_class_is(x->cls, "java.util.concurrent.atomic.AtomicLong")
        || print_class_is(x->cls, "java.util.concurrent.atomic.AtomicReference")
        || print_class_is(x->cls, "java.lang.Thread")
        || print_class_is(x->cls, "java.io.File")
        || print_class_is(x->cls, "sun.nio.fs.UnixPath")
        || print_class_is(x->cls, "clojure.lang.Namespace")
        || print_class_is(x->cls, "java.net.URI")
        || print_class_is(x->cls, "java.time.Instant")
        || print_class_is(x->cls, "sun.nio.cs.UTF_8")) {
        write_object_form(b, x, mode);
        return;
    }
    if (mode == PRINT_STR) {
        write_throwable_text(b, x);
        return;
    }
    write_throwable(b, x, mode);
}
/* The escape of byte `c` inside a readable string literal (#350), as the JVM
 * prints it, or NULL when `c` is written as is. Pure. */
static const char *print_string_escape(char c) {
    switch (c) {
        case '"': return "\\\"";
        case '\\': return "\\\\";
        case '\n': return "\\n";
        case '\t': return "\\t";
        case '\r': return "\\r";
        case '\f': return "\\f";
        case '\b': return "\\b";
        default: return NULL;
    }
}

/* Append string `s`: raw, or quoted with JVM escapes under PRINT_READABLE (#350).
 * Other bytes, multi-byte UTF-8 included, are copied. Appends to `b` only. */
static void write_string(SB *b, const Str *s, int mode) {
    if (mode != PRINT_READABLE) {
        sb_write(b, s->data, s->len);
        return;
    }
    sb_putc(b, '"');
    for (size_t i = 0; i < s->len; i++) {
        const char *escape = print_string_escape(s->data[i]);
        if (escape) {
            sb_str(b, escape);
        } else {
            sb_putc(b, s->data[i]);
        }
    }
    sb_putc(b, '"');
}

/* The JVM name of character `cp` in a readable literal (\newline...), or NULL
 * for a character printed as itself after the backslash. Pure. */
static const char *print_char_name(uint32_t cp) {
    switch (cp) {
        case '\n': return "newline";
        case '\t': return "tab";
        case ' ': return "space";
        case '\b': return "backspace";
        case '\f': return "formfeed";
        case '\r': return "return";
        default: return NULL;
    }
}

/* Append character `cp`: its UTF-8 bytes, or under PRINT_READABLE a backslash
 * and its name or bytes, as the JVM prints it (#350). Appends to `b` only. */
static void write_char(SB *b, uint32_t cp, int mode) {
    if (mode == PRINT_READABLE) {
        sb_putc(b, '\\');
        const char *name = print_char_name(cp);
        if (name) {
            sb_str(b, name);
            return;
        }
    }
    char t[4];
    int n = utf8_encode(cp, t);
    sb_write(b, t, (size_t)n);
}

/*
 * User print-method support (#391).
 *
 * The compiled core installs one hook function. The printer calls it with each
 * record or host object it meets, except at the top level of `str` (#931), and
 * the string the hook returns (what the
 * value's print-method wrote to a string Writer) replaces the native form. The
 * core's :default print-method calls cljn_print_native, which writes the native
 * form of that value without the hook, so each value is formatted once and its
 * elements still reach user methods. Error paths that print a value
 * (uncaught exceptions, missing multimethod methods) use write_native directly.
 * GC: the hook is a permanent root once installed. The printed value must be
 * rooted by the caller; the collector does not move objects, so the elements
 * being traversed stay valid while the hook allocates.
 * An exception thrown by a print-method leaves the printer through longjmp and
 * leaks its malloc'd text buffer; GC roots are restored by the handler.
 */
static Value print_hook = 0;
/* INVARIANT: the print mode of the innermost hook call in progress, restored
 * when it returns (not when a print-method throws), else PRINT_READABLE, so a
 * direct (print-method x w) writes readably, as on the JVM (#1349). */
static int print_hook_mode = PRINT_READABLE;
static Value call_fn1(Value f, Value a); /* fwd: 100_exceptions.c */
static void write_native(SB *b, Value v, int mode);

/* Mark the installed print-method hook, if any. */
static void gc_mark_print_hook(void) {
    if (print_hook) gc_mark(print_hook);
}

/* Whether `v` printed in `mode` is formatted by the hook: a record or host
 * object, once installed, except at the top level of `str` (#931). There the
 * JVM calls toString, never print-method, so a print-method that calls `str`
 * on its own value does not recurse; nested values print readably and still
 * reach the hook. */
static int print_hooked(Value v, int mode) {
    if (print_hook == 0 || mode == PRINT_STR || !IS_PTR(v) || v == 0) return 0;
    int t = obj_type(v);
    return t == T_RECORD || t == T_HOST;
}

/* Append the hook's text for `v`; a non-string result is a runtime error. */
static void write_hooked(SB *b, Value v, int mode) {
    int outer = print_hook_mode;
    print_hook_mode = mode;
    Value text = call_fn1(print_hook, v);
    print_hook_mode = outer;
    if (obj_type(text) != T_STR) die("print-method: o gancho de impressão não devolveu string");
    Str *s = (Str *)text;
    sb_write(b, s->data, s->len);
}

/* Append the printed form of `v` in `mode`. Records and host objects go through
 * the installed print-method hook, which runs Clojure code and may allocate;
 * every other value is formatted natively. */
static void write_val(SB *b, Value v, int mode) {
    if (print_hooked(v, mode)) { write_hooked(b, v, mode); return; }
    write_native(b, v, mode);
}

static void write_sequence(SB *b, Value v, int inner);

/* Print eduction `v` (#885) as the items of a fresh seq, as the JVM prints
 * an Eduction. GC: the caller roots `v`; the fresh seq is rooted while its
 * items print, since nothing else holds it. */
static void write_eduction(SB *b, Value v, int inner) {
    Value items = host_eduction_seq(v);
    cljn_gc_push(items);
    write_sequence(b, items, inner);
    cljn_gc_popn(1);
}

/* Print a list or lazy seq with the given mode for its items. The caller
 * roots the input across realization and nested print hooks. */
static void write_sequence(SB *b, Value v, int inner) {
    sb_putc(b, '(');
    int first = 1;
    for (v = host_lazy_force(v); obj_type(v) == T_CONS;
         v = host_lazy_force(((Cons *)v)->tail)) {
        if (!first) sb_putc(b, ' ');
        first = 0;
        write_val(b, ((Cons *)v)->head, inner);
    }
    if (host_repeat_p(v) || host_iterate_p(v)) host_infinite_sequence("print");
    sb_putc(b, ')');
}

/* Native formatting of `v` in print mode `mode`; nested values go through
 * write_val (and the hook), readably under PRINT_STR. */
static void write_native(SB *b, Value v, int mode) {
    int inner = mode == PRINT_STR ? PRINT_READABLE : mode;
    v = num_unbyte(v); /* a Byte prints its decimal value (#461) */
    if (num_is_exact(v)) { sb_str(b, exact_print_text(v, mode != PRINT_STR)); return; } /* ADR-0027 §5 */
    if (IS_CHAR(v)) { write_char(b, CHAR_CP(v), mode); return; }
    if (v == NIL) { if (mode != PRINT_STR) sb_str(b,"nil"); return; }
    if (v == TRUEV) { sb_str(b,"true"); return; }
    if (v == FALSEV) { sb_str(b,"false"); return; }
    if (v == EMPTY) { sb_str(b,"()"); return; }
    switch (obj_type(v)) {
        case T_STR: write_string(b, (const Str *)v, mode); return;
        case T_KW: { Str *s=(Str*)v; sb_putc(b,':'); sb_write(b,s->data,s->len); return; }
        case T_SYM: { Str *s = (Str *)v; sb_write(b, s->data, s->len); return; }
        case T_CONS: write_sequence(b, v, inner); return;
        case T_VEC: {
            PVec *x=(PVec*)v; sb_putc(b,'[');
            for (int64_t i=0;i<x->count;i++){ if(i) sb_putc(b,' '); write_val(b,pv_nth(x,i),inner); }
            sb_putc(b,']'); return;
        }
        case T_SET: {
            Vec *x=(Vec*)v; sb_str(b,"#{");
            for (int64_t i=0;i<x->len;i++){ if(i) sb_putc(b,' '); write_val(b,x->items[i],inner); }
            sb_putc(b,'}'); return;
        }
        case T_HSET: {
            sb_str(b,"#{"); int first=1; sb_write_hset(b, ((HMap*)v)->root, inner, &first); sb_putc(b,'}'); return;
        }
        case T_MAP:
        case T_HMAP:
        case T_SMAP: write_map(b, v, inner, 1); return;
        case T_SSET: {
            sb_str(b,"#{"); int first=1; sb_write_tree(b, ((Sorted*)v)->root, inner, &first); sb_putc(b,'}'); return;
        }
        case T_BYTES: { char t[32]; int n=snprintf(t,sizeof t,"#bytes[%ld]",(long)((Bytes*)v)->len); sb_write(b,t,(size_t)n); return; }
        case T_FLOAT: {
            /* The JVM's printed or Double.toString text (#619, 89_double_text.c). */
            double d = ((Float *)v)->d;
            const char *special = double_special_text(d, mode == PRINT_STR);
            if (special) {
                sb_str(b, special);
                return;
            }
            char t[DOUBLE_TEXT_MAX];
            sb_write(b, t, double_java_text(d, t));
            return;
        }
        case T_FN: sb_str(b, "#<fn>"); return;
        case T_SBUILDER: write_string_builder(b, (StrBuilder *)v, mode); return;
        case T_HOST:
            if (host_iterate_p(v)) host_infinite_sequence("print");
            else if (host_lazy_p(v)) write_sequence(b, v, inner);
            else if (host_eduction_p(v)) write_eduction(b, v, inner);
            else write_host_object(b, (HostObject *)v, mode);
            return;
        case T_JAVA:
            if (jvm_hooks.write) { jvm_hooks.write(b, ((JavaHandle *)v)->ref, mode); return; }
            sb_str(b, "#object[java]");
            return;
        case T_RECORD: write_record(b, (const Record *)v, inner); return;
        case T_WRITER: write_writer(b, (const Writer *)v, mode); return;
        default: sb_str(b,"#<obj>");
    }
}

/*
 * Install `fn` as the print-method hook (see above); returns nil. A later call
 * replaces it. GC: `fn` becomes a permanent root.
 */
Value cljn_print_set_hook(Value fn) {
    if (obj_type(fn) != T_FN) die("print-method: gancho de impressão deve ser função");
    print_hook = fn;
    return NIL;
}

/*
 * Write the native form of `v` to Writer `w` without the hook for `v` itself:
 * the :default print-method, in the style of the hook call in progress.
 * Returns nil; a non-Writer `w` is a runtime error. GC: `w` and `v` must be
 * rooted by the caller (elements of `v` may run user print-methods).
 */
Value cljn_print_native(Value w, Value v) {
    if (obj_type(w) != T_WRITER) die("print-method: esperava java.io.Writer");
    SB b; sb_init(&b); write_native(&b, v, print_hook_mode);
    writer_write(w, b.p, b.len);
    free(b.p);
    return NIL;
}

/* Format `v` in print mode `mode` and write it to current *out*. */
static void print_to_out(Value v, int mode) {
    SB b;
    sb_init(&b);
    write_val(&b, v, mode);
    Value out = dynvar_get(VAR_OUT);
    writer_write(out, b.p, b.len);
    free(b.p);
}

/* Write the print/println form of `v` (raw strings and characters) to current
 * *out*. `v` must be rooted by the caller: print-methods may allocate. Returns no
 * Value; a closed *out* throws through the Writer. */
void cljn_print(Value v) {
    print_to_out(v, PRINT_RAW);
}

/* Write the pr/prn form of `v` (quoted strings, named characters, at every level;
 * #350) to current *out*. Same rooting and failure contract as cljn_print.
 * ABI: counterpart `pr` in clojure-codegen/src/runtime_abi.rs. */
void cljn_pr(Value v) {
    print_to_out(v, PRINT_READABLE);
}
/* The str-style text of `v`. A string is returned unchanged, as
 * `String.toString` on the JVM, so `(identical? s (str s))` holds (#653); any
 * inline record override returns a string or nil and may throw. Other values
 * are formatted into a newly allocated string. GC: v is rooted by the caller,
 * the method table roots the implementation, and call_fn1 roots its receiver.
 * ABI: RuntimeAbi::to_str and analyzer core_capability_mid (-4). */
Value cljn_to_str(Value v) {
    if (obj_type(v) == T_STR) {
        return v;
    }
    if (obj_type(v) == T_RECORD) {
        Value method = cljn_lookup_method(CORE_RECORD_TO_STRING, cljn_type_key(v));
        if (method != NIL) return call_fn1(method, v);
    }
    Value to_string = host_capability(v, CORE_RECORD_TO_STRING); /* reify (#1366) */
    if (to_string != NIL) return cljn_to_str(call_fn1(to_string, v));
    SB b; sb_init(&b); write_val(&b,v,1);
    Value r = cljn_str_from(b.p, (long)b.len);
    free(b.p); return r;
}
/* Concatenate str results in O(a+b). A nil result from an override appends
 * "null", as a Java StringBuilder does. GC: callers root both arguments across
 * allocation. ABI: RuntimeAbi::str_concat. Other values are fatal. */
Value cljn_str_concat(Value a, Value b) {
    if ((a != NIL && obj_type(a) != T_STR) || (b != NIL && obj_type(b) != T_STR))
        die("str_concat: esperava strings");
    size_t left = a == NIL ? 4 : ((Str *)a)->len;
    size_t right = b == NIL ? 4 : ((Str *)b)->len;
    size_t total = left + right;
    Str *s = str_obj_alloc(T_STR, total);
    memcpy(s->data, a == NIL ? "null" : ((Str *)a)->data, left);
    memcpy(s->data + left, b == NIL ? "null" : ((Str *)b)->data, right);
    /* INVARIANT: a high half ending `a` joins a low half starting `b` (#322);
     * canonical operands cannot form a pair anywhere else (#653). */
    s->len = str_join_seam(s->data, left, total);
    return (Value)s;
}
/* Concatenate three str results with one allocation in O(a+b+c). A nil result
 * from an override appends "null". Each seam is normalized after copying its
 * piece, including the seam across an empty middle string. GC: the caller roots
 * all inputs; the collector never moves their text.
 * SAFETY: each non-nil part has been checked as T_STR before using its buffer. ABI: RuntimeAbi::str_concat3. */
Value cljn_str_concat3(Value a, Value b, Value c) {
    Value parts[] = {a, b, c};
    size_t lengths[3], total = 0;
    for (size_t i = 0; i < 3; i++) {
        if (parts[i] != NIL && obj_type(parts[i]) != T_STR) {
            die("str_concat: esperava strings");
        }
        lengths[i] = parts[i] == NIL ? 4 : ((Str *)parts[i])->len;
        if (lengths[i] > SIZE_MAX - total) {
            die("str_concat: tamanho excedido");
        }
        total += lengths[i];
    }
    Str *s = str_obj_alloc(T_STR, total);
    size_t len = 0;
    for (size_t i = 0; i < 3; i++) {
        const char *data = parts[i] == NIL ? "null" : ((Str *)parts[i])->data;
        if (lengths[i]) {
            memcpy(s->data + len, data, lengths[i]);
        }
        len = str_join_seam(s->data, len, len + lengths[i]);
    }
    s->len = len;
    return (Value)s;
}
/* Split `s` on the single-byte ASCII separator char `sep` into a vector of
 * strings (adjacent separators yield empty strings). GC: `s` rooted; a bounded
 * no-GC region protects the growing vector and substrings. */
Value cljn_str_split(Value s, Value sep) {
    if (obj_type(s) != T_STR) die("str-split: esperava string");
    if (!IS_CHAR(sep)) die("str-split: separador deve ser char");
    uint32_t cp = CHAR_CP(sep);
    if (cp > 127) die("str-split: separador deve ser ASCII");
    char c = (char)cp;
    cljn_gc_push(s);
    gc_disabled++;
    Value v = cljn_vec_empty();
    Str *ss = (Str *)s;
    int64_t start = 0;
    for (int64_t i = 0; i <= (int64_t)ss->len; i++) {
        if (i == (int64_t)ss->len || ss->data[i] == c) {
            v = cljn_conj(v, cljn_str_from(ss->data + start, (long)(i - start)));
            start = i + 1;
        }
    }
    gc_disabled--;
    cljn_gc_popn(1);
    return v;
}
/* Write one ASCII space to current *out*; may lazily allocate the Writer. */
void cljn_print_space(void) { writer_write(dynvar_get(VAR_OUT), " ", 1); }
/* Write one newline to current *out*; may lazily allocate the Writer. */
void cljn_print_newline(void) { writer_write(dynvar_get(VAR_OUT), "\n", 1); }
