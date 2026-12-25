//! Opaque bootstrap regex values preserve type, literal identity and printing.

use clojure_interp::Interp;
use clojure_value::{pr_str, Value};

#[test]
fn regex_values_are_self_evaluating_and_quote_preserves_their_type() {
    let mut interpreter = Interp::new();
    let literal = clojure_reader::read_all(0, r##"#"x""##).unwrap().remove(0);
    let first = interpreter.eval_top(&literal).unwrap();
    assert_eq!(first, interpreter.eval_top(&literal).unwrap());
    assert!(!first.is_callable());
    assert_ne!(
        first,
        interpreter.eval_source("separate", r##"#"x""##).unwrap()
    );
    for source in [r##"#"\d+""##, r##"'#"\d+""##, r##"`#"\d+""##] {
        let value = interpreter.eval_source("regex", source).unwrap();
        assert_eq!(value.type_name(), "regex");
        assert_eq!(pr_str(&value), r##"#"\d+""##);
    }
}

#[test]
fn regex_identity_and_explicit_string_conversion_match_bootstrap_contract() {
    let mut interpreter = Interp::new();
    let result = interpreter
        .eval_source(
            "regex",
            r##"(let [p #"\d+"] [(= p p) (= p #"\d+") (str p) (pr-str p) (print-str p)])"##,
        )
        .unwrap();
    let Value::Vector(items) = result else {
        panic!("expected vector");
    };
    assert_eq!(
        items.to_vec(),
        vec![
            Value::Bool(true),
            Value::Bool(false),
            Value::str(r"\d+"),
            Value::str(r##"#"\d+""##),
            Value::str(r##"#"\d+""##),
        ]
    );
}
