//! Unit tests for quote.rs.

use super::*;

fn read(source: &str) -> SForm {
    clojure_reader::read_all(0, source)
        .expect("reader")
        .remove(0)
}

#[test]
fn scalars_keywords_and_symbols_become_literal_nodes() {
    assert!(matches!(quoted(&read("nil")).unwrap(), Ast::Nil));
    assert!(matches!(quoted(&read("7")).unwrap(), Ast::Int(7)));
    assert!(matches!(quoted(&read(":a/b")).unwrap(), Ast::Keyword(k) if k == "a/b"));
    assert!(matches!(quoted(&read("ns/sym")).unwrap(), Ast::Symbol(s) if s == "ns/sym"));
    assert!(matches!(quoted(&read("^:m sym")).unwrap(), Ast::Symbol(s) if s == "sym"));
}

#[test]
fn collections_are_built_without_evaluating_their_elements() {
    let Ast::Call {
        callee: Callee::Prim(Prim::List),
        args,
    } = quoted(&read("(f (g) [x])")).unwrap()
    else {
        panic!("list call");
    };
    assert!(matches!(&args[0], Ast::Symbol(s) if s == "f"));
    assert!(matches!(
        &args[1],
        Ast::Call {
            callee: Callee::Prim(Prim::List),
            ..
        }
    ));
    assert!(matches!(&args[2], Ast::VecLit(items) if items.len() == 1));
    assert!(
        matches!(quoted(&read("{k #{v}}")).unwrap(), Ast::MapLit(pairs) if matches!(&pairs[0].1, Ast::SetLit(_)))
    );
    assert!(matches!(quoted(&read("()")).unwrap(), Ast::Call { args, .. } if args.is_empty()));
}

#[test]
fn quote_operands_follow_jvm_arity_and_reject_regex() {
    let span = read("x").span;
    assert!(matches!(quote_operands(&[read("a")], span).unwrap(), Ast::Symbol(s) if s == "a"));
    assert_eq!(quote_operands(&[], span).unwrap_err().code, "E0105");
    assert_eq!(
        quote_operands(&[read("a"), read("b")], span)
            .unwrap_err()
            .code,
        "E0105"
    );
    let error = quoted(&read("[#\"x\"]")).unwrap_err();
    assert_eq!(error.code, "E0100");
}
