//! Unit tests for class_names.rs.

use super::*;
use clojure_syntax::Form;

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
fn array_classes_map_to_their_binary_name_symbols() {
    let table = entries("", JdkEmulation::Disabled);
    assert_eq!(table["\"[J\""], "(clojure.core/symbol \"[J\")");
    assert_eq!(table["\"[D\""], "(clojure.core/symbol \"[D\")");
    assert_eq!(
        table["\"[Ljava.lang.Object;\""],
        "(clojure.core/symbol \"[Ljava.lang.Object;\")"
    );
    assert!(!table.contains_key("\"[Ljava.lang.String;\""));
}

#[test]
fn emulated_classes_are_absent_without_emulation() {
    let table = entries("", JdkEmulation::Disabled);
    assert!(!table.contains_key("\"java.util.Date\""));
    assert!(table.contains_key("\"java.lang.String\""));
}
