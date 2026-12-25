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
                       (ns user (:require [lib.rep :as r :refer [report]])) ";

#[test]
fn defmethod_accepts_a_multimethod_referred_or_qualified_by_alias_or_namespace() {
    for method in [
        "(defmethod r/report :x [m] m)",
        "(defmethod lib.rep/report :y [m] m)",
        "(defmethod report :z [m] m)",
        "(let [k :w] (defmethod report k [m] m))",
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

#[test]
fn namespaces_may_define_multimethods_of_the_same_name() {
    let source = "(ns a) (defmulti f :k) (defmethod f :x [_] :a) \
                  (ns b) (defmulti f :k) (defmethod f :x [_] :b) \
                  (ns user (:require [a] [b])) (defmethod a/f :y [_] :ay)";
    assert_eq!(diagnostics(source), Vec::<String>::new());
}

#[test]
fn defmethod_does_not_reach_an_unreferred_multimethod_of_another_namespace() {
    let source = "(ns lib.rep) (defmulti report :type) (ns user) \
                  (defmethod report :x [m] m)";
    assert_eq!(
        diagnostics(source),
        vec!["E0100 defmethod para multimethod desconhecido: report"]
    );
}

#[test]
fn defmethod_accepts_destructured_variadic_and_multi_arity_parameters() {
    for method in [
        "(defmethod report :a [[_ & text]] text)",
        "(defmethod report :b [[a :as all]] all)",
        "(defmethod report :c [& more] more)",
        "(defmethod report :d ([v] v) ([v w] w))",
        "(let [k :e] (defmethod report k [[_ v]] v))",
        "(let [k :f] (defmethod report k [m & more] more))",
    ] {
        let source = format!("{LIBRARY}{method}");
        assert_eq!(diagnostics(&source), Vec::<String>::new(), "{method}");
    }
}

#[test]
fn defmethod_still_reports_an_invalid_parameter_pattern() {
    let source = format!("{LIBRARY}(defmethod report :a [[x 1]] x)");
    let found = diagnostics(&source);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("E0110"), "{found:?}");
}
