//! Unit tests for data_readers/runner.rs.

use super::*;
use clojure_span::Spanned;

/// The forms of `text`, read as source `src`.
fn read(src: u32, text: &str) -> Vec<SForm> {
    clojure_reader::read_all(src, text).expect("reader")
}

/// Calls the data reader of `#app/tag` on `value`, with the namespace forms
/// `readers` loaded, and returns the printed result or the error code.
fn call(readers: &str, value: &str) -> Result<String, String> {
    let mut registry = Registry::default();
    registry
        .add_file(9, "{app/tag app.readers/read-tag}")
        .unwrap();
    let session = BuildSession::default();
    let mut runner = Runner::new(&registry, &session);
    runner.set_loaded(&read(0, readers));
    let value = read(1, value).remove(0);
    let span = value.span;
    runner
        .read_tag(&Name::qualified("app", "tag"), value, span)
        .expect("registered tag")
        .map(|form| form.node.to_string())
        .map_err(|error| error.code.to_string())
}

#[test]
fn calls_the_var_in_its_namespace_with_its_helpers() {
    let readers = "(ns app.readers) (defn- twice [x] [x x]) (defn read-tag [v] (twice v))";
    assert_eq!(call(readers, "(+ 1 2)"), Ok("[(+ 1 2) (+ 1 2)]".into()));
}

#[test]
fn missing_namespaces_vars_failures_and_nil_are_e0137() {
    assert_eq!(
        call("(ns other.ns) (defn read-tag [v] v)", "1"),
        Err("E0047".into())
    );
    assert_eq!(
        call("(ns app.readers) (defn other [v] v)", "1"),
        Err("E0047".into())
    );
    assert_eq!(
        call(
            "(ns app.readers) (defn read-tag [v] (throw (ex-info \"x\" {})))",
            "1"
        ),
        Err("E0047".into())
    );
    assert_eq!(
        call("(ns app.readers) (defn read-tag [v] nil)", "1"),
        Err("E0047".into())
    );
    assert_eq!(
        call("(ns app.readers) (defn read-tag [v] (fn [] v))", "1"),
        Err("E0047".into())
    );
}

#[test]
fn groups_forms_by_declared_namespace_per_source() {
    let mut forms = read(0, "1 (ns a) 2 (ns b) 3");
    forms.extend(read(1, "4 (ns a) 5"));
    let groups = namespace_forms(&forms);
    let printed = |ns: &str| -> Vec<String> {
        groups[ns]
            .iter()
            .map(|form| form.node.to_string())
            .collect()
    };
    assert_eq!(printed("user"), ["1", "4"]);
    assert_eq!(printed("a"), ["(ns a)", "2", "(ns a)", "5"]);
    assert_eq!(printed("b"), ["(ns b)", "3"]);
}

#[test]
fn only_namespace_and_definition_forms_are_interpreted() {
    let symbol = |text: &str| read(0, text).remove(0);
    for text in ["(ns a)", "(def x 1)", "(defn f [] 1)", "(defn- g [] 1)"] {
        assert!(is_definition(&symbol(text)), "{text}");
    }
    for text in ["(prn 1)", "(clojure.core/def x 1)", "[def x]", "def"] {
        assert!(!is_definition(&symbol(text)), "{text}");
    }
    let _ = Spanned::new(Form::Nil, symbol("1").span);
}
