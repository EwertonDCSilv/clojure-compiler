//! Unit tests for expansion_state.rs.

use crate::{form_to_value, value_to_form, EvalError};
use clojure_syntax::Form;
use clojure_value::{pr_str, Value};

fn eval(src: &str) -> Result<Value, EvalError> {
    let mut it = crate::test_support::with_core().expect("core deve carregar");
    it.eval_source("test", src)
}

fn printed(src: &str) -> String {
    pr_str(&eval(src).expect("deve avaliar"))
}

#[test]
fn metadata_survives_with_meta_vary_meta_and_quote() {
    assert_eq!(printed("(meta (with-meta [1] {:a 1}))"), "{:a 1}");
    assert_eq!(printed("(meta (vary-meta 'x assoc :k 2))"), "{:k 2}");
    assert_eq!(
        printed("(meta (with-meta (with-meta [1] {:a 1}) nil))"),
        "nil"
    );
    assert_eq!(printed("(= [1] (with-meta [1] {:a 1}))"), "true");
    assert_eq!(printed("(count (with-meta [1 2] {:a 1}))"), "2");
    assert_eq!(printed("(meta '^:m (f))"), "{:m true}");
    assert_eq!(printed("(meta '^String s)"), "{:tag String}");
    assert_eq!(printed("(meta (with-meta 1 {:a 1}))"), "nil");
    assert!(eval("(with-meta [1] 2)").is_err());
}

#[test]
fn list_and_vector_elements_keep_their_metadata() {
    assert_eq!(
        printed("(meta (first (list (with-meta 'a {:x 1}))))"),
        "{:x 1}"
    );
    assert_eq!(
        printed("(meta (second (vector 0 (vary-meta 'a assoc :x 1))))"),
        "{:x 1}"
    );
    assert_eq!(
        printed("(meta (second `(f ~(vary-meta 'a assoc :test 1))))"),
        "{:test 1}"
    );
    assert_eq!(printed("(count (list (with-meta [1] {:a 1}) 2))"), "2");
}

#[test]
fn atoms_hold_the_values_swap_and_reset_store() {
    assert_eq!(
        printed("(let [a (atom 1)] (swap! a + 2) (swap! a * 10) @a)"),
        "30"
    );
    assert_eq!(
        printed("(let [a (atom 1)] [(reset! a 5) (deref a)])"),
        "[5 5]"
    );
    assert_eq!(
        printed("(let [a (atom (with-meta [] {:m 1}))] (meta @a))"),
        "{:m 1}"
    );
    assert!(eval("(deref 1)").is_err());
}

#[test]
fn binding_rebinds_globals_and_restores_them_after_failures() {
    let mut it = crate::test_support::with_core().expect("core deve carregar");
    let value = it
        .eval_source(
            "test",
            "(def ^:dynamic *d* 1) (defn d [] *d*) [(binding [*d* 2] (d)) (d)]",
        )
        .expect("deve avaliar");
    assert_eq!(pr_str(&value), "[2 1]");
    assert!(it
        .eval_source("test", "(binding [*d* 3] (deref 1))")
        .is_err());
    assert_eq!(pr_str(&it.eval_source("test", "*d*").unwrap()), "1");
    let error = eval("(binding [*missing* 1] 2)").unwrap_err();
    assert!(error.msg.contains("*missing*"), "{}", error.msg);
    assert!(eval("(binding [*d*] 2)").is_err());
}

#[test]
fn assert_and_resolve_follow_the_jvm() {
    assert_eq!(printed("(assert (= 1 1) \"never\")"), "nil");
    let error = eval("(assert (pos? -1) \"x must be positive\")").unwrap_err();
    assert_eq!(error.msg, "Assert failed: x must be positive\n(pos? -1)");
    assert_eq!(
        eval("(assert false)").unwrap_err().msg,
        "Assert failed: false"
    );
    assert_eq!(printed("(if (resolve 'inc) :found :missing)"), ":found");
    assert_eq!(printed("(resolve 'no-such-name)"), "nil");
    assert_eq!(printed("(:minor *clojure-version*)"), "12");
}

#[test]
fn metadata_round_trips_through_forms() {
    let form = clojure_reader::read_all(0, "^:m [1 ^{:k 2} (f)]")
        .unwrap()
        .remove(0);
    let value = form_to_value(&form);
    let back = value_to_form(&value, form.span).unwrap();
    assert!(matches!(back.node, Form::Meta { .. }));
    assert_eq!(pr_str(&form_to_value(&back)), pr_str(&value));
    assert_eq!(pr_str(&form_to_value(&back).meta()), "{:m true}");
    assert!(value_to_form(&eval("(atom 1)").unwrap(), form.span).is_err());
}

#[test]
fn with_out_str_returns_the_body_output_and_keeps_it_out_of_the_program() {
    let mut it = crate::test_support::with_core().expect("core deve carregar");
    let value = it
        .eval_source("test", "(print \"a\") (with-out-str (prn 1) (print \"b\"))")
        .expect("deve avaliar");
    assert_eq!(pr_str(&value), "\"1\\nb\"");
    assert_eq!(it.take_output(), "a");
    assert_eq!(printed("(with-out-str)"), "\"\"");
}

#[test]
fn with_out_str_discards_the_body_output_when_the_body_throws() {
    let mut it = crate::test_support::with_core().expect("core deve carregar");
    let caught = it
        .eval_source(
            "test",
            "(try (with-out-str (print \"lost\") (throw (ex-info \"x\" {}))) \
             (catch Exception e :caught))",
        )
        .expect("deve avaliar");
    assert_eq!(pr_str(&caught), ":caught");
    assert_eq!(it.take_output(), "");
}

/// Evaluates `src` in an interpreter told that the compiled core defines
/// `compiled`.
fn printed_with_compiled_core(compiled: &[&str], src: &str) -> String {
    let mut it = crate::test_support::with_core().expect("core deve carregar");
    let names: std::collections::HashSet<String> =
        compiled.iter().map(|name| name.to_string()).collect();
    it.declare_compiled_core(names);
    pr_str(&it.eval_source("test", src).expect("deve avaliar"))
}

#[test]
fn resolve_finds_functions_only_the_compiled_core_defines() {
    let core = ["hash-unordered-coll"];
    let resolve = |src| printed_with_compiled_core(&core, src);
    assert_eq!(
        resolve("(resolve 'clojure.core/hash-unordered-coll)"),
        "#'clojure.core/hash-unordered-coll"
    );
    assert_eq!(
        resolve("(resolve 'hash-unordered-coll)"),
        "#'clojure.core/hash-unordered-coll"
    );
    assert_eq!(
        resolve("(ns-resolve 'user 'hash-unordered-coll)"),
        "#'clojure.core/hash-unordered-coll"
    );
    assert_eq!(resolve("(resolve 'clojure.core/missing-fn)"), "nil");
    assert_eq!(resolve("(resolve 'other.ns/hash-unordered-coll)"), "nil");
    assert_eq!(resolve("(some? (resolve 'inc))"), "true");
    // Without the compiled definitions, nothing defines the name.
    let mut bare = crate::Interp::with_core().expect("core deve carregar");
    let value = bare.eval_source("test", "(resolve 'hash-unordered-coll)");
    assert_eq!(pr_str(&value.expect("deve avaliar")), "nil");
    // With them, resolving loads the definition (#1355).
    assert_eq!(printed("(fn? @(resolve 'hash-unordered-coll))"), "true");
}

#[test]
fn resolve_finds_a_record_by_its_fully_qualified_class_name() {
    let src = "(ns a.b-c) (defrecord Point [x]) \
               [(resolve 'a.b_c.Point) (= Point (resolve 'a.b_c.Point)) (resolve 'a.b_c.Missing)]";
    assert_eq!(printed(src), "[a.b_c.Point true nil]");
}

#[test]
fn collection_operations_keep_the_collection_metadata() {
    let v = "(def v (with-meta [1 2] {:k 1}))";
    for (call, meta) in [
        ("(conj v 3)", "{:k 1}"),
        ("(assoc v 0 9)", "{:k 1}"),
        ("(pop v)", "{:k 1}"),
        ("(empty v)", "{:k 1}"),
        ("(into v [3])", "{:k 1}"),
        ("(dissoc (with-meta {:a 1} {:m 2}) :a)", "{:m 2}"),
        ("(rest v)", "nil"),
    ] {
        assert_eq!(printed(&format!("{v} (meta {call})")), meta, "{call}");
    }
}

#[test]
fn a_value_with_metadata_is_not_identical_to_the_original() {
    assert_eq!(
        printed("(let [b [1] v (with-meta b {:a 1})] [(= b v) (identical? b v) (identical? v v)])"),
        "[true false true]"
    );
}

#[test]
fn reader_metadata_of_a_literal_is_evaluated() {
    assert_eq!(
        printed("(let [t :local] [(meta ^{:tag t} [1]) (meta '^{:tag t} [1]) (meta ^:k {}) (meta ^:a ^:b #{})])"),
        "[{:tag :local} {:tag t} {:k true} {:b true, :a true}]"
    );
}

#[test]
fn an_atom_carries_mutable_metadata() {
    assert_eq!(
        printed("(def a (atom 1 :meta {:k 1})) [(meta a) (meta (atom 2)) (reset-meta! a {:x 2}) (alter-meta! a assoc :y 3) (meta a) @a]"),
        "[{:k 1} nil {:x 2} {:x 2, :y 3} {:x 2, :y 3} 1]"
    );
    assert!(eval("(atom 1 :validator pos?)").is_err());
    assert!(eval("(reset-meta! [1] {})").is_err());
}

#[test]
fn peek_and_pop_follow_the_collection_end() {
    assert_eq!(
        printed(
            "[(peek [1 2]) (pop [1 2]) (peek '(1 2)) (pop '(1 2)) (peek []) (peek nil) (pop nil)]"
        ),
        "[2 [1] 1 (2) nil nil nil]"
    );
    assert!(eval("(pop [])").is_err());
    assert!(eval("(peek #{1})").is_err());
}

#[test]
fn resolve_with_an_environment_skips_its_locals() {
    // `(resolve env sym)` is nil for a local of `env`, as on the JVM (#1264).
    assert_eq!(
        printed("[(resolve {} 'inc) (resolve {'inc nil} 'inc) (resolve nil 'map) (resolve {'x 1} 'no-such)]"),
        "[#'clojure.core/inc nil #'clojure.core/map nil]"
    );
}

#[test]
fn macroexpand_returns_the_form_itself_when_nothing_expands() {
    // tools.macro and algo.monads stop at `(identical? f (macroexpand-1 f))` (#1265).
    let source = "(defmacro m [x] x)
                  (let [f '(inc 1) s 'a v [1 2] e '(m (inc 1))]
                    [(identical? f (macroexpand-1 f)) (identical? s (macroexpand-1 s))
                     (identical? v (macroexpand v)) (identical? f (macroexpand f))
                     (identical? e (macroexpand-1 e)) (macroexpand e)])";
    assert_eq!(printed(source), "[true true true true false (inc 1)]");
}

#[test]
fn map_entries_are_instances_of_the_map_entry_classes() {
    // An entry is a `[key value]` vector here, so a two-item vector is one (#1270).
    assert_eq!(
        printed(
            "(let [e (first {:a 1})]
               [(instance? clojure.lang.MapEntry e) (instance? clojure.lang.IMapEntry e)
                (instance? java.util.Map$Entry e) (instance? clojure.lang.MapEntry [1])
                (instance? clojure.lang.MapEntry :k) (instance? clojure.lang.MapEntry {:a 1})])"
        ),
        "[true true true false false false]"
    );
}

#[test]
fn ns_resolve_with_an_environment_skips_its_symbols() {
    assert_eq!(printed("(ns-resolve 'user {} 'map)"), "#'clojure.core/map");
    assert_eq!(printed("(ns-resolve 'user '{map 1} 'map)"), "nil");
    assert!(eval("(ns-resolve 'user)").is_err());
}
