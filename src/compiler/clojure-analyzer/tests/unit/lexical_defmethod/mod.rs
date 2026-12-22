//! Unit tests for lexical_defmethod.rs.

/// The `code message` lines of analyzing program `source`, empty when it
/// analyzes. The compiled core is not loaded, so `source` avoids core calls.
fn diagnostics(source: &str) -> Vec<String> {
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

/// A program whose namespace `lib.rep` declares the multimethod `report`.
const LIBRARY: &str = "(ns lib.rep) (defmulti report :type) \
                       (ns user (:require [lib.rep :as r])) ";

#[test]
fn defmethod_accepts_a_multimethod_qualified_by_alias_or_namespace() {
    for method in [
        "(defmethod r/report :x [m] m)",
        "(defmethod lib.rep/report :y [m] m)",
        "(defmethod report :z [m] m)",
    ] {
        let source = format!("{LIBRARY}{method}");
        assert_eq!(diagnostics(&source), Vec::<String>::new(), "{method}");
    }
}

#[test]
fn defmethod_rejects_a_qualified_name_that_is_no_multimethod() {
    let source = format!("{LIBRARY}(defmethod r/missing :x [m] m)");
    assert_eq!(
        diagnostics(&source),
        vec!["E0100 defmethod para multimethod desconhecido: r/missing"]
    );
}
