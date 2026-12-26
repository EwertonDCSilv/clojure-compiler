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
}

#[test]
fn quoted_symbols_keep_their_metadata() {
    let Ast::Call {
        callee: Callee::Prim(Prim::Query(QueryOp::VecWithMeta)),
        args,
        ..
    } = quoted(&read("^:m sym")).unwrap()
    else {
        panic!("with-meta call");
    };
    assert!(matches!(&args[0], Ast::Symbol(s) if s == "sym"));
    assert!(matches!(&args[1], Ast::MapLit(pairs) if pairs.len() == 1));
    assert!(matches!(quoted(&read("sym")).unwrap(), Ast::Symbol(s) if s == "sym"));
}

#[test]
fn quoted_lists_keep_their_metadata() {
    let Ast::Call {
        callee: Callee::Prim(Prim::Query(QueryOp::VecWithMeta)),
        args,
        ..
    } = quoted(&read("^:m (4 5)")).unwrap()
    else {
        panic!("with-meta call");
    };
    assert!(
        matches!(&args[0], Ast::Call { callee: Callee::Prim(Prim::List), args, .. } if args.len() == 2)
    );
    assert!(matches!(&args[1], Ast::MapLit(pairs) if pairs.len() == 1));
}

#[test]
fn collections_are_built_without_evaluating_their_elements() {
    let Ast::Call {
        callee: Callee::Prim(Prim::List),
        args,
        ..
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
fn quote_operands_follow_jvm_arity() {
    let span = read("x").span;
    assert!(matches!(quote_operands(&[read("a")], span).unwrap(), Ast::Symbol(s) if s == "a"));
    assert_eq!(quote_operands(&[], span).unwrap_err().code, "E0105");
    assert_eq!(
        quote_operands(&[read("a"), read("b")], span)
            .unwrap_err()
            .code,
        "E0105"
    );
}

#[test]
fn quoted_regex_builds_its_pattern_at_its_site_and_keeps_dialect_errors() {
    let form = read("[#\"a+\"]");
    let Ast::VecLit(items) = quoted(&form).unwrap() else {
        panic!("vector literal");
    };
    let Ast::Call {
        callee: Callee::Fn(name),
        args,
        ..
    } = &items[0]
    else {
        panic!("regex literal call");
    };
    assert_eq!(name, &mangle("clojure.core", "__cljn-regex-literal"));
    assert!(matches!(&args[..], [Ast::Str(key), Ast::Str(src)] if key == "0:1:a+" && src == "a+"));
    assert_eq!(quoted(&read("#\"(?=a)\"")).unwrap_err().code, "E0150");
    assert_eq!(quoted(&read("(#\"(a\")")).unwrap_err().code, "E0151");
}

#[test]
fn quoted_bigint_literals_build_their_number() {
    let Ast::VecLit(items) = quoted(&read("[42N (f)]")).unwrap() else {
        panic!("vector literal");
    };
    let Ast::Call {
        callee: Callee::Fn(name),
        args,
        ..
    } = &items[0]
    else {
        panic!("bigint literal call");
    };
    assert_eq!(name, &mangle("clojure.core", "__cljn-bigint-literal"));
    assert!(matches!(&args[..], [Ast::Str(text)] if text == "42"));
    assert!(matches!(
        &items[1],
        Ast::Call {
            callee: Callee::Prim(Prim::List),
            ..
        }
    ));
}

#[test]
fn quoted_ratio_literals_build_their_number() {
    let Ast::Call {
        callee: Callee::Fn(name),
        args,
        ..
    } = quoted(&read("-4/2")).unwrap()
    else {
        panic!("ratio literal call");
    };
    assert_eq!(name, mangle("clojure.core", "__cljn-ratio-literal"));
    assert!(matches!(&args[..], [Ast::Str(n), Ast::Str(d)] if n == "-4" && d == "2"));
}
