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
fn only_class_forname_names_the_lookup() {
    let name = |text: &str| match forms(text).remove(0).node {
        Form::Symbol(n) => n,
        other => panic!("{other:?}"),
    };
    assert!(names_for_name(&name("Class/forName")));
    assert!(names_for_name(&name("java.lang.Class/forName")));
    assert!(!names_for_name(&name("Charset/forName")));
    assert!(!names_for_name(&name("forName")));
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
fn only_forname_receives_the_class_table() {
    let class = find_class("java.lang.Class", JdkEmulation::Enabled).expect("registered");
    let string = find_class("java.lang.String", JdkEmulation::Enabled).expect("registered");
    let span = Span::point(0, 0);
    let extra = static_extra_args(class, "forName", span);
    assert_eq!(extra.len(), 1);
    assert_eq!(
        extra[0].node.to_string(),
        "(clojure.core/__cljn-class-names)"
    );
    assert!(static_extra_args(class, "getName", span).is_empty());
    assert!(static_extra_args(string, "forName", span).is_empty());
}
