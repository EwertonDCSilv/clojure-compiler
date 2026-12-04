//! Bootstrap support required to evaluate syntax-quote output in user macros.

use clojure_interp::{value_to_form, Interp};
use clojure_span::Span;
use clojure_syntax::Form;
use clojure_value::pr_str;

fn eval(source: &str) -> String {
    let mut interpreter = Interp::with_core().expect("core");
    pr_str(&interpreter.eval_source("test.clj", source).expect(source))
}

#[test]
fn seq_and_variadic_concat_follow_clojure_order_and_nil_rules() {
    assert_eq!(eval("(concat [1 2] [3 4])"), "(1 2 3 4)");
    assert_eq!(eval("(concat (list 1) nil [2] (list 3))"), "(1 2 3)");
    assert_eq!(eval("(concat)"), "()");
    assert_eq!(eval("(seq [1 2])"), "(1 2)");
    assert_eq!(eval("(seq [])"), "nil");
    assert_eq!(eval("(seq nil)"), "nil");
    assert_eq!(eval("(seq \"ab\")"), "(\\a \\b)");
}

#[test]
fn clojure_core_qualified_special_forms_and_macros_evaluate() {
    assert_eq!(
        eval("(clojure.core/apply clojure.core/hash-map [:a 1])"),
        "{:a 1}"
    );
    assert_eq!(
        eval("(clojure.core/let [a 1] (clojure.core/when a (clojure.core/+ a 1)))"),
        "2"
    );
    let expanded = "(clojure.core/seq (clojure.core/concat (clojure.core/list (quote clojure.core/+)) (clojure.core/list 1) (clojure.core/list 2)))";
    assert_eq!(eval(expanded), "(clojure.core/+ 1 2)");
}

#[test]
fn value_to_form_reifies_data_with_the_given_span() {
    let span = Span::new(3, 10, 20);
    let mut interpreter = Interp::with_core().expect("core");
    let value = interpreter
        .eval_source(
            "t.clj",
            "(list (quote if) true [1 \"s\" \\c 2.5] {:k nil} #{(quote x/y)})",
        )
        .unwrap();
    let form = value_to_form(&value, span).unwrap();
    assert_eq!(
        form.node.to_string(),
        "(if true [1 \"s\" \\c 2.5] {:k nil} #{x/y})"
    );
    assert_eq!(form.span, span);
    let Form::List(items) = &form.node else {
        panic!("list")
    };
    assert!(items.iter().all(|item| item.span == span));
}

#[test]
fn value_to_form_rejects_functions() {
    let mut interpreter = Interp::with_core().expect("core");
    let function = interpreter.eval_source("t.clj", "(fn [] 1)").unwrap();
    let error = value_to_form(&function, Span::new(0, 0, 0)).unwrap_err();
    assert!(error.contains("função"), "{error}");
    let nested = interpreter.eval_source("t.clj", "[1 (fn [] 1)]").unwrap();
    assert!(value_to_form(&nested, Span::new(0, 0, 0)).is_err());
}

#[test]
fn type_hints_in_syntax_quote_evaluate_through_with_meta() {
    // `^String p#` inside syntax-quote reads as a `clojure.core/with-meta` call (#246).
    assert_eq!(
        eval("(let [f (fn [] `(let [^String p# \"a\"] p#))] (count (f)))"),
        "3"
    );
    assert_eq!(eval("(with-meta [1 2] {:tag (quote String)})"), "[1 2]");
    // Interpreter values carry no metadata, unlike the JVM's `{:a 1}`.
    assert_eq!(eval("(meta (with-meta [1] {:a 1}))"), "nil");
}

#[test]
fn array_map_builds_maps_from_alternating_keys_and_values() {
    assert_eq!(eval("(array-map :a 1 :b 2)"), "{:a 1, :b 2}");
    assert_eq!(eval("(array-map)"), "{}");
    assert_eq!(eval("(get (array-map :a 1 :a 2) :a)"), "2");
    let mut interpreter = Interp::with_core().expect("core");
    let error = interpreter
        .eval_source("t.clj", "(array-map :a)")
        .unwrap_err();
    assert!(error.msg.contains("array-map"), "{}", error.msg);
}
