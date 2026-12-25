//! Unit tests for multi_queries.rs.

/// The debug text of the analyzed program `source`, or its diagnostics. The
/// compiled core is not loaded, so `source` avoids core calls.
fn analyzed(source: &str) -> Result<String, Vec<String>> {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    crate::analyze(&forms)
        .map(|program| format!("{program:?}"))
        .map_err(|diagnostics| {
            diagnostics
                .items
                .iter()
                .map(|d| format!("{} {}", d.code, d.message))
                .collect()
        })
}

/// A program whose namespace `lib.rep` declares the multimethod `report`.
const LIBRARY: &str = "(ns lib.rep) (defmulti report :type) \
                       (ns user (:require [lib.rep :as r :refer [report]])) ";

#[test]
fn get_method_of_a_named_multimethod_is_a_runtime_lookup() {
    for call in [
        "(get-method r/report :x)",
        "(get-method lib.rep/report :x)",
        "(get-method report :x)",
    ] {
        let text = analyzed(&format!("{LIBRARY}{call}")).expect(call);
        assert!(text.contains("Query(MultiMethod)"), "{call}: {text}");
    }
}

#[test]
fn get_method_of_another_value_stays_an_unresolved_call() {
    let errors = analyzed(&format!("{LIBRARY}(let [m report] (get-method m :x))"))
        .expect_err("a local is no static multimethod");
    assert_eq!(errors, vec!["E0101 função não resolvida: get-method"]);
}

#[test]
fn multi_fn_instance_is_true_only_for_a_named_multimethod() {
    let named = analyzed(&format!(
        "{LIBRARY}(def answer (instance? clojure.lang.MultiFn r/report))"
    ))
    .expect("named");
    assert!(named.contains("Bool(true)"), "{named}");
    let other = analyzed(&format!(
        "{LIBRARY}(def answer (let [m report] (instance? clojure.lang.MultiFn m)))"
    ))
    .expect("local");
    assert!(other.contains("Bool(false)"), "{other}");
    assert!(!other.contains("Bool(true)"), "{other}");
}

#[test]
fn prefer_method_of_a_named_multimethod_registers_with_the_core() {
    // Without the compiled core, the registration names the core function (#1272).
    let errors = analyzed(&format!("{LIBRARY}(prefer-method r/report :a :b)"))
        .expect_err("the compiled core is not loaded");
    assert!(
        errors.iter().any(|e| e.contains("__cljn-multi-prefer!")),
        "{errors:?}"
    );
    let errors = analyzed(&format!(
        "{LIBRARY}(let [m report] (prefer-method m :a :b))"
    ))
    .expect_err("a local is no static multimethod");
    assert_eq!(errors, vec!["E0101 função não resolvida: prefer-method"]);
}

#[test]
fn a_defmulti_records_its_function_after_its_dispatch_function() {
    // The record is a runtime primitive, so no compiled core is needed (#1347).
    let text = analyzed("(defmulti area :shape) (defmulti tree :kind)").expect("analyzes");
    assert_eq!(text.matches("Query(MultiRecord)").count(), 2, "{text}");
    let form = clojure_reader::read_all(0, "(defmulti tree :kind :hierarchy #'h)")
        .expect("reader")
        .remove(0);
    let forms = super::registrations(&form, 3);
    assert_eq!(forms.len(), 2, "the record, then the hierarchy");
}
