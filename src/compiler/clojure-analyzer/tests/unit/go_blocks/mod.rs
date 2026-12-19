//! Unit tests for go_blocks.rs.

use super::*;

const NS: &str = "(ns app (:require [clojure.core.async :as a :refer [go <!]]))";

/// Rewrites the forms of `source` after [`NS`], rendering the last one.
fn rewritten(source: &str) -> Result<String, Diagnostic> {
    let forms = clojure_reader::read_all(0, &format!("{NS} {source}")).expect("reader");
    let out = rewrite_program(&forms)?;
    Ok(out.last().expect("a form").node.to_string())
}

#[test]
fn names_follow_the_namespace_alias_refer_and_full_name() {
    let forms = clojure_reader::read_all(0, NS).expect("reader");
    let names = AsyncNames::of_ns_form(&forms[0]);
    let sym = |text: &str| match clojure_reader::read_all(0, text).expect("reader")[0]
        .node
        .clone()
    {
        Form::Symbol(name) => name,
        other => panic!("not a symbol: {other:?}"),
    };
    assert!(names.names(&sym("go"), "go"));
    assert!(names.names(&sym("a/>!"), ">!"));
    assert!(names.names(&sym("clojure.core.async/<!"), "<!"));
    assert!(!names.names(&sym(">!"), ">!"), ">! is not referred");
    assert!(!names.names(&sym("other/go"), "go"));
    assert!(!AsyncNames::default().names(&sym("go"), "go"));
}

#[test]
fn a_pure_go_body_calls_its_continuation_once() {
    assert_eq!(
        rewritten("(go (+ 1 2))").unwrap(),
        "(clojure.core.async/__go (fn* [__cljn_go_k_1] (__cljn_go_k_1 (+ 1 2))))"
    );
}

#[test]
fn a_take_continues_with_the_rest_of_the_call() {
    assert_eq!(
        rewritten("(go (assoc ctx :response (<! ch)))").unwrap(),
        "(clojure.core.async/__go (fn* [__cljn_go_k_1] \
         (let* [__cljn_go_k_3 (fn* [__cljn_go_v_2] (__cljn_go_k_1 (assoc ctx :response __cljn_go_v_2)))] \
         (clojure.core.async/__take ch __cljn_go_k_3))))"
    );
}

#[test]
fn an_operand_before_a_park_is_bound_first_to_keep_its_order() {
    let out = rewritten("(go (f (g) (<! ch)))").unwrap();
    let bound = out.find("(let* [__cljn_go_v_2 (g)]").expect(&out);
    let take = out.find("clojure.core.async/__take").expect(&out);
    assert!(bound < take, "{out}");
}

#[test]
fn a_parking_loop_recurs_through_bounce() {
    let out = rewritten("(go (loop [n 0] (if (<! ch) (recur (inc n)) n)))").unwrap();
    assert!(out.contains("clojure.core.async/__bounce"), "{out}");
    assert!(!out.contains("(recur"), "{out}");
}

#[test]
fn a_loop_without_parks_is_kept() {
    let out = rewritten("(go (loop [n 0] (if (< n 3) (recur (inc n)) n)))").unwrap();
    assert!(out.contains("(loop [n 0]"), "{out}");
    assert!(!out.contains("__bounce"), "{out}");
}

#[test]
fn nested_blocks_are_rewritten_first_and_quoted_data_is_kept() {
    let out = rewritten("(go [(quote (<! x)) (<! (go 1))])").unwrap();
    assert_eq!(out.matches("clojure.core.async/__go").count(), 2, "{out}");
    assert!(out.contains("(quote (<! x))"), "{out}");
}

#[test]
fn unreferred_names_and_other_namespaces_are_not_rewritten() {
    let out = rewritten("(other/go (<! ch))").unwrap();
    assert_eq!(out, "(other/go (<! ch))");
}

#[test]
fn a_park_in_an_opaque_form_is_rejected_at_that_form() {
    let source = "(go (try (<! ch) (catch Exception e e)))";
    let err = rewritten(source).unwrap_err();
    assert_eq!(err.code, "E0100");
    let start = NS.len() + 1 + source.find("(try").unwrap();
    assert_eq!(err.span.map(|span| span.start as usize), Some(start));
    assert!(err.message.contains("dentro de try"), "{}", err.message);
}

#[test]
fn a_park_in_function_position_or_destructuring_is_rejected() {
    let err = rewritten("(go ((<! ch) 1))").unwrap_err();
    assert!(err.message.contains("posição de função"), "{}", err.message);
    let err = rewritten("(go (let [[x] (<! ch)] x))").unwrap_err();
    assert!(err.message.contains("padrão"), "{}", err.message);
}

#[test]
fn a_core_qualified_let_parks_like_let() {
    // Core-macro expansions such as `when-let` write `clojure.core/let` (#983).
    assert_eq!(
        rewritten("(go (clojure.core/let [v (<! c)] v))").unwrap(),
        rewritten("(go (let [v (<! c)] v))").unwrap()
    );
    let opaque = rewritten("(go (clojure.core/fn [] (<! c)))").unwrap_err();
    assert!(
        opaque.message.contains("dentro de fn"),
        "{}",
        opaque.message
    );
}
