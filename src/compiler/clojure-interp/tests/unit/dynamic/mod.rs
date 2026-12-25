//! Unit tests for dynamic.rs: thread bindings of Vars (#1195).

/// The printed value of `source`, evaluated in a fresh interpreter.
fn printed(source: &str) -> Result<String, String> {
    let mut interp = crate::test_support::with_core().expect("core");
    interp
        .eval_file("t.clj", source)
        .map(|value| clojure_value::pr_str(&value))
        .map_err(|error| error.msg)
}

#[test]
fn binding_is_seen_through_the_var_and_restored_after_the_body() {
    let source = "(ns demo) (def ^:dynamic *d* 1) (defn f [] [*d* @#'*d*])
                  [(binding [*d* 2] (f)) (f) (thread-bound? #'*d*)]";
    assert_eq!(printed(source).unwrap(), "[[2 2] [1 1] false]");
}

#[test]
fn binding_is_restored_when_the_body_throws() {
    let source = "(ns demo) (def ^:dynamic *d* 1)
                  (try (binding [*d* 2] (throw (ex-info \"x\" {}))) (catch Exception _ nil))
                  [*d* (thread-bound? #'*d*)]";
    assert_eq!(printed(source).unwrap(), "[1 false]");
}

#[test]
fn a_non_dynamic_var_cannot_be_bound() {
    let source = "(ns demo) (def plain 1)
                  (try (with-bindings {#'plain 2} plain)
                    (catch IllegalStateException e (.getMessage e)))";
    assert_eq!(
        printed(source).unwrap(),
        "\"Can't dynamically bind non-dynamic var: demo/plain\""
    );
}

#[test]
fn with_bindings_call_passes_the_arguments_inside_the_frame() {
    let source = "(ns demo) (def ^:dynamic *d* 1) [(with-bindings* {#'*d* 5} + 1 2) (with-bindings* {#'*d* 5} (fn [] *d*))]";
    assert_eq!(printed(source).unwrap(), "[3 5]");
}

#[test]
fn set_changes_only_the_innermost_binding() {
    let source = "(ns demo) (def ^:dynamic *d* 1)
                  (binding [*d* 2] (binding [*d* 3] (set! *d* 4)) [*d* (set! *d* 5) *d*])";
    assert_eq!(printed(source).unwrap(), "[2 5 5]");
}

#[test]
fn set_without_a_binding_throws_illegal_state() {
    let source = "(ns demo) (def ^:dynamic *d* 1)
                  [(try (set! *d* 2) (catch IllegalStateException e (.getMessage e))) *d*]";
    assert_eq!(
        printed(source).unwrap(),
        "[\"Can't change/establish root binding of: *d* with set\" 1]"
    );
}

#[test]
fn push_and_pop_thread_bindings_pair_up() {
    let source = "(ns demo) (def ^:dynamic *d* 1)
                  (push-thread-bindings {#'*d* 9})
                  (def seen *d*)
                  (pop-thread-bindings)
                  [seen *d* (try (pop-thread-bindings) (catch IllegalStateException e (.getMessage e)))]";
    assert_eq!(
        printed(source).unwrap(),
        "[9 1 \"Pop without matching push\"]"
    );
}

#[test]
fn with_local_vars_binds_anonymous_vars() {
    let source =
        "(with-local-vars [x 1 y 2] (var-set x (+ @x @y)) [@x (var-get y) (var? x) (pr-str x)])";
    assert_eq!(
        printed(source).unwrap(),
        "[3 2 true \"#<Var: --unnamed-->\"]"
    );
}

#[test]
fn a_local_var_is_unbound_after_its_form() {
    let source = "(def v (with-local-vars [v 1] v)) [(bound? v) (thread-bound? v)]";
    assert_eq!(printed(source).unwrap(), "[false false]");
}

#[test]
fn def_without_init_leaves_the_var_unbound_and_keeps_a_root() {
    let source = "(ns demo) (def ^:dynamic *a*) (def b (bound? #'*a*))
                  (def ^:dynamic *a* :root) (def ^:dynamic *a*)
                  [b (bound? #'*a*) *a* (binding [*a* nil] (bound? #'*a*))]";
    assert_eq!(printed(source).unwrap(), "[false true :root true]");
}

#[test]
fn binding_an_unknown_symbol_fails() {
    let error = printed("(binding [nope 1] nope)").unwrap_err();
    assert!(
        error.contains("binding: var não encontrada: nope"),
        "{error}"
    );
}

#[test]
fn binding_an_unbound_var_makes_its_symbol_evaluate() {
    let source = "(def ^:dynamic *u*) [(binding [*u* 7] *u*) (bound? #'*u*)]";
    assert_eq!(printed(source).unwrap(), "[7 false]");
}

#[test]
fn a_function_binds_and_sets_the_vars_of_its_own_namespace() {
    // `binding`, `set!` and `var` resolve where the function was defined,
    // not in the namespace current when it runs (#1257).
    let source = "(ns c.d) (def ^:dynamic *line* nil) (def ^:dynamic *col*)
                  (defn at [] *line*)
                  (defn f [] (binding [*line* 7 *col* 3] (set! *col* 4) [(at) *col* (str (var *line*))]))
                  (ns u) (c.d/f)";
    assert_eq!(printed(source).unwrap(), "[7 4 \"#'c.d/*line*\"]");
}

#[test]
fn a_function_still_binds_a_var_it_refers() {
    let source = "(ns c.d) (def ^:dynamic *x* 1)
                  (ns e.f (:require [c.d :refer [*x*]])) (defn g [] (binding [*x* 5] *x*))
                  (ns u) (e.f/g)";
    assert_eq!(printed(source).unwrap(), "5");
}
