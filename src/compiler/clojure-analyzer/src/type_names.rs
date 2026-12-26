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
pub(crate) use clojure_expand::class_values::{class_value, HIERARCHY_CLASSES};
use clojure_expand::class_values::{qualified_class, run_time_class, type_predicate};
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
/// from any non-nil value to the `Object` key (#462). `MapEntry` and
/// `AMapEntry` share the key 1027 of the entries that maps produce, which fall
/// back to the vector key (#1116) and then to the key 1031 of the entry
/// interfaces `IMapEntry` and `java.util.Map$Entry`, as the JVM tries the
/// `APersistentVector` superclass of an entry before its interfaces (#1356). `Double`,
/// `Ratio`, `BigInt`, `java.math.BigInteger` and `java.math.BigDecimal` have
/// the keys of their native numbers (ADR-0027, #1260). `Class` has the key
/// 1030 that `cljn_protocol_key` gives class value symbols, which falls back
/// to the Symbol key (#1349).
pub(crate) fn dispatch_code(typename: &str) -> Option<i64> {
    match typename {
        "java.util.Map" => return Some(1006), // every native map; a record falls back to it (#462)
        "java.util.Map$Entry" => return Some(1031), // map entries, after the vector key (#1116, #1356)
        "java.math.BigInteger" | "BigInteger" => return Some(1022),
        "java.math.BigDecimal" | "BigDecimal" => return Some(1024),
        _ => {}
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
        "MapEntry" | "AMapEntry" => 1027,
        "IMapEntry" => 1031,
        "Map" | "PersistentArrayMap" | "PersistentHashMap" | "APersistentMap"
        | "IPersistentMap" => 1006,
        "Set" | "PersistentHashSet" | "APersistentSet" | "IPersistentSet" => 1007,
        "Nil" | "nil" => 1010,
        "Boolean" | "Bool" => 1011,
        "Symbol" => 1012,
        "Byte" => 1019,
        "BigInt" => 1021,
        "Ratio" => 1023,
        "Character" => 1026,
        "Double" => 1028,
        "Atom" => 1029,
        "Volatile" => 1032,
        "Delay" => 1033,
        // Class values, symbols such as `java.lang.String`, which fall back to
        // the Symbol key (#1349).
        "Class" => 1030,
        // The default of every non-nil value without a more specific key (#462).
        "Object" => 1020,
        _ => return None,
    };
    Some(code)
}

/// The dispatch keys of the native types that implement JVM interface
/// `typename` (#1260): keywords and symbols for `clojure.lang.Named`, strings
/// and StringBuilders for `java.lang.CharSequence`, lists and seqs, vectors
/// (with their map entries) and sets for `java.util.Collection`, and the
/// distinct native reference kinds for JVM reference interfaces (#1326).
/// Returns `None` for other names. Maps are not
/// Collections, as on the JVM.
///
/// ABI: the codes match `cljn_type_key` in `runtime/60_records_and_dispatch.c`.
pub(crate) fn interface_codes(typename: &str) -> Option<&'static [i64]> {
    match typename {
        "clojure.lang.Named" | "Named" => Some(&[1004, 1012]),
        "java.lang.CharSequence" | "CharSequence" => Some(&[1001, 1013]),
        "java.util.Collection" | "Collection" => Some(&[1002, 1005, 1007]),
        "clojure.lang.IDeref" | "IDeref" => Some(&[1029, 1032, 1033]),
        "clojure.lang.IRef" | "IRef" | "clojure.lang.IReference" | "IReference" => Some(&[1029]),
        "clojure.lang.IPending" | "IPending" => Some(&[1033]),
        "clojure.lang.IBlockingDeref" | "IBlockingDeref" => Some(&[]),
        _ => None,
    }
}

/// The host-object classes that implement JVM interface `typename` beside
/// the native types of [`interface_codes`], including Vars, namespaces,
/// lazy sequences and futures where their JVM class implements the interface.
///
/// ABI: `cljn_type_key` returns these class name symbols for their instances.
pub(crate) fn interface_host_classes(typename: &str) -> &'static [&'static str] {
    match typename {
        "clojure.lang.IDeref" | "IDeref" => &[
            "clojure.lang.Var",
            "clojure.lang.Reduced",
            "clojure.core$future_call$reify",
        ],
        "clojure.lang.IRef" | "IRef" => &["clojure.lang.Var"],
        "clojure.lang.IReference" | "IReference" => &["clojure.lang.Var", "clojure.lang.Namespace"],
        "clojure.lang.IPending" | "IPending" => &[
            "clojure.lang.LazySeq",
            "clojure.lang.Iterate",
            "clojure.core$future_call$reify",
        ],
        "clojure.lang.IBlockingDeref" | "IBlockingDeref" => &["clojure.core$future_call$reify"],
        _ => &[],
    }
}

/// JDK classes that no native value is an instance of, so an `extend-type`
/// of them can never dispatch and compiles to nothing (#1260): the boxed
/// `Short` and `Float`, which native numbers never produce, and the
/// `AtomicInteger` that the runtime does not emulate.
const CLASSES_WITHOUT_NATIVE_VALUES: [&str; 3] = [
    "java.lang.Short",
    "java.lang.Float",
    "java.util.concurrent.atomic.AtomicInteger",
];

/// Whether `typename`, by fully qualified name or a `java.lang` short name,
/// is one of [`CLASSES_WITHOUT_NATIVE_VALUES`].
pub(crate) fn without_native_values(typename: &str) -> bool {
    CLASSES_WITHOUT_NATIVE_VALUES
        .iter()
        .any(|class| *class == typename || class.strip_prefix("java.lang.") == Some(typename))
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
const HOST_OBJECT_CLASSES: [&str; 24] = [
    "clojure.lang.Var",
    // The emulated UUID, Dates, Timestamp and Instant of the compiled core
    // (#896, #1260, #1314, #1348, #1351).
    "java.util.UUID",
    "java.util.Date",
    "java.sql.Date",
    "java.sql.Timestamp",
    "java.time.Instant",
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
            .or_else(|| self.protocol_interface(&full))
            .or_else(|| self.jvm_class_value(name, &full))
            .map(Ast::Symbol)
    }

    /// The interface `defprotocol` generates on the JVM, written by its
    /// package-qualified name `ns.Proto`, as schema.core names `Schema` to
    /// define and prefer `print-method` methods on it (#1349): the class name
    /// symbol itself, when `Proto` is a protocol of the program. Protocol names
    /// are project-global, so the package is not checked.
    fn protocol_interface(&self, full: &str) -> Option<String> {
        let (package, short) = full.rsplit_once('.')?;
        (!package.is_empty() && self.protocols.contains_key(short)).then(|| full.to_string())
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
