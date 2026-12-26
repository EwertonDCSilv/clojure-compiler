//! The value a JVM class name has in native code (#321, #358), shared by
//! the analyzer and the bootstrap interpreter (#1235).
//!
//! Native values have no classes. A class name written as a value evaluates
//! to its fully qualified name symbol, the value `class` returns for the
//! class's instances ([`class_value`]); a built-in type has a compiled-core
//! predicate ([`type_predicate`]), and the classes of the native value
//! hierarchy ([`HIERARCHY_CLASSES`]) are tested at run time. `java.lang`
//! names resolve by short name, as on the JVM.

use crate::interop_call::ClassLookup;

/// The compiled-core predicate for the JVM type `full` (fully qualified, or a
/// short `java.lang` name), when native values of that type have one.
pub fn type_predicate(full: &str) -> Option<&'static str> {
    let full = if full.contains('.') {
        full.to_string()
    } else {
        format!("java.lang.{full}")
    };
    let predicate = match full.as_str() {
        "java.lang.String" => "string?",
        "java.lang.Long" => "__cljn-long?",
        "clojure.lang.BigInt" => "__cljn-bigint?",
        "clojure.lang.Ratio" => "ratio?",
        "java.math.BigDecimal" => "decimal?",
        "java.lang.Byte" => "__cljn-byte?",
        "java.lang.Double" => "float?",
        "java.lang.Boolean" => "boolean?",
        "java.lang.Character" => "char?",
        "java.lang.Object" => "some?",
        "clojure.lang.Keyword" => "keyword?",
        "clojure.lang.Symbol" => "symbol?",
        "clojure.lang.Named" => "ident?",
        "clojure.lang.IPersistentMap" => "__cljn-instance-map?",
        "clojure.lang.IRecord" => "record?",
        "clojure.lang.IPersistentVector" => "vector?",
        "clojure.lang.IPersistentSet" => "set?",
        "clojure.lang.ISeq" => "seq?",
        "clojure.lang.Fn" => "fn?",
        // The entries that maps produce, marked vectors natively (#1116).
        "java.util.Map$Entry"
        | "clojure.lang.IMapEntry"
        | "clojure.lang.AMapEntry"
        | "clojure.lang.MapEntry" => "map-entry?",
        "java.io.Closeable" => "__cljn-closeable-instance?",
        // Delays, futures, LazySeqs and Iterates (#1351).
        "clojure.lang.IPending" => "__cljn-pending?",
        "clojure.lang.IDeref" => "__cljn-ideref?",
        "clojure.lang.IRef" => "__cljn-iref?",
        "clojure.lang.IReference" => "__cljn-ireference?",
        "clojure.lang.IBlockingDeref" => "future?",
        "clojure.lang.Atom" => "__cljn-atom-instance?",
        // Struct maps (#1349) and agents (#1350) are not native.
        "clojure.lang.PersistentStructMap" | "clojure.lang.Agent" => "__cljn-no-instance?",
        // Class values are symbols, which the protocol key also tests (#1349).
        "java.lang.Class" => "__cljn-class-instance?",
        // Native comparators are functions, as AFunctions are on the JVM (#1132).
        "java.util.Comparator" => "fn?",
        _ => return None,
    };
    Some(predicate)
}

/// Class names of the JVM hierarchy that native values report through `type`
/// (#417): the concrete map, set and vector classes, the `java.lang` value classes
/// and every superclass and interface above them. Each is a class value, the
/// fully qualified name symbol, usable as a multimethod dispatch value or a
/// run-time `instance?` class.
///
/// ABI: the same names as the parent table `class_parents` in
/// `runtime/105_class_hierarchy.c` (which omits parentless classes and also
/// lists `java.math.BigInteger`, whose class name the emulated-class slice
/// #917 registers, and the Throwable family of the host registry, #1131),
/// generated
/// from Clojure 1.12.5 on JDK 21.
pub const HIERARCHY_CLASSES: [&str; 69] = [
    "clojure.lang.AFn",
    "clojure.lang.AMapEntry",
    "clojure.lang.APersistentMap",
    "clojure.lang.APersistentSet",
    "clojure.lang.APersistentVector",
    "clojure.lang.Associative",
    "clojure.lang.BigInt",
    "clojure.lang.Counted",
    "clojure.lang.IDrop",
    "clojure.lang.IEditableCollection",
    "clojure.lang.IFn",
    "clojure.lang.IHashEq",
    "clojure.lang.IKVReduce",
    "clojure.lang.ILookup",
    "clojure.lang.IMapEntry",
    "clojure.lang.IMapIterable",
    "clojure.lang.IMeta",
    "clojure.lang.Indexed",
    "clojure.lang.IObj",
    "clojure.lang.IPersistentCollection",
    "clojure.lang.IPersistentMap",
    "clojure.lang.IPersistentSet",
    "clojure.lang.IPersistentStack",
    "clojure.lang.IPersistentVector",
    "clojure.lang.IReduce",
    "clojure.lang.IReduceInit",
    "clojure.lang.ISeq",
    "clojure.lang.Keyword",
    "clojure.lang.MapEntry",
    "clojure.lang.MapEquivalence",
    "clojure.lang.Named",
    "clojure.lang.PersistentArrayMap",
    "clojure.lang.PersistentHashMap",
    "clojure.lang.PersistentHashSet",
    "clojure.lang.PersistentTreeMap",
    "clojure.lang.PersistentTreeSet",
    "clojure.lang.PersistentVector",
    "clojure.lang.Ratio",
    "clojure.lang.Reversible",
    "clojure.lang.Seqable",
    "clojure.lang.Sequential",
    "clojure.lang.Sorted",
    "clojure.lang.Symbol",
    "java.io.Serializable",
    "java.lang.AbstractStringBuilder",
    "java.lang.Appendable",
    "java.lang.Boolean",
    "java.lang.Byte",
    "java.lang.CharSequence",
    "java.lang.Comparable",
    "java.lang.constant.Constable",
    "java.lang.constant.ConstantDesc",
    "java.lang.Double",
    "java.lang.Iterable",
    "java.lang.Long",
    "java.lang.Number",
    "java.lang.Object",
    "java.lang.Runnable",
    "java.lang.String",
    "java.lang.StringBuilder",
    "java.math.BigDecimal",
    "java.util.Collection",
    "java.util.concurrent.Callable",
    "java.util.List",
    "java.util.Map",
    "java.util.Map$Entry",
    "java.util.RandomAccess",
    "java.util.SequencedCollection",
    "java.util.Set",
];

/// Concrete JVM seq classes tested at run time (#866). Each is a class value,
/// usable as a multimethod dispatch value as tools.reader's `inspect*` does.
/// Only `clojure.lang.LazySeq` has native instances, the lazy seqs whose `type`
/// it is; `class`/`type` of any other native seq is `clojure.lang.ISeq`, so a
/// method registered for another of them is never selected and `instance?` on
/// it is false, where the JVM would match its own seqs.
pub const JVM_ONLY_SEQ_CLASSES: [&str; 5] = [
    "clojure.lang.Cons",
    "clojure.lang.LazySeq",
    "clojure.lang.PersistentArrayMap$Seq",
    "clojure.lang.PersistentHashMap$NodeSeq",
    "clojure.lang.PersistentVector$ChunkedSeq",
];

/// Whether fully qualified class `qualified` is a class value tested only at
/// run time by the compiled-core `instance?`: a class of the native value
/// hierarchy (#417) or a JVM-only seq class (#866).
pub fn run_time_class(qualified: &str) -> bool {
    HIERARCHY_CLASSES.contains(&qualified) || JVM_ONLY_SEQ_CLASSES.contains(&qualified)
}

/// `full` qualified as a `java.lang` class when written by its short name.
pub fn qualified_class(full: &str) -> String {
    if full.contains('.') {
        full.to_string()
    } else {
        format!("java.lang.{full}")
    }
}

/// The class name symbol that class name `name` (with `full` its `:import`
/// resolution) evaluates to as a value (#358): the fully qualified name of a
/// built-in `java.lang`/`clojure.lang` type, of a class in the hierarchy of
/// native values (#417), of a JVM-only seq class (#866) or of a registered host
/// class, the value `class` returns for its instances. `None` for other names.
pub fn class_value(name: &str, full: &str, resolve: ClassLookup<'_>) -> Option<String> {
    let qualified = qualified_class(full);
    if type_predicate(full).is_some() || run_time_class(&qualified) {
        return Some(qualified);
    }
    resolve(name).map(|class| class.name.to_string())
}
