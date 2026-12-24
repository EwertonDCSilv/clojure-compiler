//! The `defmacro` grammar shared by the CLI and the bootstrap interpreter.

use super::{macro_arity, parse_defmacro};
use clojure_syntax::SForm;

/// Reads `text` as one form.
fn form(text: &str) -> SForm {
    let mut forms = clojure_reader::read_all(0, text).unwrap();
    forms.remove(0)
}

#[test]
fn a_definition_reports_its_name_privacy_and_arities() {
    let single = form("(defmacro ^:private m \"doc\" {:added 1} [x] x)");
    let parsed = parse_defmacro(&single).unwrap();
    assert_eq!((parsed.name.as_str(), parsed.private), ("m", true));
    assert_eq!(parsed.methods.len(), 1);
    let multi = form("(defmacro m {:private true} ([] 1) ([x] x))");
    let parsed = parse_defmacro(&multi).unwrap();
    assert!(parsed.private);
    assert_eq!(parsed.methods.len(), 2);
}

#[test]
fn malformed_definitions_are_e0133() {
    for text in ["(defmacro)", "(defmacro a/b [x] x)", "(defmacro m 1)"] {
        let code = parse_defmacro(&form(text)).err().map(|error| error.code);
        assert_eq!(code, Some("E0133"), "{text}");
    }
}

#[test]
fn an_arity_receives_form_and_env_before_its_parameters() {
    let definition = form("(defmacro m [a & more] (list a more))");
    let parsed = parse_defmacro(&definition).unwrap();
    let (params, body) = parsed.methods[0];
    let arity = macro_arity(params, body.to_vec(), &definition);
    assert_eq!(
        arity.node.to_string(),
        "([&form &env a & more] (list a more))"
    );
}
