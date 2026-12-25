//! Unit tests for with_open.rs: the shared `with-open` lowering (#1358).

use super::*;

fn lowered(source: &str) -> Result<Vec<String>, &'static str> {
    let forms = clojure_reader::read_all(0, source).expect("reads");
    let Form::List(items) = &forms[0].node else {
        panic!("a call");
    };
    lower(&items[1..], forms[0].span, &Form::sym("close"))
        .map(|body| body.iter().map(|form| form.node.to_string()).collect())
        .map_err(|(message, _)| message)
}

#[test]
fn resources_close_in_reverse_order_around_the_body() {
    assert_eq!(
        lowered("(with-open [a (f) b (g a)] (h a b) :done)"),
        Ok(vec![
            "(let* [a (f)] (try (let* [b (g a)] (try (h a b) :done (finally (close b)))) (finally (close a))))"
                .to_string()
        ])
    );
}

#[test]
fn without_bindings_the_body_is_kept() {
    assert_eq!(
        lowered("(with-open [] 1 2)"),
        Ok(vec!["1".to_string(), "2".to_string()])
    );
}

#[test]
fn malformed_bindings_are_rejected() {
    assert_eq!(
        lowered("(with-open)"),
        Err("with-open requer vetor de bindings")
    );
    assert_eq!(
        lowered("(with-open x)"),
        Err("with-open requer vetor de bindings")
    );
    assert_eq!(
        lowered("(with-open [a])"),
        Err("with-open: bindings em pares")
    );
    assert_eq!(
        lowered("(with-open [[a] (f)])"),
        Err("with-open: alvo deve ser um símbolo")
    );
}
