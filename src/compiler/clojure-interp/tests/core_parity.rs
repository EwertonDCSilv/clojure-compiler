//! Clojure forms that the compiled core has and the bootstrap interpreter
//! lacked, so macros that use them failed to expand (#1118): `for` and `doseq`
//! (#1122), `letfn` (#873), core functions and host members (#1123), and the
//! diagnostic for runaway recursion (#1126), and `update` (#1113).

use clojure_interp::Interp;
use clojure_value::Value;

/// The `pr-str` rendering of the value of `source`.
fn printed(source: &str) -> String {
    let wrapped = format!("(pr-str (do {source}))");
    match Interp::with_core()
        .expect("core bootstrap")
        .eval_source("test", &wrapped)
        .expect("should evaluate")
    {
        Value::Str(text) => text.to_string(),
        other => panic!("pr-str gave {other:?}"),
    }
}

/// The message of the evaluation error of `source`.
fn error(source: &str) -> String {
    Interp::with_core()
        .expect("core bootstrap")
        .eval_source("test", source)
        .expect_err("should fail")
        .msg
}

#[test]
fn for_maps_a_binding_over_a_collection() {
    assert_eq!(printed("(for [x [1 2]] (inc x))"), "(2 3)");
}

#[test]
fn for_nests_bindings_from_left_to_right() {
    assert_eq!(
        printed("(for [x [1 2] y [:a :b]] [x y])"),
        "([1 :a] [1 :b] [2 :a] [2 :b])"
    );
}

#[test]
fn for_applies_let_when_and_while_modifiers() {
    assert_eq!(
        printed("(for [x (range 10) :let [y (* x x)] :when (odd? x) :while (< y 30)] y)"),
        "(1 9 25)"
    );
}

#[test]
fn for_while_stops_only_the_binding_it_follows() {
    assert_eq!(
        printed("(for [x [1 2 3] y [1 2 3] :while (< y x)] [x y])"),
        "([2 1] [3 1] [3 2])"
    );
}

#[test]
fn for_destructures_its_bindings() {
    assert_eq!(
        printed("(for [[k v] {:a 1 :b 2}] (str k v))"),
        "(\":a1\" \":b2\")"
    );
}

#[test]
fn for_over_nothing_is_an_empty_seq() {
    assert_eq!(printed("(for [x []] x)"), "()");
}

#[test]
fn for_needs_binding_pairs() {
    assert_eq!(error("(for [x] x)"), "for requer pares de bindings");
}

#[test]
fn doseq_runs_the_body_for_each_binding_and_returns_nil() {
    assert_eq!(
        printed("(let [a (atom [])] [(doseq [x [1 2] y [3 4] :when (odd? y)] (swap! a conj [x y])) @a])"),
        "[nil [[1 3] [2 3]]]"
    );
}

#[test]
fn doseq_needs_binding_pairs() {
    assert_eq!(error("(doseq [x] x)"), "doseq requer pares de bindings");
}

#[test]
fn letfn_binds_a_local_function() {
    assert_eq!(printed("(letfn [(f [x] (inc x))] (f 1))"), "2");
}

#[test]
fn letfn_functions_see_each_other() {
    assert_eq!(
        printed(
            "(letfn [(ev? [n] (if (zero? n) true (od? (dec n))))
                     (od? [n] (if (zero? n) false (ev? (dec n))))]
               [(ev? 10) (od? 7) (ev? 3)])"
        ),
        "[true true false]"
    );
}

#[test]
fn letfn_accepts_several_arities() {
    assert_eq!(
        printed("(letfn [(f ([] (f 1)) ([x] (* 2 x)))] [(f) (f 5)])"),
        "[2 10]"
    );
}

#[test]
fn letfn_needs_function_specs() {
    assert_eq!(
        error("(letfn [f] 1)"),
        "letfn requer especificações (nome [params] corpo...)"
    );
}

#[test]
fn juxt_collects_each_function_result() {
    assert_eq!(printed("((juxt inc dec) 1)"), "[2 0]");
    assert_eq!(printed("((juxt :a :b) {:a 1 :b 2})"), "[1 2]");
}

#[test]
fn not_empty_returns_nil_for_an_empty_collection() {
    assert_eq!(
        printed("[(not-empty []) (not-empty [1]) (not-empty \"\") (not-empty nil)]"),
        "[nil [1] nil nil]"
    );
}

#[test]
fn int_truncates_numbers_and_reads_char_codes() {
    assert_eq!(
        printed("[(int 3.7) (int -3.7) (int 5) (int \\a)]"),
        "[3 -3 5 97]"
    );
}

#[test]
fn read_string_reads_one_form_as_data() {
    assert_eq!(
        printed("(read-string \"(1 {:a [\\\"x\\\"]})\")"),
        "(1 {:a [\"x\"]})"
    );
    assert_eq!(printed("(read-string \"a b\")"), "a");
}

#[test]
fn read_string_rejects_reader_eval() {
    assert!(error("(read-string \"#=(+ 1 2)\")").contains("E0032"));
}

#[test]
fn promoting_arithmetic_grows_into_bigint() {
    assert_eq!(printed("[(+' 1 2) (-' 5 2) (*' 2 3)]"), "[3 3 6]");
    assert_eq!(
        printed("(+' 9223372036854775807 1)"),
        "9223372036854775808N"
    );
    assert_eq!(
        printed("(-' -9223372036854775808 1)"),
        "-9223372036854775809N"
    );
    assert_eq!(
        printed("(*' 9223372036854775807 2)"),
        "18446744073709551614N"
    );
}

#[test]
fn catch_accepts_jdk_exception_classes() {
    assert_eq!(
        printed(
            "(try (throw (Exception. \"x\"))
                  (catch ClassNotFoundException _ :cnf)
                  (catch Exception _ :ex))"
        ),
        ":ex"
    );
}

#[test]
fn compiler_char_map_names_munged_characters() {
    assert_eq!(printed("(count clojure.lang.Compiler/CHAR_MAP)"), "24");
    assert_eq!(printed("(get clojure.lang.Compiler/CHAR_MAP \\-)"), "\"_\"");
}

#[test]
fn runaway_recursion_is_a_stack_overflow_error() {
    let message = error("(defn f [n] (if (zero? n) 0 (inc (f (dec n))))) (f 1000000)");
    assert!(message.contains("StackOverflowError"), "{message}");
}

#[test]
fn moderate_recursion_still_evaluates() {
    assert_eq!(
        printed("(defn f [n] (if (zero? n) 0 (inc (f (dec n))))) (f 40)"),
        "40"
    );
}

#[test]
fn a_stack_overflow_is_an_error_not_an_exception() {
    let deep = "(defn f [n] (if (zero? n) 0 (inc (f (dec n)))))";
    assert_eq!(
        printed(&format!(
            "{deep} (try (f 1000000) (catch StackOverflowError _ :soe))"
        )),
        ":soe"
    );
    assert_eq!(
        printed(&format!("{deep} (try (f 1000000) (catch Throwable _ :t))")),
        ":t"
    );
    let message = error(&format!("{deep} (try (f 1000000) (catch Exception _ :e))"));
    assert_eq!(message, "java.lang.StackOverflowError");
}

#[test]
fn update_applies_a_function_to_the_value_at_a_key() {
    assert_eq!(printed("(update {:a 1} :a + 10)"), "{:a 11}");
    assert_eq!(printed("(update {:s #{1}} :s conj 2)"), "{:s #{1 2}}");
    assert_eq!(printed("(update nil :n vector)"), "{:n [nil]}");
    assert_eq!(printed("(update [1 2] 1 inc)"), "[1 3]");
}
