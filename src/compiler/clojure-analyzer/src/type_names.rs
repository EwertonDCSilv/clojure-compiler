//! Native meaning of JVM type names in `extend-type` and `instance?` (#321).
//!
//! Native values have no classes. A type name written in source maps onto what
//! the runtime can observe instead:
//!
//! - [`dispatch_code`]: the fixnum dispatch key that `cljn_type_key` reports for
//!   a built-in type, used by `extend-type`/`extend-protocol` targets such as
//!   `String` or `clojure.lang.IPersistentMap`;
//! - [`record_name`]: a `defrecord` written by short, imported or fully
//!   qualified name, whose dispatch key is its keyword;
//! - [`instance_test`]: how `(instance? Class x)` tests `x` when `Class` is
//!   written literally, lowered by [`Analyzer::analyze_instance`].
//!
//! `java.lang` names resolve by short name, as on the JVM; `clojure.lang` names
//! need their full name or an `:import`, which the caller resolves first.

use crate::analysis::Analyzer;
use crate::ast::Ast;
use crate::host_classes::subclasses_of;
use crate::interop::{looks_like_class, unsupported_class, ClassResolver};
use crate::primitives::unsupported;
use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use std::collections::HashSet;

/// Package prefixes whose classes have built-in native counterparts.
const NATIVE_PACKAGES: [&str; 2] = ["clojure.lang.", "java.lang."];

/// The dispatch key of built-in type `typename`, by short name or under
/// `clojure.lang`/`java.lang`.
///
/// ABI: the codes match `cljn_type_key` in `runtime/60_records_and_dispatch.c`.
/// `clojure.lang` interfaces and abstract classes map onto the one native type
/// that implements them: `IPersistentMap`/`APersistentMap` are every native map
/// but not records, which keep their own keyword key (#416), and
/// `IPersistentList`/`ISeq` share the key of lists and seqs. `java.util.Map`
/// shares the map key and `Object` has the default key 1020; the protocol
/// lookup (`cljn_lookup_protocol`) falls back from a record to the map key and
/// from any non-nil value to the `Object` key (#462). `MapEntry`, `AMapEntry`,
/// `IMapEntry` and `java.util.Map$Entry` share the key 1027 of the entries
/// that maps produce, which fall back to the vector key (#1116).
pub(crate) fn dispatch_code(typename: &str) -> Option<i64> {
    if typename == "java.util.Map" {
        return Some(1006); // every native map; a record falls back to it (#462)
    }
    if typename == "java.util.Map$Entry" {
        return Some(1027); // map entries; they fall back to the vector key (#1116)
    }
    let short = NATIVE_PACKAGES
        .iter()
        .find_map(|package| typename.strip_prefix(package))
        .unwrap_or(typename);
    let code = match short {
        "Int" | "Long" | "Integer" | "Number" => 1000,
        "String" => 1001,
        "List" | "PersistentList" | "IPersistentList" | "ISeq" | "Cons" | "Seq" => 1002,
        "Fn" | "IFn" | "Function" => 1003,
        "Keyword" => 1004,
        "Vector" | "PersistentVector" | "APersistentVector" | "IPersistentVector" => 1005,
        "MapEntry" | "AMapEntry" | "IMapEntry" => 1027,
        "Map" | "PersistentArrayMap" | "PersistentHashMap" | "APersistentMap"
        | "IPersistentMap" => 1006,
        "Set" | "PersistentHashSet" | "APersistentSet" | "IPersistentSet" => 1007,
        "Nil" | "nil" => 1010,
        "Boolean" | "Bool" => 1011,
        "Symbol" => 1012,
        "Byte" => 1019,
        // The default of every non-nil value without a more specific key (#462).
        "Object" => 1020,
        _ => return None,
    };
    Some(code)
}

/// Registered classes whose instances are host objects of that class or of a
/// registered subclass, so their class name symbol is a sound `extend-type`
/// dispatch key. A class without its own implementation uses the one of its
/// nearest ancestor in the runtime class table, as the JVM does (#1056): an
/// extension of `java.io.Reader` reaches `java.io.StringReader`,
/// `java.io.PushbackReader` and `clojure.lang.LineNumberingPushbackReader`.
/// The native readers of `*in*`, `with-in-str`, `clojure.java.io/reader` and
/// `InputStreamReader.` report the same class name symbols (#1085). A `clojure.lang.LazySeq` extension is tried
/// before a `clojure.lang.ISeq` one (#977), whose fixnum key the runtime lookup
/// falls back to for lazy seqs.
const HOST_OBJECT_CLASSES: [&str; 19] = [
    "clojure.lang.Var",
    "java.util.regex.Pattern",
    "clojure.core.async.impl.channels.ManyToManyChannel",
    "org.slf4j.Logger",
    "org.slf4j.spi.MDCAdapter",
    "clojure.lang.PersistentQueue",
    "java.lang.Thread",
    "java.lang.StackTraceElement",
    "java.util.concurrent.atomic.AtomicLong",
    "java.util.concurrent.atomic.AtomicReference",
    "clojure.lang.SeqIterator",
    "java.io.Reader",
    "java.io.FilterReader",
    "java.io.StringReader",
    "java.io.BufferedReader",
    "java.io.InputStreamReader",
    "java.io.PushbackReader",
    "clojure.lang.LineNumberingPushbackReader",
    "clojure.lang.LazySeq",
];

/// The dispatch key of host-object class `typename` (#366): its fully qualified
/// name, which `cljn_type_key` returns for its instances. Written by full name
/// or by the short name, as [`dispatch_code`] accepts `clojure.lang` names.
///
/// ABI: `cljn_type_key` in `runtime/60_records_and_dispatch.c` returns the class
/// name symbol of a `T_HOST` object.
pub(crate) fn host_object_key(typename: &str) -> Option<&'static str> {
    HOST_OBJECT_CLASSES
        .iter()
        .copied()
        .find(|class| *class == typename || class.rsplit('.').next() == Some(typename))
}

/// The record `typename` names, as written or by the last segment of a fully
/// qualified class name (`io.pedestal.http.route.types.RoutingTable`).
pub(crate) fn record_name<'r>(typename: &str, records: &'r HashSet<String>) -> Option<&'r str> {
    let short = typename.rsplit('.').next().unwrap_or(typename);
    records.get(short).map(String::as_str)
}

/// How `(instance? Class x)` tests `x` for a literal class.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum InstanceTest {
    /// Call the compiled-core predicate of this name on `x`.
    Predicate(&'static str),
    /// `x` is an instance of the record with this name.
    Record(String),
    /// `x` has this exact compiled deftype class.
    Deftype(String),
    /// `x` has one of these compiled deftype classes: the program's deftypes,
    /// for `clojure.lang.IType` (#1130).
    Deftypes(Vec<String>),
    /// `(type x)` is one of these fully qualified class names (a registered host
    /// class and its registered subclasses).
    Classes(Vec<&'static str>),
}

/// The compiled-core predicate for the JVM type `full` (fully qualified, or a
/// short `java.lang` name), when native values of that type have one.
fn type_predicate(full: &str) -> Option<&'static str> {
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
pub(crate) const HIERARCHY_CLASSES: [&str; 69] = [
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
const JVM_ONLY_SEQ_CLASSES: [&str; 5] = [
    "clojure.lang.Cons",
    "clojure.lang.LazySeq",
    "clojure.lang.PersistentArrayMap$Seq",
    "clojure.lang.PersistentHashMap$NodeSeq",
    "clojure.lang.PersistentVector$ChunkedSeq",
];

/// Whether fully qualified class `qualified` is a class value tested only at
/// run time by the compiled-core `instance?`: a class of the native value
/// hierarchy (#417) or a JVM-only seq class (#866).
fn run_time_class(qualified: &str) -> bool {
    HIERARCHY_CLASSES.contains(&qualified) || JVM_ONLY_SEQ_CLASSES.contains(&qualified)
}

/// `full` qualified as a `java.lang` class when written by its short name.
fn qualified_class(full: &str) -> String {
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
pub(crate) fn class_value(name: &str, full: &str, resolve: ClassResolver<'_>) -> Option<String> {
    let qualified = qualified_class(full);
    if type_predicate(full).is_some() || run_time_class(&qualified) {
        return Some(qualified);
    }
    resolve(name).map(|class| class.name.to_string())
}

/// The test for `(instance? name x)`, where `full` is `name` after `:import`
/// resolution: a record first, then a built-in type, then a registered host
/// class (by `resolve`, which applies the same imports) outside the run-time
/// class hierarchy. `None` for a class the native subset does not know and
/// for a hierarchy class, which `instance?` tests at run time.
pub(crate) fn instance_test(
    name: &str,
    full: &str,
    records: &HashSet<String>,
    resolve: ClassResolver<'_>,
) -> Option<InstanceTest> {
    if let Some(record) = record_name(full, records) {
        return Some(InstanceTest::Record(record.to_string()));
    }
    if let Some(predicate) = type_predicate(full) {
        return Some(InstanceTest::Predicate(predicate));
    }
    // A class of the native value hierarchy is tested at run time even when the
    // registry also lists its members, as `clojure.lang.Sorted` (#1132).
    if run_time_class(&qualified_class(full)) {
        return None;
    }
    resolve(name).map(|class| InstanceTest::Classes(subclasses_of(class)))
}

/// The form that applies `test` to the value form `x`.
fn test_form(test: InstanceTest, x: &SForm, span: Span) -> SForm {
    let form = |f: Form| Spanned::new(f, span);
    let core = |n: &str| form(Form::Symbol(Name::qualified("clojure.core", n)));
    let list = |items: Vec<SForm>| form(Form::List(items));
    let keys = match test {
        InstanceTest::Predicate(predicate) => return list(vec![core(predicate), x.clone()]),
        InstanceTest::Record(name) => vec![form(Form::Keyword(Name::simple(&name)))],
        InstanceTest::Deftype(name) => vec![form(Form::sym(&name))],
        InstanceTest::Deftypes(names) => names.iter().map(|n| form(Form::sym(n))).collect(),
        InstanceTest::Classes(classes) => classes.iter().map(|c| form(Form::sym(c))).collect(),
    };
    list(vec![
        core("contains?"),
        list(vec![form(Form::sym("quote")), form(Form::Set(keys))]),
        list(vec![core("type"), x.clone()]),
    ])
}

impl Analyzer<'_> {
    /// The class name `name` stands for in the current namespace through its
    /// `:import`, or `name` itself.
    pub(crate) fn imported_name(&self, name: &str) -> String {
        self.refers
            .get(&self.cur_ns)
            .and_then(|refers| refers.imports.get(name))
            .cloned()
            .unwrap_or_else(|| name.to_string())
    }

    /// The value of unqualified symbol `name` when it names a class: its class
    /// name symbol (see [`class_value`]), or `None`.
    pub(crate) fn analyze_class_value(&self, name: &str) -> Option<Ast> {
        if !looks_like_class(name) {
            return None;
        }
        let full = self.imported_name(name);
        class_value(name, &full, &|c| self.host_class(c))
            .or_else(|| self.jvm_class_value(name, &full))
            .map(Ast::Symbol)
    }

    /// With `--jvm-interop` (#604), the Java name of a class the registry does
    /// not know, written `:import`ed (`full` differs from `name`) or package
    /// qualified: the bridge passes that symbol to Java as its `Class`. An
    /// unqualified, unimported name stays unresolved, so a typo is not taken
    /// for a `java.lang` class.
    fn jvm_class_value(&self, name: &str, full: &str) -> Option<String> {
        let named = full != name || name.contains('.');
        (self.jvm_interop && named).then(|| crate::jvm_interop::java_name(full))
    }

    /// Resolves an exact deftype class using an explicit import, qualified name
    /// or the current namespace. Bare names never search other namespaces.
    fn deftype_instance(&self, name: &str, full: &str) -> Option<InstanceTest> {
        let class = if name != full || full.contains('.') {
            full.to_string()
        } else {
            format!("{}.{}", self.cur_ns.replace('-', "_"), name)
        };
        self.deftypes
            .contains_key(&class)
            .then_some(InstanceTest::Deftype(class))
    }

    /// `clojure.lang.IType`, the marker interface of every `deftype` class
    /// (#1130): a test against all the program's deftype classes, sorted and
    /// without duplicates, so records and other values fail it.
    fn itype_instance(&self, full: &str) -> Option<InstanceTest> {
        (full == "clojure.lang.IType").then(|| {
            let classes: std::collections::BTreeSet<&String> = self.deftypes.values().collect();
            InstanceTest::Deftypes(classes.into_iter().cloned().collect())
        })
    }

    /// Lowers `(instance? Class x)` when `Class` is a literal class name: a
    /// record, a compiled deftype, a built-in type or a registered host
    /// class. Returns `None` when `Class` is an expression, a local or another
    /// class of the native value hierarchy (#417), which the compiled-core
    /// `instance?` tests against `(type x)` at run time.
    ///
    /// # Errors
    ///
    /// E0100 for a wrong argument count, E0140 for a class name the native subset
    /// does not know, and analysis errors of `x`.
    pub(crate) fn analyze_instance(
        &mut self,
        args: &[SForm],
        span: Span,
    ) -> Option<Result<Ast, Diagnostic>> {
        let [class, x] = args else {
            return Some(Err(unsupported("instance? requer classe e valor", span)));
        };
        let Form::Symbol(Name { ns: None, name }) = class.node.strip_meta() else {
            return None;
        };
        let full = self.imported_name(name);
        let deftype = self
            .deftype_instance(name, &full)
            .or_else(|| self.itype_instance(&full));
        let literal = deftype.is_some()
            || looks_like_class(&full)
            || record_name(&full, self.records).is_some();
        if !literal || self.resolve(name).is_some() {
            return None;
        }
        let test =
            deftype.or_else(|| instance_test(name, &full, self.records, &|c| self.host_class(c)));
        let Some(test) = test else {
            // A hierarchy class without a predicate is tested at run time (#417),
            // as is a JVM-only seq class, which no native value has (#866).
            if run_time_class(&qualified_class(&full)) {
                return None;
            }
            if self.jvm_interop {
                let java = crate::jvm_interop::string(&self.java_class_name(name), span);
                let call = crate::jvm_interop::bridge_call(
                    crate::jvm_interop::JvmOp::InstanceP,
                    java,
                    vec![x.clone()],
                    span,
                );
                return Some(self.analyze(&call, false));
            }
            return Some(Err(unsupported_class(name, class.span)));
        };
        Some(self.analyze(&test_form(test, x, span), false))
    }
}

#[cfg(test)]
#[path = "../tests/unit/type_names/mod.rs"]
mod tests;
