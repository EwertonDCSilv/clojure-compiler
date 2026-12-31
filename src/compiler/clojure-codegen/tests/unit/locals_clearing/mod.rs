//! Unit tests for locals_clearing.rs: tail positions and the locals an
//! expression reads.

use super::*;
use clojure_analyzer::Callee;

/// A static call of `name` with `args`.
fn call(name: &str, args: Vec<Ast>) -> Ast {
    Ast::Call {
        callee: Callee::Fn(name.into()),
        args,
        span: None,
    }
}

/// The value of an `if` branch, a `let` or `loop` body and the last form of a
/// `do` are in tail position; a test, an initializer, an earlier form and an
/// argument are not.
#[test]
fn tail_positions_follow_the_value_of_the_body() {
    let body = Ast::Let {
        slots: vec![(0, call("init", Vec::new()))],
        body: Box::new(Ast::Do(vec![
            call("effect", Vec::new()),
            Ast::If(
                Box::new(Ast::Local(0)),
                Box::new(call("then", vec![call("argument", Vec::new())])),
                Box::new(Ast::Loop {
                    slots: vec![(1, Ast::Int(0))],
                    body: Box::new(call("tail", Vec::new())),
                }),
            ),
        ])),
    };
    let positions = TailPositions::of(&body);
    let Ast::Let { slots, body: inner } = &body else {
        unreachable!()
    };
    let Ast::Do(forms) = &**inner else {
        unreachable!()
    };
    let Ast::If(test, then, otherwise) = &forms[1] else {
        unreachable!()
    };
    let Ast::Call { args, .. } = &**then else {
        unreachable!()
    };
    let Ast::Loop {
        slots: loop_slots,
        body: loop_body,
    } = &**otherwise
    else {
        unreachable!()
    };
    for tail in [
        &body,
        &**inner,
        &forms[1],
        &**then,
        &**otherwise,
        &**loop_body,
    ] {
        assert!(positions.contains(tail), "{tail:?}");
    }
    for not_tail in [&slots[0].1, &forms[0], &**test, &args[0], &loop_slots[0].1] {
        assert!(!positions.contains(not_tail), "{not_tail:?}");
    }
}

/// `locals_read` finds the locals of every subexpression in the frame, but not
/// inside a lambda body, which reads captures.
#[test]
fn locals_read_covers_the_frame_but_not_lambda_bodies() {
    let ast = Ast::Do(vec![
        Ast::MapLit(vec![(Ast::Local(1), Ast::Local(2))]),
        Ast::MakeFn {
            lambda: "lambda".into(),
            arity: 0,
            captures: vec![Ast::Local(3)],
            span: None,
        },
        Ast::Apply {
            f: Box::new(Ast::Local(4)),
            fixed: vec![Ast::Local(5)],
            coll: Box::new(Ast::Local(6)),
            span: None,
        },
        Ast::Capture(0),
    ]);
    let mut read = HashSet::new();
    locals_read(&ast, &mut read);
    assert_eq!(read, HashSet::from([1, 2, 3, 4, 5, 6]));
}
