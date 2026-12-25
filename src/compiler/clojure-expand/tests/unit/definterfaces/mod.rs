//! Unit tests for definterfaces.rs.

use super::*;
use clojure_span::SourceMap;

/// The forms of `source`.
fn read(source: &str) -> Vec<SForm> {
    let mut sources = SourceMap::new();
    let id = sources.add("definterfaces.clj", source);
    clojure_reader::read_all(id, source).expect("valid test source")
}

/// The one form of `source`.
fn read_one(source: &str) -> SForm {
    read(source).remove(0)
}

/// The interfaces of `source`, each declared in namespace `app.core`.
fn interfaces(source: &str) -> Interfaces {
    let mut table = Interfaces::default();
    for form in read(source) {
        table.insert(parse(&form, "app.core").expect("a definterface"));
    }
    table
}

#[test]
fn a_definterface_declares_its_methods_without_their_hints() {
    let form = read_one("(definterface IRange (^long range [^long lo hi]) (size []))");
    let interface = parse(&form, "app.core").expect("parsed");
    assert_eq!(interface.ns, "app.core");
    assert_eq!(interface.name, "IRange");
    assert_eq!(
        interface.methods,
        vec![("range".to_string(), 2), ("size".to_string(), 0)]
    );
    assert_eq!(
        interface.protocol_form(form.span).node.to_string(),
        "(defprotocol IRange (__cljn-iface-IRange-range [this p0 p1]) \
         (__cljn-iface-IRange-size [this]))"
    );
    assert_eq!(
        interface.method_name("range"),
        Name::qualified("app.core", "__cljn-iface-IRange-range")
    );
}

#[test]
fn other_forms_and_malformed_signatures_are_not_interfaces() {
    assert!(parse(&read_one("(defprotocol P (m [this]))"), "user").is_none());
    assert!(parse(&read_one("(definterface I (m))"), "user").is_none());
    assert!(parse(&read_one("(definterface I (a/m []))"), "user").is_none());
    assert!(parse(&read_one("(definterface \"I\")"), "user").is_none());
    assert!(parse(&read_one("(clojure.core/definterface I)"), "user").is_some());
    assert!(parse(&read_one("(other/definterface I)"), "user").is_none());
}

#[test]
fn interface_sections_name_their_methods_by_the_protocol_functions() {
    let table = interfaces("(definterface I (m [a]))");
    let Form::List(items) =
        read_one("(deftype T [x] I (m [_ a] a) (other [_] 1) P (m [_ a] 2) Object (m [_ a] 3))")
            .node
    else {
        unreachable!("a list");
    };
    let renamed: Vec<String> = table
        .rename_sections(&items[3..])
        .iter()
        .map(|form| form.node.to_string())
        .collect();
    assert_eq!(
        renamed,
        [
            "I",
            "(__cljn-iface-I-m [_ a] a)",
            "(other [_] 1)",
            "P",
            "(m [_ a] 2)",
            "Object",
            "(m [_ a] 3)"
        ]
    );
    let qualified = read_one("app.core.I");
    assert_eq!(table.named(&qualified).map(|i| i.name.as_str()), Some("I"));
}

#[test]
fn a_method_call_needs_one_interface_with_its_arity() {
    let table = interfaces("(definterface I (m [a]) (n [])) (definterface J (n []))");
    assert_eq!(
        table.method_call("m", 1),
        Some(Name::qualified("app.core", "__cljn-iface-I-m"))
    );
    assert_eq!(table.method_call("m", 2), None, "another arity");
    assert_eq!(table.method_call("n", 0), None, "two interfaces declare n");
    assert_eq!(table.method_call("absent", 0), None);
    assert!(!table.is_empty());
    assert!(Interfaces::default().is_empty());
}

#[test]
fn a_hinted_receiver_selects_its_interface() {
    let table = interfaces("(definterface I (n [])) (definterface J (n []))");
    let hinted = |source: &str| table.hinted_call("n", &read_one(source), 0);
    assert_eq!(
        hinted("^J x"),
        Some(Name::qualified("app.core", "__cljn-iface-J-n"))
    );
    assert_eq!(
        hinted("^app.core.I x"),
        Some(Name::qualified("app.core", "__cljn-iface-I-n"))
    );
    assert_eq!(hinted("^{:tag I} x"), hinted("^I x"));
    assert_eq!(hinted("x"), None);
    assert_eq!(hinted("^String x"), None);
    assert_eq!(table.hinted_call("n", &read_one("^I x"), 1), None);
}
