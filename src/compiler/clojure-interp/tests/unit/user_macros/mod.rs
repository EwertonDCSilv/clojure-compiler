//! Unit tests for user_macros.rs: `defmacro` evaluated by the interpreter
//! (#1234).

/// The printed value of `source`, evaluated in a fresh interpreter.
fn printed(source: &str) -> Result<String, String> {
    let mut interp = crate::test_support::with_core().expect("core");
    let value = interp.eval_file("t.clj", source).map_err(|e| e.msg)?;
    Ok(clojure_value::pr_str(&value))
}

#[test]
fn a_defined_macro_expands_its_calls_and_returns_its_var() {
    let source = "(def v (defmacro unless [c & body] `(if ~c nil (do ~@body))))
                  [v (unless false :ok) (unless true :no)]";
    assert_eq!(printed(source).unwrap(), "[#'user/unless :ok nil]");
}

#[test]
fn a_macro_receives_its_form_and_takes_several_arities() {
    let source =
        "(defmacro m ([] (list 'quote (count &form))) ([a] (list 'quote [a (first &form)])))
                  [(m) (m x)]";
    assert_eq!(printed(source).unwrap(), "[1 [x m]]");
}

#[test]
fn a_local_of_the_same_name_shadows_the_macro() {
    let source = "(defmacro twice [x] `(* 2 ~x))
                  [(twice 3) (let [twice (fn [a] (+ a 1))] (twice 3))]";
    assert_eq!(printed(source).unwrap(), "[6 4]");
}

#[test]
fn a_macro_can_define_a_macro() {
    let source = "(defmacro deftwin [n v] `(defmacro ~n [] ~v))
                  (deftwin seven 7)
                  (seven)";
    assert_eq!(printed(source).unwrap(), "7");
}

#[test]
fn a_qualified_call_expands_and_macroexpand_sees_the_macro() {
    let source = "(defmacro inc2 [x] `(+ ~x 2))
                  [(user/inc2 1) (macroexpand-1 '(inc2 5))]";
    assert_eq!(printed(source).unwrap(), "[3 (clojure.core/+ 5 2)]");
}

#[test]
fn a_malformed_definition_is_an_error() {
    let error = printed("(defmacro 1 [x] x)").unwrap_err();
    assert!(error.contains("defmacro malformado"), "{error}");
}

#[test]
fn the_environment_maps_the_visible_locals_or_is_nil_at_top_level() {
    let source = "(defmacro locals [] `(sort ~(vec (map str (keys &env)))))
                  (defmacro top [] (nil? &env))
                  [(top) (let [a 1 b 2] (let [a 3] (locals)))]";
    assert_eq!(printed(source).unwrap(), "[true (\"a\" \"b\")]");
}

#[test]
fn an_excluded_core_name_is_the_namespace_definition() {
    let source = "(ns t (:refer-clojure :exclude (update extend)))
                  (defmacro update [x] `(inc ~x))
                  (defn extend [x] [:extended x])
                  [(update 41) (extend 1) (clojure.core/update {:a 1} :a inc)]";
    assert_eq!(printed(source).unwrap(), "[42 [:extended 1] {:a 2}]");
}

#[test]
fn a_special_form_wins_over_a_macro_of_its_name_unless_qualified() {
    let source = "(ns sf (:refer-clojure :exclude [def]))
                  (defmacro def [k v] [:macro k v])
                  (defmacro if [& xs] [:macro-if (count xs)])
                  (def after 3)
                  [after (sf/def :k 1) (if true :a :b) (sf/if 1 2)]";
    assert_eq!(
        printed(source).unwrap(),
        "[3 [:macro :k 1] :a [:macro-if 2]]"
    );
}

#[test]
fn macroexpand_of_data_sees_the_namespace_macros_but_core_code_does_not() {
    // `macroexpand-1` is core code, yet it expands `twice` of the current
    // namespace; the core's own `and` is not this namespace's `and` (#1255).
    let source = "(ns a.b (:refer-clojure :exclude [and]))
                  (defmacro twice [x] (list '+ x x))
                  (defmacro and [& xs] :mine)
                  [(macroexpand-1 '(twice 1)) (macroexpand-1 '(and 1 2))
                   (clojure.core/and 1 2) (every? odd? [1 3])]";
    assert_eq!(printed(source).unwrap(), "[(+ 1 1) :mine 2 true]");
}

#[test]
fn a_namespace_that_excludes_fn_still_defines_macros_functions_and_methods() {
    // The generated functions name `clojure.core/fn` (#1296).
    let source = "(ns a.b (:refer-clojure :exclude [fn]))
                  (defmacro one [] 1)
                  (defn f [] (one))
                  (defmulti g identity) (defmethod g 1 [_] :one)
                  (defprotocol P (p [x])) (extend-protocol P Long (p [x] :long))
                  [(f) (g 1) (p 2)]";
    assert_eq!(printed(source).unwrap(), "[1 :one :long]");
}

#[test]
fn a_macro_of_another_namespace_does_not_capture_a_core_macro() {
    let source = "(ns lib.shadow (:refer-clojure :exclude [extend when]))
                  (defmacro extend [& _] :shadowed)
                  (defmacro when [& _] :shadowed)
                  [(extend) (when)]
                  (ns app.main)
                  (defprotocol P (f [x]))
                  (extend String P {:f (fn [x] :core)})
                  [(f \"a\") (when true :core) (lib.shadow/extend)]";
    assert_eq!(printed(source).unwrap(), "[:core :core :shadowed]");
}

#[test]
fn another_namespace_macro_named_fn_does_not_capture_the_core_fn() {
    // schema.core excludes `fn` and defines its own `s/fn` (#1349).
    let source = "(ns a (:refer-clojure :exclude [fn])) (defmacro fn [& _] :captured)
                  (ns b) [(fn? (fn [x] x)) (macroexpand-1 '(fn [x] x))]";
    assert_eq!(printed(source).unwrap(), "[true (fn* ([x] x))]");
}
