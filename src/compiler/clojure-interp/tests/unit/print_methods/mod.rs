//! Unit tests for print_methods.rs: the program's `print-method` in the
//! interpreter's printing natives (#1357).

use super::*;

fn eval(src: &str) -> (String, String) {
    let mut it = crate::test_support::with_core().expect("core deve carregar");
    let value = it.eval_source("test", src).expect("deve avaliar");
    (clojure_value::pr_str(&value), it.take_output())
}

const POINT: &str = "(defrecord Point [x y])
                     (defmethod print-method Point [p w] (.write w (str \"#pt\" (:x p))))";

#[test]
fn printing_natives_call_the_method_for_top_level_and_nested_values() {
    let src = format!(
        "{POINT} (prn (->Point 1 2) [(->Point 3 4)]) (print {{:p (->Point 5 6)}})
                       [(pr-str (->Point 7 8)) (print-str (list (->Point 9 0)))]"
    );
    let (value, output) = eval(&src);
    assert_eq!(output, "#pt1 [#pt3]\n{:p #pt5}");
    assert_eq!(value, "[\"#pt7\" \"(#pt9)\"]");
}

#[test]
fn str_keeps_the_to_string_of_its_arguments_and_hooks_their_elements() {
    let src = format!("{POINT} [(str \"a\" nil 1.5 [(->Point 1 2)]) (str #\"x+\")]");
    assert_eq!(eval(&src).0, "[\"a1.5[#pt1]\" \"x+\"]");
}

#[test]
fn values_without_a_method_print_natively() {
    let src = format!("{POINT} (pr-str [1 \"s\" :k {{:a nil}}])");
    assert_eq!(eval(&src).0, "\"[1 \\\"s\\\" :k {:a nil}]\"");
    let (value, _) = eval("(pr-str (vector 1 \"s\"))");
    assert_eq!(value, "\"[1 \\\"s\\\"]\"");
}

#[test]
fn plan_names_the_printing_natives_only() {
    assert_eq!(plan("prn"), Some((Render::Readable, Sink::Out(true))));
    assert_eq!(plan("str"), Some((Render::ToString, Sink::Text)));
    assert_eq!(plan("count"), None);
}
