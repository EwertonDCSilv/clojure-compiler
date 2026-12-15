//! Unit tests for class_names.rs.

use super::*;
use clojure_span::Span;

fn forms(source: &str) -> Vec<SForm> {
    clojure_reader::read_all(0, source).expect("reader")
}

fn entries(source: &str, emulation: JdkEmulation) -> BTreeMap<String, String> {
    let deftypes = HashMap::from([("T".to_string(), "a.b_c.T".to_string())]);
    let classes = BuildClasses {
        deftypes: &deftypes,
        emulation,
    };
    class_entries(&forms(source), &classes)
}

#[test]
fn only_class_table_members_trigger_the_tables() {
    let name = |text: &str| match forms(text).remove(0).node {
        Form::Symbol(n) => n,
        other => panic!("{other:?}"),
    };
    assert!(uses_class_tables(&name("Class/forName")));
    assert!(uses_class_tables(&name("java.lang.Class/forName")));
    assert!(uses_class_tables(&name("Reflector/invokeConstructor")));
    assert!(uses_class_tables(&name(
        "clojure.lang.Reflector/invokeStaticMethod"
    )));
    assert!(uses_class_tables(&name(".getConstructors")));
    assert!(!uses_class_tables(&name("Reflector/getField")));
    assert!(!uses_class_tables(&name("Charset/forName")));
    assert!(!uses_class_tables(&name("forName")));
}

#[test]
fn the_table_maps_registered_hierarchy_deftype_and_record_classes() {
    let table = entries(
        "(ns a.b-c) (defrecord R [x]) (ns d) (defrecord S [y])",
        JdkEmulation::Enabled,
    );
    assert_eq!(table["\"java.lang.String\""], "(quote java.lang.String)");
    assert_eq!(table["\"clojure.lang.IFn\""], "(quote clojure.lang.IFn)");
    assert_eq!(table["\"a.b_c.T\""], "(quote a.b_c.T)");
    assert_eq!(table["\"a.b_c.R\""], ":R");
    assert_eq!(table["\"d.S\""], ":S");
    assert_eq!(table["\"java.util.Date\""], "(quote java.util.Date)");
}

#[test]
fn emulated_classes_are_absent_without_emulation() {
    let table = entries("", JdkEmulation::Disabled);
    assert!(!table.contains_key("\"java.util.Date\""));
    assert!(table.contains_key("\"java.lang.String\""));
}

#[test]
fn class_and_reflector_statics_receive_their_tables() {
    let found = |name: &str| find_class(name, JdkEmulation::Enabled).expect("registered");
    let span = Span::point(0, 0);
    let text = |args: Vec<SForm>| args.iter().map(|a| a.node.to_string()).collect::<Vec<_>>();
    assert_eq!(
        text(static_extra_args(found("java.lang.Class"), "forName", span)),
        ["(clojure.core/__cljn-class-names)"]
    );
    assert_eq!(
        text(static_extra_args(
            found("clojure.lang.Reflector"),
            "invokeConstructor",
            span
        )),
        ["(clojure.core/__cljn-constructor-table)"]
    );
    assert!(static_extra_args(found("java.lang.Class"), "getName", span).is_empty());
    assert!(static_extra_args(found("java.lang.String"), "forName", span).is_empty());
}

#[test]
fn only_get_constructors_receives_the_constructor_table() {
    let span = Span::point(0, 0);
    assert_eq!(instance_extra_args("getConstructors", 0, span).len(), 1);
    assert!(instance_extra_args("getConstructors", 1, span).is_empty());
    assert!(instance_extra_args("getName", 0, span).is_empty());
}
