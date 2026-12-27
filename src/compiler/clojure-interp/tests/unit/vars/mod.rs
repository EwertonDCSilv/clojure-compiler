//! Unit tests for vars.rs: first-class Vars and namespace objects (#1194).

/// The printed value of `source`, evaluated in a fresh interpreter.
fn printed(source: &str) -> Result<String, String> {
    let mut interp = crate::test_support::with_core().expect("core");
    let value = interp
        .eval_file("t.clj", source)
        .map_err(|error| error.msg)?;
    let value = interp.realize_value(&value).map_err(|error| error.msg)?;
    Ok(clojure_value::pr_str(&value))
}

#[test]
fn a_var_prints_qualified_and_derefs_to_its_root() {
    let source = "(ns demo) (def x 1) [#'x (var x) (var-get #'x) @#'x (var? #'x) (var? x)]";
    assert_eq!(
        printed(source).unwrap(),
        "[#'demo/x #'demo/x 1 1 true false]"
    );
}

#[test]
fn def_returns_the_var_and_a_var_is_identical_to_itself() {
    let source = "(ns demo) (def v (def x 1)) [v (identical? v #'x) (= #'x (resolve 'x))]";
    assert_eq!(printed(source).unwrap(), "[#'demo/x true true]");
}

#[test]
fn calling_a_var_calls_its_root_and_redefinition_updates_it() {
    let source = "(ns demo) (defn f [x] (inc x)) (def g #'f) (defn f [x] (dec x)) [(#'f 1) (g 1)]";
    assert_eq!(printed(source).unwrap(), "[0 0]");
}

#[test]
fn alter_var_root_applies_the_function_to_the_root() {
    let source = "(ns demo) (def z 1) (alter-var-root #'z + 10) [z @#'z]";
    assert_eq!(printed(source).unwrap(), "[11 11]");
}

#[test]
fn var_metadata_names_the_var_and_its_namespace() {
    let source = "(ns demo) (def ^:dynamic *d* 1) (defn f \"doc\" [x] x) \
                  (let [m (meta #'*d*)] \
                    [(:name m) (str (:ns m)) (:dynamic m) (:doc (meta #'f)) \
                     (identical? (:ns m) (the-ns 'demo)) \
                     (instance? clojure.lang.Namespace (:ns m)) \
                     (instance? clojure.lang.Var #'f)])";
    assert_eq!(
        printed(source).unwrap(),
        "[*d* \"demo\" true \"doc\" true true true]"
    );
}

#[test]
fn resolve_follows_the_current_namespace_then_the_core() {
    let source = "(ns demo (:require [clojure.string :refer [join]])) (defn helper [] 1) \
                  [(resolve 'helper) (resolve 'demo/helper) (resolve 'map) (resolve 'join) \
                   (resolve 'nope) ((resolve 'helper)) (ns-resolve 'demo 'helper) \
                   (ns-resolve 'other 'helper)]";
    assert_eq!(
        printed(source).unwrap(),
        "[#'demo/helper #'demo/helper #'clojure.core/map #'clojure.string/join nil 1 \
         #'demo/helper nil]"
    );
}

#[test]
fn find_ns_returns_known_namespaces_only() {
    let source = "(ns demo) (def x 1) \
                  [(str (find-ns 'demo)) (find-ns 'no.such) (str (the-ns 'clojure.core)) \
                   (identical? (find-ns 'demo) (find-ns 'demo))]";
    assert_eq!(
        printed(source).unwrap(),
        "[\"demo\" nil \"clojure.core\" true]"
    );
    assert!(printed("(the-ns 'no.such)")
        .unwrap_err()
        .contains("No namespace: no.such found"));
}

#[test]
fn var_of_an_unknown_name_is_an_error() {
    assert!(printed("(var nope)").unwrap_err().contains("nope"));
}

#[test]
fn refer_clojure_excludes_and_renames_core_vars() {
    let source = "(ns demo (:refer-clojure :exclude [filter] :rename {remove core-remove})) \
                  [(resolve 'filter) (resolve 'core-remove) (resolve 'remove) \
                   (core-remove odd? [1 2 3])]";
    assert_eq!(
        printed(source).unwrap(),
        "[nil #'clojure.core/remove nil (2)]"
    );
}

#[test]
fn bound_is_true_only_when_every_var_has_a_root() {
    let mut interp = crate::test_support::with_core().expect("core");
    let names: std::collections::HashSet<String> = ["only-compiled".to_string()].into();
    interp.declare_compiled_core(names);
    let value = interp
        .eval_file(
            "t.clj",
            "(def x 1) [(bound? #'x) (bound? #'x (resolve 'only-compiled)) (bound?)]",
        )
        .unwrap();
    assert_eq!(clojure_value::pr_str(&value), "[true false true]");
}

#[test]
fn var_methods_read_the_root_and_the_bindings() {
    let source = "(ns demo) (def v 1) (declare u) (def ^:dynamic d 2)
                  [(.isBound #'v) (.isBound #'u) (.hasRoot #'v) (.hasRoot #'u)
                   (.getRawRoot #'v) (binding [d 3] [(.getRawRoot #'d) (.isBound #'d)])]";
    assert_eq!(
        printed(source).unwrap(),
        "[true false true false 1 [2 true]]"
    );
}

#[test]
fn var_methods_reject_other_receivers_and_an_absent_root() {
    assert!(printed("(declare u) (.getRawRoot #'u)")
        .unwrap_err()
        .contains("não tem raiz"));
    assert!(printed("(.hasRoot 1)")
        .unwrap_err()
        .contains("requer uma var"));
}

#[test]
fn a_core_macro_resolves_to_its_var_marked_as_a_macro() {
    let source = "(ns demo) [(= #'and (var and) (resolve 'and) (resolve 'clojure.core/and))
                  (:macro (meta #'when)) (:macro (meta #'let)) (:macro (meta #'defn))
                  (str #'cond) (resolve 'if) (:macro (meta #'inc))]";
    assert_eq!(
        printed(source).unwrap(),
        "[true true true true \"#'clojure.core/cond\" nil nil]"
    );
}

#[test]
fn an_excluded_core_macro_does_not_resolve() {
    let source = "(ns demo (:refer-clojure :exclude [when])) [(resolve 'when) (resolve 'and)]";
    assert_eq!(printed(source).unwrap(), "[nil #'clojure.core/and]");
}

#[test]
fn set_macro_turns_a_function_var_into_a_macro() {
    let source = "(ns demo) (defn twice [&form &env x] (list 'do x x)) (declare later)
                  (def n (atom 0))
                  [(.setMacro #'twice) (:macro (meta #'twice)) (.setMacro #'later)
                   (:macro (meta #'later)) (do (twice (swap! n inc)) @n)
                   (macroexpand-1 '(demo/twice 1))]";
    assert_eq!(printed(source).unwrap(), "[nil true nil true 2 (do 1 1)]");
}

#[test]
fn set_macro_rejects_other_receivers_and_arities() {
    let receiver = printed("(.setMacro 1)").unwrap_err();
    assert!(receiver.contains("setMacro requer uma var"), "{receiver}");
    let arity = printed("(__cljn-host-setMacro-0)").unwrap_err();
    assert!(arity.contains("setMacro requer 1 argumento"), "{arity}");
}

#[test]
fn namespace_queries_return_live_vars_and_respect_private_metadata() {
    let source = r#"
      (ns demo (:refer-clojure :exclude [map] :rename {inc plus-one})
               (:import [java.util ArrayList]))
      (defn public-value [] 3)
      (defn- private-value [] 2)
      (let [saved #'public-value
            mappings (ns-map 'demo)
            interns (ns-interns *ns*)
            publics (ns-publics *ns*)
            refers (ns-refers *ns*)]
        (ns-unmap *ns* 'public-value)
        [(identical? saved (get mappings 'public-value))
         (var? (get interns 'private-value))
         (nil? (get publics 'private-value))
         (= ArrayList (get mappings 'ArrayList))
         (identical? #'clojure.core/inc (get refers 'plus-one))
         (nil? (get refers 'map))
         (nil? (ns-resolve *ns* 'public-value))
         (nil? (get (ns-interns *ns*) 'public-value))
         ((var-get saved))])
    "#;
    assert_eq!(
        printed(source).unwrap(),
        "[true true true true true true true true 3]"
    );
}
