//! Unit tests for primitives/symbols.rs: `symbol` and `keyword` follow the
//! pinned JVM Clojure.

use super::keyword;
use clojure_value::{pr_str, Value};

fn printed(args: &[Value]) -> String {
    pr_str(&keyword(args).expect("keyword deve construir"))
}

#[test]
fn keyword_keeps_the_namespace_of_its_argument() {
    assert_eq!(printed(&[Value::str("a/b")]), ":a/b");
    assert_eq!(printed(&[Value::str("x")]), ":x");
    assert_eq!(printed(&[Value::str("/")]), ":/");
    assert_eq!(printed(&[Value::str("a"), Value::str("b")]), ":a/b");
    assert_eq!(printed(&[Value::Nil, Value::str("x")]), ":x");
    let qualified = keyword(&[Value::str("a/b")]).expect("keyword");
    assert_eq!(printed(&[qualified]), ":a/b");
}

#[test]
fn keyword_of_another_value_is_nil_and_bad_pairs_fail() {
    assert_eq!(printed(&[Value::Int(1)]), "nil");
    assert_eq!(printed(&[Value::Nil]), "nil");
    assert!(keyword(&[Value::Int(1), Value::str("b")]).is_err());
    assert!(keyword(&[]).is_err());
}

#[test]
fn symbol_of_a_keyword_or_a_var_names_it_as_clojure_1_10_does() {
    // spec.alpha's `->sym` calls `(symbol var)` (#1255).
    let mut interp = crate::test_support::with_core().expect("core");
    let value = interp
        .eval_file(
            "t.clj",
            "(ns a.b) (def x 1) [(symbol #'x) (symbol :k/v) (symbol :w) (symbol 'q)]",
        )
        .expect("eval");
    assert_eq!(pr_str(&value), "[a.b/x k/v w q]");
    assert_eq!(
        super::symbol(&[Value::Int(1)]).unwrap_err(),
        "symbol requer string ou símbolo"
    );
}
