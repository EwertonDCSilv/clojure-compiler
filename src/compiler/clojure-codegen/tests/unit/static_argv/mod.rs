//! Unit tests for static_argv.rs: which method bodies release `argv`.

use super::*;
use clojure_analyzer::Prim;

/// A call of `callee` with `args`.
fn call(callee: Callee, args: Vec<Ast>) -> Ast {
    Ast::Call {
        callee,
        args,
        span: None,
    }
}

/// A body of primitives does not outlive its arguments; a loop, a `recur`, or
/// a call of a function, at any depth, may.
#[test]
fn only_loops_and_calls_of_functions_may_outlive_the_arguments() {
    let primitive = call(Callee::Prim(Prim::Add), vec![Ast::Local(0), Ast::Int(1)]);
    assert!(!may_outlive_arguments(&primitive));
    assert!(!may_outlive_arguments(&Ast::If(
        Box::new(Ast::Local(0)),
        Box::new(primitive.clone()),
        Box::new(Ast::Nil),
    )));
    let nested_call = Ast::Do(vec![
        Ast::Nil,
        call(
            Callee::Prim(Prim::Add),
            vec![call(Callee::Fn("f".into()), Vec::new())],
        ),
    ]);
    assert!(may_outlive_arguments(&nested_call));
    assert!(may_outlive_arguments(&Ast::Recur(vec![Ast::Local(0)])));
    let looped = Ast::Let {
        slots: vec![(1, Ast::Int(0))],
        body: Box::new(Ast::Loop {
            slots: vec![(2, Ast::Local(1))],
            body: Box::new(Ast::Local(2)),
        }),
    };
    assert!(may_outlive_arguments(&looped));
}
