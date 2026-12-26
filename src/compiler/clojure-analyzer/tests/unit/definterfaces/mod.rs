//! Unit tests for definterfaces.rs.

use super::*;

/// The text of each form of `source` after [`rewrite`] with emulated JDK
/// classes.
fn rewritten(source: &str) -> Vec<String> {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    rewrite(&forms, JdkEmulation::Enabled)
        .iter()
        .map(|form| form.node.to_string())
        .collect()
}

#[test]
fn an_interface_becomes_a_protocol_of_hidden_methods() {
    let forms = rewritten(
        "(ns app.core) (definterface I (update [k f]) (size []))\n\
         (deftype T [m] I (update [_ k f] m) (size [_] 0) P (update [_ k f] 1))\n\
         (extend-type String I (size [s] 1))",
    );
    assert_eq!(
        forms[1],
        "(defprotocol I (__cljn-iface-I-update [this p0 p1]) (__cljn-iface-I-size [this]))"
    );
    assert_eq!(
        forms[2],
        "(deftype T [m] I (__cljn-iface-I-update [_ k f] m) (__cljn-iface-I-size [_] 0) \
         P (update [_ k f] 1))"
    );
    assert_eq!(
        forms[3],
        "(extend-type String I (__cljn-iface-I-size [s] 1))"
    );
}

#[test]
fn reify_sections_of_an_interface_are_renamed() {
    let forms = rewritten(
        "(ns app.core) (definterface I (size []))\n\
         (defn f [n] (reify I (size [_] n) P (size [_] 1)))",
    );
    assert_eq!(
        forms[2],
        "(defn f [n] (reify I (__cljn-iface-I-size [_] n) P (size [_] 1)))"
    );
}

#[test]
fn method_calls_name_the_interface_function() {
    let forms = rewritten(
        "(ns app.core) (definterface I (readChar []) (toString []))\n\
         (definterface J (readChar []))\n\
         (defn f [r] [(.readChar ^J r) (.readChar r) (.toString r) (.toString ^I r)])\n\
         (defn g [r] (update (quote (.readChar ^I r)) (.-readChar r) (.readChar r 1)))",
    );
    assert_eq!(
        forms[3],
        "(defn f [r] [(app.core/__cljn-iface-J-readChar ^J r) (.readChar r) (.toString r) \
         (app.core/__cljn-iface-I-toString ^I r)])",
        "a hint selects the interface; an ambiguous or host method stays"
    );
    assert_eq!(
        forms[4], "(defn g [r] (update (quote (.readChar ^I r)) (.-readChar r) (.readChar r 1)))",
        "quoted data, field reads and other arities stay"
    );
}

#[test]
fn a_program_without_interfaces_is_unchanged() {
    let source = "(ns app.core) (defn f [r] (.readChar r)) (quote (definterface))";
    let forms = rewritten(source);
    assert_eq!(forms.len(), 3);
    assert_eq!(forms[1], "(defn f [r] (.readChar r))");
}

#[test]
fn a_declared_marker_interface_has_a_qualified_instance_test() {
    let forms = rewritten("(ns app.core) (definterface Marker) (instance? Marker x)");
    assert_eq!(forms[2], "(instance? app.core.Marker x)");
}
