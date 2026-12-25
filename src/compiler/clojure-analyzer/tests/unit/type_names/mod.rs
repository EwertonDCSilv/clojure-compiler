//! Unit tests for type_names.rs.

use super::*;
use crate::host_classes::{HostClass, JdkEmulation};
use clojure_expand::class_values::JVM_ONLY_SEQ_CLASSES;

/// The registered class `name` with JDK emulation enabled, as default builds
/// resolve classes (#893).
fn find_class(name: &str) -> Option<&'static HostClass> {
    crate::host_classes::find_class(name, JdkEmulation::Enabled)
}

fn records(names: &[&str]) -> HashSet<String> {
    names.iter().map(|n| n.to_string()).collect()
}

/// The diagnostic codes of analyzing program `source`, in emission order.
fn codes(source: &str) -> Vec<String> {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    match crate::analyze(&forms) {
        Ok(_) => Vec::new(),
        Err(diagnostics) => diagnostics
            .items
            .iter()
            .map(|d| format!("{} {}", d.code, d.message))
            .collect(),
    }
}

#[test]
fn dispatch_codes_accept_short_and_native_package_names() {
    assert_eq!(dispatch_code("String"), Some(1001));
    assert_eq!(dispatch_code("java.lang.String"), Some(1001));
    assert_eq!(dispatch_code("IPersistentMap"), Some(1006));
    assert_eq!(dispatch_code("clojure.lang.IPersistentMap"), Some(1006));
    assert_eq!(dispatch_code("clojure.lang.IPersistentVector"), Some(1005));
    assert_eq!(dispatch_code("clojure.lang.Keyword"), Some(1004));
    assert_eq!(dispatch_code("clojure.lang.Fn"), Some(1003));
    assert_eq!(dispatch_code("IPersistentList"), Some(1002));
    assert_eq!(dispatch_code("nil"), Some(1010));
    assert_eq!(dispatch_code("APersistentVector"), Some(1005));
    assert_eq!(dispatch_code("clojure.lang.APersistentMap"), Some(1006));
    assert_eq!(dispatch_code("APersistentSet"), Some(1007));
    assert_eq!(dispatch_code("Byte"), Some(1019));
    assert_eq!(dispatch_code("java.lang.Byte"), Some(1019));
    // #462: java.util.Map is every native map; Object is the default key.
    assert_eq!(dispatch_code("java.util.Map"), Some(1006));
    assert_eq!(dispatch_code("Object"), Some(1020));
    assert_eq!(dispatch_code("java.lang.Object"), Some(1020));
    // #1116: the entries a map produces have their own key, 1027, and the
    // entry interfaces a key the runtime tries after the vector one (#1356).
    assert_eq!(dispatch_code("java.util.Map$Entry"), Some(1031));
    assert_eq!(dispatch_code("clojure.lang.IMapEntry"), Some(1031));
    assert_eq!(dispatch_code("AMapEntry"), Some(1027));
    assert_eq!(dispatch_code("clojure.lang.MapEntry"), Some(1027));
    assert_eq!(dispatch_code("java.util.List"), None);
    assert_eq!(dispatch_code("Var"), None);
}

#[test]
fn records_resolve_by_short_or_qualified_name() {
    let known = records(&["RoutingTable"]);
    assert_eq!(record_name("RoutingTable", &known), Some("RoutingTable"));
    assert_eq!(
        record_name("io.pedestal.http.route.types.RoutingTable", &known),
        Some("RoutingTable")
    );
    assert_eq!(record_name("Route", &known), None);
}

#[test]
fn instance_tests_prefer_records_then_types_then_host_classes() {
    let known = records(&["Route", "String"]);
    let test = |name: &str, full: &str| instance_test(name, full, &known, &find_class);
    assert_eq!(
        test("Route", "a.b.Route"),
        Some(InstanceTest::Record("Route".into()))
    );
    assert_eq!(
        test("String", "String"),
        Some(InstanceTest::Record("String".into())),
        "a user record shadows the java.lang name"
    );
    assert_eq!(
        test("Named", "clojure.lang.Named"),
        Some(InstanceTest::Predicate("ident?"))
    );
    assert_eq!(
        test("IPersistentMap", "clojure.lang.IPersistentMap"),
        Some(InstanceTest::Predicate("__cljn-instance-map?"))
    );
    assert_eq!(
        test("Long", "Long"),
        Some(InstanceTest::Predicate("__cljn-long?")),
        "a Byte is an integer but not a Long (#461)"
    );
    assert_eq!(
        test("Byte", "java.lang.Byte"),
        Some(InstanceTest::Predicate("__cljn-byte?"))
    );
    // schema.core tests refs, atoms and struct maps (#1349).
    assert_eq!(
        test("IDeref", "clojure.lang.IDeref"),
        Some(InstanceTest::Predicate("__cljn-ideref?"))
    );
    assert_eq!(
        test("Atom", "clojure.lang.Atom"),
        Some(InstanceTest::Predicate("__cljn-atom-instance?"))
    );
    assert_eq!(
        test("PersistentStructMap", "clojure.lang.PersistentStructMap"),
        Some(InstanceTest::Predicate("__cljn-no-instance?"))
    );
    assert_eq!(
        test("Agent", "clojure.lang.Agent"),
        Some(InstanceTest::Predicate("__cljn-no-instance?"))
    );
    let Some(InstanceTest::Classes(classes)) = test("RuntimeException", "RuntimeException") else {
        panic!("RuntimeException is a registered host class");
    };
    assert!(classes.contains(&"clojure.lang.ExceptionInfo"));
    assert!(!classes.contains(&"java.lang.Exception"));
    assert_eq!(
        test("IPersistentMap", "IPersistentMap"),
        None,
        "clojure.lang names need :import, as on the JVM"
    );
    assert_eq!(test("Pattern", "Pattern"), None);
}

#[test]
fn test_forms_call_predicates_or_compare_types() {
    let span = Span::point(0, 0);
    let x = Spanned::new(Form::sym("x"), span);
    let render = |test| test_form(test, &x, span).node.to_string();
    assert_eq!(
        render(InstanceTest::Predicate("ident?")),
        "(clojure.core/ident? x)"
    );
    assert_eq!(
        render(InstanceTest::Record("Route".into())),
        "(clojure.core/contains? (quote #{:Route}) (clojure.core/type x))"
    );
    assert_eq!(
        render(InstanceTest::Classes(vec![
            "java.lang.IllegalStateException"
        ])),
        "(clojure.core/contains? (quote #{java.lang.IllegalStateException}) (clojure.core/type x))"
    );
    assert_eq!(
        render(InstanceTest::Deftypes(vec!["a.T".into(), "b.U".into()])),
        "(clojure.core/contains? (quote #{a.T b.U}) (clojure.core/type x))"
    );
    assert_eq!(
        render(InstanceTest::Deftypes(Vec::new())),
        "(clojure.core/contains? (quote #{}) (clojure.core/type x))"
    );
}

/// `clojure.lang.IType` (#1130) is a literal class with or without deftypes,
/// written by its full name only, as `clojure.lang` is not imported.
#[test]
fn itype_instance_tests_name_every_deftype_class() {
    for source in [
        "(ns clojure.core) (defn type [x] x) (ns user) (defn f [x] (instance? clojure.lang.IType x))",
        "(ns clojure.core) (defn type [x] x) (ns user) (deftype T [a]) (ns b) (deftype U [a]) \
         (defn f [x] (instance? clojure.lang.IType x))",
    ] {
        assert_eq!(codes(source), Vec::<String>::new(), "{source}");
    }
    let unknown =
        codes("(ns clojure.core) (defn type [x] x) (ns user) (defn f [x] (instance? IType x))");
    assert!(
        unknown.len() == 1 && unknown[0].starts_with("E0140"),
        "{unknown:?}"
    );
}

#[test]
fn instance_calls_resolve_imports_locals_and_reject_unknown_classes() {
    assert_eq!(
        codes("(ns a (:import (clojure.lang Keyword))) (defn f [x] (instance? Keyword x))"),
        Vec::<String>::new()
    );
    // Without the compiled core loaded, the run-time comparison shows up as an
    // unresolved call of its `instance?` function.
    assert_eq!(
        codes("(defn f [c x] (instance? c x)) (defn g [Klass x] (instance? Klass x))"),
        [
            "E0101 função não resolvida: instance?",
            "E0101 função não resolvida: instance?"
        ],
        "a class held in a local is compared at run time"
    );
    assert_eq!(
        codes("(defn f [x] (instance? Pattern x))"),
        ["E0140 classe do host não suportada: Pattern"]
    );
    assert_eq!(
        codes("(defn f [x] (instance? String))"),
        ["E0100 instance? requer classe e valor"]
    );
}

#[test]
fn class_names_as_values_are_their_fully_qualified_symbols() {
    let value = |name: &str, full: &str| class_value(name, full, &find_class);
    assert_eq!(
        value("String", "String").as_deref(),
        Some("java.lang.String")
    );
    assert_eq!(
        value("Keyword", "clojure.lang.Keyword").as_deref(),
        Some("clojure.lang.Keyword")
    );
    assert_eq!(
        value("Thread", "Thread").as_deref(),
        Some("java.lang.Thread")
    );
    assert_eq!(
        value("AtomicLong", "AtomicLong"),
        None,
        "outside java.lang the class needs :import"
    );
    assert_eq!(value("Pattern", "Pattern"), None);
}

#[test]
fn class_values_resolve_only_unbound_class_like_names() {
    assert_eq!(codes("(def s String) (def t Thread)"), Vec::<String>::new());
    assert_eq!(
        codes("(def p Pattern)"),
        ["E0101 símbolo não resolvido: Pattern"]
    );
}

#[test]
fn hierarchy_classes_are_values_and_run_time_instance_tests() {
    let value = |name: &str, full: &str| class_value(name, full, &find_class);
    assert_eq!(
        value("APersistentMap", "clojure.lang.APersistentMap").as_deref(),
        Some("clojure.lang.APersistentMap")
    );
    assert_eq!(
        value("Number", "Number").as_deref(),
        Some("java.lang.Number")
    );
    assert_eq!(
        value("java.util.Map", "java.util.Map").as_deref(),
        Some("java.util.Map")
    );
    assert_eq!(value("Counted", "Counted"), None);
    assert_eq!(
        codes(
            "(defn instance? [c x] c) (def m clojure.lang.PersistentHashMap) \
             (instance? java.util.Map {})"
        ),
        Vec::<String>::new()
    );
    assert_eq!(
        codes("(instance? java.util.Mapp {})"),
        ["E0140 classe do host não suportada: java.util.Mapp"]
    );
}

#[test]
fn reader_classes_are_dispatch_keys_inherited_through_the_class_table() {
    assert_eq!(host_object_key("java.io.Reader"), Some("java.io.Reader"));
    assert_eq!(host_object_key("Reader"), Some("java.io.Reader"));
    assert_eq!(
        host_object_key("FilterReader"),
        Some("java.io.FilterReader")
    );
    assert_eq!(
        host_object_key("java.io.StringReader"),
        Some("java.io.StringReader")
    );
    // The native readers of io/reader and InputStreamReader. report these (#1085).
    assert_eq!(
        host_object_key("java.io.BufferedReader"),
        Some("java.io.BufferedReader")
    );
    assert_eq!(
        host_object_key("InputStreamReader"),
        Some("java.io.InputStreamReader")
    );
    assert_eq!(host_object_key("java.io.FileReader"), None, "no instances");
}

#[test]
fn host_object_keys_name_leaf_host_object_classes_only() {
    assert_eq!(host_object_key("Var"), Some("clojure.lang.Var"));
    assert_eq!(
        host_object_key("clojure.lang.Var"),
        Some("clojure.lang.Var")
    );
    assert_eq!(
        host_object_key("PersistentQueue"),
        Some("clojure.lang.PersistentQueue")
    );
    assert_eq!(host_object_key("Logger"), Some("org.slf4j.Logger"));
    assert_eq!(
        host_object_key("clojure.lang.LazySeq"),
        Some("clojure.lang.LazySeq"),
        "every lazy-seq is a LazySeq host object (#977)"
    );
    assert_eq!(
        host_object_key("org.slf4j.spi.MDCAdapter"),
        Some("org.slf4j.spi.MDCAdapter")
    );
    assert_eq!(
        host_object_key("LoggerFactory"),
        None,
        "it has no instances"
    );
    assert_eq!(host_object_key("Throwable"), None, "it has subclasses");
    assert_eq!(host_object_key("Object"), None);
    assert_eq!(host_object_key("java.lang.Class"), None);
    assert_eq!(
        host_object_key("Timestamp"),
        Some("java.sql.Timestamp"),
        "fipp.ednize extends Timestamp (#1351)"
    );
    assert_eq!(host_object_key("a.b.Var"), None);
}

#[test]
fn closeable_is_a_predicate_over_native_closeable_values() {
    assert_eq!(
        type_predicate("java.io.Closeable"),
        Some("__cljn-closeable-instance?")
    );
    assert_eq!(type_predicate("Closeable"), None);
    assert_eq!(type_predicate("java.lang.AutoCloseable"), None);
}

/// The diagnostic codes of analyzing `source` with `--jvm-interop` (#604).
fn interop_codes(source: &str) -> Vec<String> {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    let options = crate::AnalyzeOptions {
        jvm_interop: true,
        ..Default::default()
    };
    match crate::analyze_with(&forms, &options) {
        Ok(_) => Vec::new(),
        Err(diagnostics) => diagnostics
            .items
            .iter()
            .map(|d| d.code.to_string())
            .collect(),
    }
}

#[test]
fn bridge_class_names_are_values_only_with_jvm_interop() {
    let source = "(ns a (:import (java.math RoundingMode)))\n(println RoundingMode java.util.Date)";
    assert!(interop_codes(source).is_empty());
    let native = codes(source);
    assert!(
        !native.is_empty() && native.iter().all(|c| c.starts_with("E0101")),
        "{native:?}"
    );
    // An unimported short name is not taken for a java.lang class.
    assert_eq!(
        interop_codes("(println Rounding)"),
        vec!["E0101".to_string()]
    );
}

/// JVM-only seq classes (#866) are class values and run-time `instance?` tests,
/// but other unknown `clojure.lang` names stay errors.
#[test]
fn jvm_only_seq_classes_are_values_tested_at_run_time() {
    let none: ClassResolver<'_> = &|_| None;
    for class in JVM_ONLY_SEQ_CLASSES {
        assert_eq!(class_value(class, class, none), Some(class.to_string()));
        assert!(run_time_class(class));
    }
    assert_eq!(
        class_value(
            "clojure.lang.LockingTransaction",
            "clojure.lang.LockingTransaction",
            none
        ),
        None
    );
    assert!(!run_time_class("clojure.lang.LockingTransaction"));
    // No value is an agent, so `instance?` tests false (#1350).
    assert_eq!(
        type_predicate("clojure.lang.Agent"),
        Some("__cljn-no-instance?")
    );
    // Ratio became a native value class with a predicate (ADR-0027, #912).
    assert_eq!(type_predicate("clojure.lang.Ratio"), Some("ratio?"));
    assert!(run_time_class("clojure.lang.Ratio"));
    // BigDecimal likewise, by its java.math name (ADR-0027, #914).
    assert_eq!(type_predicate("java.math.BigDecimal"), Some("decimal?"));
    // Map entries test with map-entry? (#1116).
    assert_eq!(type_predicate("java.util.Map$Entry"), Some("map-entry?"));
    assert_eq!(type_predicate("clojure.lang.MapEntry"), Some("map-entry?"));
    assert!(run_time_class("java.math.BigDecimal"));
    assert_eq!(
        codes("(defn instance? [c x] c) (defn f [x] (instance? clojure.lang.Cons x))"),
        Vec::<String>::new()
    );
    let unknown = codes(
        "(defn instance? [c x] c) (defn f [x] (instance? clojure.lang.LockingTransaction x))",
    );
    assert!(
        unknown.len() == 1 && unknown[0].starts_with("E0140"),
        "{unknown:?}"
    );
}

#[test]
fn class_values_dispatch_on_the_class_key() {
    // schema.core extends its Schema protocol to Class (#1349).
    assert_eq!(dispatch_code("java.lang.Class"), Some(1030));
    assert_eq!(dispatch_code("Class"), Some(1030));
    assert!(!without_native_values("java.lang.Class"));
}

/// The debug text of the analyzed program `source`, or its diagnostics.
fn analyzed(source: &str) -> Result<String, Vec<String>> {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    crate::analyze(&forms)
        .map(|program| format!("{program:?}"))
        .map_err(|diagnostics| {
            diagnostics
                .items
                .iter()
                .map(|d| d.message.clone())
                .collect()
        })
}

#[test]
fn a_protocol_interface_name_is_its_class_value() {
    // schema.core names its Schema protocol's interface (#1349).
    let text =
        analyzed("(ns my-lib.core) (defprotocol Schema (explain [x])) (def t my_lib.core.Schema)")
            .expect("analyzed");
    assert!(text.contains("Symbol(\"my_lib.core.Schema\")"), "{text}");
    let errors = analyzed("(ns my-lib.core) (def t my_lib.core.Missing)").unwrap_err();
    assert!(
        errors.iter().any(|e| e.contains("my_lib.core.Missing")),
        "{errors:?}"
    );
}
