/*
 * JVM class hierarchy of native values (#417).
 *
 * Native values are not JVM objects, but `type` and `class` name them by the
 * JVM class of the corresponding Clojure value, and multimethod dispatch and a
 * run-time `instance?` compare those class name symbols as `isa?` compares
 * classes. This fragment owns the read-only parent table of those classes and
 * the class code that distinguishes the concrete map and set classes.
 *
 * The table lists the superclass and the directly implemented interfaces of each
 * class reachable from the classes `type` reports, including the java.io stream
 * views (#413), the map entry classes (#1116), the emulated reader classes
 * (#1056) and the integer classes of ADR-0027 and the Throwable family of the
 * host registry (#1131), generated
 * from Clojure 1.12.5 on JDK 21 with
 * `Class.getSuperclass`/`getInterfaces`. Classes without
 * parents are omitted, and so is java.lang.Object: every class name descends from
 * it, as every JVM class and the native seq and function names do.
 *
 * Protocol dispatch also walks the table (#1056): a host class without its
 * own implementation uses the one of its nearest listed ancestor.
 *
 * The bootstrap interpreter reads this same array from this source text
 * (clojure-expand's `class_hierarchy` module, #1305), so `isa?` and class
 * dispatch agree in both engines. ABI: keep each row as
 * `{"class", "parent parent ..."}` string literals, with comments only between
 * rows, and update RUNTIME_ROWS in that module's unit test with the row count.
 *
 * Ownership: static constant data; nothing here allocates.
 * ABI: cljn_class_code and cljn_class_isa back the compiled-core primitives
 * `__cljn-class-code` and `__cljn-class-isa?`; counterparts `class_code` and
 * `class_isa` in clojure-codegen/src/runtime_abi.rs.
 */

#define CLASS_OBJECT "java.lang.Object"

/* Class codes beyond cljn_type_key's, for the concrete classes of maps and
 * sets and for the byte streams. ABI: must match `builtin-type` in the
 * compiled core. */
enum {
    CLASS_CODE_HASH_MAP = 1014,     /* clojure.lang.PersistentHashMap */
    CLASS_CODE_TREE_MAP = 1015,     /* clojure.lang.PersistentTreeMap */
    CLASS_CODE_TREE_SET = 1016,     /* clojure.lang.PersistentTreeSet */
    CLASS_CODE_BYTES_INPUT = 1017,  /* java.io.ByteArrayInputStream (#413) */
    CLASS_CODE_BYTES_OUTPUT = 1018, /* java.io.ByteArrayOutputStream (#413) */
    CLASS_CODE_STRING_WRITER = 1025, /* java.io.StringWriter (#970) */
    CLASS_CODE_CHARACTER = 1026      /* java.lang.Character (#1094) */
};

/* The class code of byte stream or string writer `v` (#413, #970), or 0 for
 * any other Value. Byte input streams are RD_BYTES readers, byte output streams
 * WR_BYTES writers and StringWriters WR_STRING writers. Does not allocate. */
static int64_t class_code_of_stream(Value v) {
    if (obj_type(v) == T_READER && ((Reader *)v)->kind == RD_BYTES) {
        return CLASS_CODE_BYTES_INPUT;
    }
    if (obj_type(v) == T_WRITER && ((Writer *)v)->kind == WR_BYTES) {
        return CLASS_CODE_BYTES_OUTPUT;
    }
    if (obj_type(v) == T_WRITER && ((Writer *)v)->kind == WR_STRING) {
        return CLASS_CODE_STRING_WRITER;
    }
    return 0;
}

/* One class and its space-separated parent class names. */
typedef struct {
    const char *name;
    const char *parents;
} ClassParents;

static const ClassParents class_parents[] = {
    {"clojure.lang.AFn",
     "clojure.lang.IFn"},
    {"clojure.lang.AMapEntry",
     "clojure.lang.APersistentVector clojure.lang.IMapEntry"},
    {"clojure.lang.APersistentMap",
     "clojure.lang.AFn clojure.lang.IPersistentMap java.util.Map "
     "java.lang.Iterable java.io.Serializable clojure.lang.MapEquivalence "
     "clojure.lang.IHashEq"},
    {"clojure.lang.APersistentSet",
     "clojure.lang.AFn clojure.lang.IPersistentSet java.util.Collection "
     "java.util.Set java.io.Serializable clojure.lang.IHashEq"},
    {"clojure.lang.APersistentVector",
     "clojure.lang.AFn clojure.lang.IPersistentVector java.lang.Iterable "
     "java.util.List java.util.RandomAccess java.lang.Comparable "
     "java.io.Serializable clojure.lang.IHashEq"},
    {"clojure.lang.Associative",
     "clojure.lang.IPersistentCollection clojure.lang.ILookup"},
    {"clojure.lang.BigInt",
     "java.lang.Number clojure.lang.IHashEq"},
    {"clojure.lang.IFn",
     "java.util.concurrent.Callable java.lang.Runnable"},
    {"clojure.lang.IMapEntry",
     "java.util.Map$Entry"},
    {"clojure.lang.IObj",
     "clojure.lang.IMeta"},
    {"clojure.lang.IPersistentCollection",
     "clojure.lang.Seqable"},
    {"clojure.lang.IPersistentMap",
     "java.lang.Iterable clojure.lang.Associative clojure.lang.Counted"},
    {"clojure.lang.IPersistentSet",
     "clojure.lang.IPersistentCollection clojure.lang.Counted"},
    {"clojure.lang.IPersistentStack",
     "clojure.lang.IPersistentCollection"},
    {"clojure.lang.IPersistentVector",
     "clojure.lang.Associative clojure.lang.Sequential "
     "clojure.lang.IPersistentStack clojure.lang.Reversible "
     "clojure.lang.Indexed"},
    {"clojure.lang.IReduce",
     "clojure.lang.IReduceInit"},
    {"clojure.lang.ISeq",
     "clojure.lang.IPersistentCollection"},
    {"clojure.lang.Indexed",
     "clojure.lang.Counted"},
    {"clojure.lang.Keyword",
     "clojure.lang.IFn java.lang.Comparable clojure.lang.Named "
     "java.io.Serializable clojure.lang.IHashEq"},
    {"clojure.lang.LineNumberingPushbackReader",
     "java.io.PushbackReader"},
    {"clojure.lang.MapEntry",
     "clojure.lang.AMapEntry"},
    {"clojure.lang.PersistentArrayMap",
     "clojure.lang.APersistentMap clojure.lang.IObj "
     "clojure.lang.IEditableCollection clojure.lang.IMapIterable "
     "clojure.lang.IKVReduce clojure.lang.IDrop"},
    {"clojure.lang.PersistentHashMap",
     "clojure.lang.APersistentMap clojure.lang.IEditableCollection "
     "clojure.lang.IObj clojure.lang.IMapIterable clojure.lang.IKVReduce"},
    {"clojure.lang.PersistentHashSet",
     "clojure.lang.APersistentSet clojure.lang.IObj "
     "clojure.lang.IEditableCollection"},
    {"clojure.lang.PersistentTreeMap",
     "clojure.lang.APersistentMap clojure.lang.IObj clojure.lang.Reversible "
     "clojure.lang.Sorted clojure.lang.IKVReduce"},
    {"clojure.lang.PersistentTreeSet",
     "clojure.lang.APersistentSet clojure.lang.IObj clojure.lang.Reversible "
     "clojure.lang.Sorted"},
    {"clojure.lang.PersistentVector",
     "clojure.lang.APersistentVector clojure.lang.IObj "
     "clojure.lang.IEditableCollection clojure.lang.IReduce "
     "clojure.lang.IKVReduce clojure.lang.IDrop"},
    {"clojure.lang.Ratio",
     "java.lang.Number java.lang.Comparable"},
    {"clojure.lang.Symbol",
     "clojure.lang.AFn clojure.lang.IObj java.lang.Comparable "
     "clojure.lang.Named java.io.Serializable clojure.lang.IHashEq"},
    {"java.io.ByteArrayInputStream",
     "java.io.InputStream"},
    {"java.io.ByteArrayOutputStream",
     "java.io.OutputStream"},
    {"java.io.Closeable",
     "java.lang.AutoCloseable"},
    {"java.io.BufferedReader",
     "java.io.Reader"},
    {"java.io.FilterInputStream",
     "java.io.InputStream"},
    {"java.io.FilterReader",
     "java.io.Reader"},
    {"java.io.InputStream",
     "java.io.Closeable"},
    {"java.io.InputStreamReader",
     "java.io.Reader"},
    {"java.io.OutputStream",
     "java.io.Closeable java.io.Flushable"},
    {"java.io.PushbackReader",
     "java.io.FilterReader"},
    {"java.io.Reader",
     "java.lang.Readable java.io.Closeable"},
    {"java.io.StringReader",
     "java.io.Reader"},
    {"java.io.StringWriter",
     "java.io.Writer"},
    {"java.io.Writer",
     "java.lang.Appendable java.io.Closeable java.io.Flushable"},
    {"java.io.PushbackInputStream",
     "java.io.FilterInputStream"},
    {"java.lang.AbstractStringBuilder",
     "java.lang.Appendable java.lang.CharSequence"},
    {"java.lang.Boolean",
     "java.io.Serializable java.lang.Comparable java.lang.constant.Constable"},
    {"java.lang.Byte",
     "java.lang.Number java.lang.Comparable java.lang.constant.Constable"},
    {"java.lang.Character",
     "java.io.Serializable java.lang.Comparable java.lang.constant.Constable"},
    {"java.lang.Double",
     "java.lang.Number java.lang.Comparable java.lang.constant.Constable "
     "java.lang.constant.ConstantDesc"},
    {"java.lang.Long",
     "java.lang.Number java.lang.Comparable java.lang.constant.Constable "
     "java.lang.constant.ConstantDesc"},
    {"java.lang.Number",
     "java.io.Serializable"},
    {"java.lang.String",
     "java.io.Serializable java.lang.Comparable java.lang.CharSequence "
     "java.lang.constant.Constable java.lang.constant.ConstantDesc"},
    {"java.lang.StringBuilder",
     "java.lang.AbstractStringBuilder java.lang.Appendable "
     "java.io.Serializable java.lang.Comparable java.lang.CharSequence"},
    {"java.math.BigDecimal",
     "java.lang.Number java.lang.Comparable"},
    {"java.math.BigInteger",
     "java.lang.Number java.lang.Comparable"},
    {"clojure.lang.SeqIterator",
     "java.util.Iterator"},
    {"java.util.ArrayList",
     "java.util.List java.util.RandomAccess java.lang.Cloneable java.io.Serializable"},
    {"java.util.Collection",
     "java.lang.Iterable"},
    {"java.util.List",
     "java.util.SequencedCollection"},
    {"java.util.SequencedCollection",
     "java.util.Collection"},
    {"java.util.Set",
     "java.util.Collection"},
    /* The Throwable family of the host registry (#1131): exceptions are host
     * objects whose dispatch key is their class name, so an extension of an
     * exception class reaches its subclasses through these rows. */
    {"clojure.lang.ArityException",
     "java.lang.IllegalArgumentException"},
    {"clojure.lang.ExceptionInfo",
     "java.lang.RuntimeException clojure.lang.IExceptionInfo"},
    {"java.io.EOFException",
     "java.io.IOException"},
    {"java.io.FileNotFoundException",
     "java.io.IOException"},
    {"java.io.IOException",
     "java.lang.Exception"},
    {"java.io.UnsupportedEncodingException",
     "java.io.IOException"},
    {"java.lang.ArithmeticException",
     "java.lang.RuntimeException"},
    {"java.lang.ArrayIndexOutOfBoundsException",
     "java.lang.IndexOutOfBoundsException"},
    {"java.lang.ArrayStoreException",
     "java.lang.RuntimeException"},
    {"java.lang.ClassCastException",
     "java.lang.RuntimeException"},
    {"java.lang.ClassNotFoundException",
     "java.lang.ReflectiveOperationException"},
    {"java.lang.Error",
     "java.lang.Throwable"},
    {"java.lang.Exception",
     "java.lang.Throwable"},
    {"java.lang.ExceptionInInitializerError",
     "java.lang.LinkageError"},
    {"java.lang.IllegalAccessError",
     "java.lang.IncompatibleClassChangeError"},
    {"java.lang.IllegalArgumentException",
     "java.lang.RuntimeException"},
    {"java.lang.IllegalStateException",
     "java.lang.RuntimeException"},
    {"java.lang.IncompatibleClassChangeError",
     "java.lang.LinkageError"},
    {"java.lang.IndexOutOfBoundsException",
     "java.lang.RuntimeException"},
    {"java.lang.InterruptedException",
     "java.lang.Exception"},
    {"java.lang.LinkageError",
     "java.lang.Error"},
    {"java.lang.NegativeArraySizeException",
     "java.lang.RuntimeException"},
    {"java.lang.NullPointerException",
     "java.lang.RuntimeException"},
    {"java.lang.NumberFormatException",
     "java.lang.IllegalArgumentException"},
    {"java.lang.ReflectiveOperationException",
     "java.lang.Exception"},
    {"java.lang.RuntimeException",
     "java.lang.Exception"},
    {"java.lang.StackOverflowError",
     "java.lang.VirtualMachineError"},
    {"java.lang.StringIndexOutOfBoundsException",
     "java.lang.IndexOutOfBoundsException"},
    {"java.lang.ThreadDeath",
     "java.lang.Error"},
    {"java.lang.Throwable",
     "java.io.Serializable"},
    {"java.lang.UnsupportedOperationException",
     "java.lang.RuntimeException"},
    {"java.lang.VirtualMachineError",
     "java.lang.Error"},
    {"java.nio.charset.UnsupportedCharsetException",
     "java.lang.IllegalArgumentException"},
    {"java.nio.file.FileSystemException",
     "java.io.IOException"},
    {"java.nio.file.NoSuchFileException",
     "java.nio.file.FileSystemException"},
    {"java.util.NoSuchElementException",
     "java.lang.RuntimeException"},
    {"java.util.concurrent.ExecutionException",
     "java.lang.Exception"},
    {"java.util.regex.PatternSyntaxException",
     "java.lang.IllegalArgumentException"},
};

/* The parent list of the class named by the `len` bytes at `name`, or NULL for
 * a class without listed parents. O(table size); does not allocate. */
static const char *class_parents_of(const char *name, size_t len) {
    size_t count = sizeof(class_parents) / sizeof(class_parents[0]);
    for (size_t i = 0; i < count; i++) {
        const char *candidate = class_parents[i].name;
        if (strlen(candidate) == len && memcmp(candidate, name, len) == 0) {
            return class_parents[i].parents;
        }
    }
    return NULL;
}

/* Whether the class named `child` is the class named `ancestor` or descends from
 * it through the parent table; every class descends from java.lang.Object.
 * Recursion is bounded by the depth of the acyclic table. Does not allocate. */
static int class_isa_text(const char *child, size_t child_len, const char *ancestor,
                          size_t ancestor_len) {
    if (child_len == ancestor_len && memcmp(child, ancestor, child_len) == 0) {
        return 1;
    }
    if (ancestor_len == strlen(CLASS_OBJECT) && memcmp(ancestor, CLASS_OBJECT, ancestor_len) == 0) {
        return 1;
    }
    const char *parent = class_parents_of(child, child_len);
    while (parent != NULL && *parent != '\0') {
        size_t len = strcspn(parent, " ");
        if (class_isa_text(parent, len, ancestor, ancestor_len)) {
            return 1;
        }
        parent += len;
        parent += (*parent == ' ');
    }
    return 0;
}

/* Whether class name symbol `child` isa class name symbol `ancestor`; false when
 * either is not a symbol. Does not allocate. */
static int class_symbol_isa(Value child, Value ancestor) {
    if (obj_type(child) != T_SYM || obj_type(ancestor) != T_SYM) {
        return 0;
    }
    Str *c = (Str *)child;
    Str *a = (Str *)ancestor;
    return class_isa_text(c->data, c->len, a->data, a->len);
}

/* The protocol implementation of `method_id` registered for the class named by
 * the `len` bytes at `name`, as a class name symbol key, or NIL. O(entries);
 * does not allocate. */
static Value class_named_impl(Value method_id, const char *name, size_t len) {
    for (MethodEntry *e = method_table; e; e = e->next) {
        if (e->method_id != (int64_t)method_id || obj_type(e->key) != T_SYM) {
            continue;
        }
        Str *key = (Str *)e->key;
        if (key->len == len && memcmp(key->data, name, len) == 0) {
            return e->impl;
        }
    }
    return NIL;
}

/* The implementation of `method_id` for the nearest listed proper ancestor of
 * the class named by `name`/`len`, searched depth first in table order, or NIL.
 * Recursion is bounded by the depth of the acyclic table. Does not allocate. */
static Value class_ancestor_impl(Value method_id, const char *name, size_t len) {
    const char *parent = class_parents_of(name, len);
    while (parent != NULL && *parent != '\0') {
        size_t parent_len = strcspn(parent, " ");
        Value impl = class_named_impl(method_id, parent, parent_len);
        if (impl == NIL) {
            impl = class_ancestor_impl(method_id, parent, parent_len);
        }
        if (impl != NIL) {
            return impl;
        }
        parent += parent_len;
        parent += (*parent == ' ');
    }
    return NIL;
}

/* The protocol implementation of `method_id` that host class symbol `key`
 * inherits from its nearest listed ancestor, as the JVM finds a superclass's
 * (#1056), or NIL for a key that is not a class name symbol. Every listed
 * superclass comes first among a class's parents, so a superclass is tried
 * before the interfaces of the same class; unlike the JVM, an interface of a
 * nearer class precedes a farther superclass. Does not allocate.
 * O(ancestors * entries). */
static Value protocol_ancestor_impl(Value method_id, Value key) {
    if (obj_type(key) != T_SYM) {
        return NIL;
    }
    Str *class_name = (Str *)key;
    return class_ancestor_impl(method_id, class_name->data, class_name->len);
}

/*
 * `(__cljn-class-isa? child ancestor)`: tagged true when class name symbol
 * `child` is `ancestor` or one of its JVM superclasses or interfaces, as
 * `(isa? child ancestor)` on classes. Any Value is accepted; non-symbols are
 * false. Does not allocate or throw. O(table size * depth).
 * ABI: counterpart `class_isa` in clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_class_isa(Value child, Value ancestor) {
    return b2v(class_symbol_isa(child, ancestor));
}

/*
 * `(__cljn-class-code x)`: cljn_type_key of `x`, except for the concrete map and
 * set classes the JVM distinguishes and the byte streams (#413): a hash or
 * sorted map, a sorted set, a byte input or output stream, a string writer
 * (#970) and a character (#1094) get their
 * CLASS_CODE_* code, while array maps and hash sets keep the 1006/1007 keys.
 * Protocol dispatch keys (cljn_type_key) are unchanged.
 * Any Value is accepted; does not allocate or throw.
 * ABI: counterpart `class_code` in clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_class_code(Value v) {
    if (IS_CHAR(v)) {
        return MK_FIX(CLASS_CODE_CHARACTER);
    }
    int64_t stream = class_code_of_stream(v);
    if (stream != 0) {
        return MK_FIX(stream);
    }
    Value key = cljn_type_key(v);
    if (key != MK_FIX(1006) && key != MK_FIX(1007)) {
        return key;
    }
    switch (obj_type(v)) {
        case T_HMAP: return MK_FIX(CLASS_CODE_HASH_MAP);
        case T_SMAP: return MK_FIX(CLASS_CODE_TREE_MAP);
        case T_SSET: return MK_FIX(CLASS_CODE_TREE_SET);
    }
    return key;
}
