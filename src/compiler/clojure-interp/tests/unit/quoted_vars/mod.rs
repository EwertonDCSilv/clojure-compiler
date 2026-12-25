//! Unit tests for to_form/quoted_vars.rs: quoted data that holds a Var.

use crate::to_form::value_to_form;
use clojure_span::Span;

/// The form of the value `src` evaluates to, printed.
fn form_of(src: &str) -> String {
    let mut it = crate::test_support::with_core().expect("core deve carregar");
    let value = it.eval_source("test", src).expect("deve avaliar");
    value_to_form(&value, Span::new(0, 0, 0))
        .expect("tem forma")
        .node
        .to_string()
}

#[test]
fn a_quotation_holding_a_var_is_rebuilt_by_an_expression() {
    let defs = "(def x 1) ";
    assert_eq!(
        form_of(&format!("{defs}(list 'quote [(var x)])")),
        "[(var user/x)]"
    );
    assert_eq!(
        form_of(&format!(
            "{defs}(list 'quote (list 'a (var x) {{:k (var x)}} #{{(var x)}}))"
        )),
        "(clojure.core/list (quote a) (var user/x) {:k (var user/x)} #{(var user/x)})"
    );
    assert_eq!(
        form_of(&format!(
            "{defs}(list 'quote (with-meta [(var x)] {{:m 1}}))"
        )),
        "(clojure.core/with-meta [(var user/x)] (quote {:m 1}))"
    );
}

#[test]
fn a_quotation_without_a_var_keeps_its_quote() {
    assert_eq!(form_of("(list 'quote '(a [b]))"), "(quote (a [b]))");
    assert_eq!(form_of("(list 'quote 'a 'b)"), "(quote a b)");
}
