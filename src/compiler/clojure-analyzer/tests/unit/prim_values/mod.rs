//! Unit tests for prim_values.rs.

use super::*;

#[test]
fn every_variadic_source_reads_as_one_fn_form() {
    for prim in [
        Prim::Add,
        Prim::Mul,
        Prim::Sub,
        Prim::Str,
        Prim::Vector,
        Prim::List,
        Prim::HashMap,
        Prim::HashSet,
        Prim::Dissoc,
        Prim::Eq,
        Prim::Lt,
        Prim::Le,
        Prim::Gt,
        Prim::Ge,
    ] {
        let source = variadic_value_source(prim).expect("variadic source");
        let forms = clojure_reader::read_all(0, source).expect(source);
        assert_eq!(forms.len(), 1, "{source}");
        assert!(source.starts_with("(fn "), "{source}");
    }
    assert_eq!(variadic_value_source(Prim::Inc), None);
    assert_eq!(variadic_value_source(Prim::Println), None);
}

#[test]
fn respan_moves_every_node_to_the_use_site() {
    let span = Span::new(7, 1, 2);
    let form = clojure_reader::read_all(0, "(f [a {b c}] #{d})")
        .unwrap()
        .remove(0);
    let moved = respan(form, span);
    assert_eq!(moved.span, span);
    let Form::List(items) = &moved.node else {
        panic!("list")
    };
    assert!(items.iter().all(|item| item.span == span));
}
