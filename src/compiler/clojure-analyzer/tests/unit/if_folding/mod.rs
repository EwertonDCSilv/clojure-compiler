//! Unit tests for if_folding.rs.

use super::*;

#[test]
fn literals_have_the_truthiness_of_clojure() {
    for falsey in [Ast::Nil, Ast::Bool(false)] {
        assert_eq!(literal_truth(&falsey), Some(false), "{falsey:?}");
    }
    let truthy = [
        Ast::Bool(true),
        Ast::Int(0),
        Ast::Float(0.0),
        Ast::Str(String::new()),
        Ast::Keyword("else".into()),
        Ast::Symbol("x".into()),
    ];
    for literal in truthy {
        assert_eq!(literal_truth(&literal), Some(true), "{literal:?}");
    }
}

#[test]
fn values_known_only_at_run_time_are_not_folded() {
    for test in [Ast::Local(0), Ast::VecLit(vec![]), Ast::GlobalRef(1)] {
        assert_eq!(literal_truth(&test), None, "{test:?}");
    }
}

#[test]
fn an_if_keeps_the_branch_its_literal_test_takes() {
    assert!(matches!(
        fold_if(Ast::Keyword("else".into()), Ast::Int(1), Ast::Int(2)),
        Ast::Int(1)
    ));
    assert!(matches!(
        fold_if(Ast::Nil, Ast::Int(1), Ast::Int(2)),
        Ast::Int(2)
    ));
    assert!(matches!(
        fold_if(Ast::Local(0), Ast::Int(1), Ast::Int(2)),
        Ast::If(..)
    ));
}
