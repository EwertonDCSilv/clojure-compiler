//! Unit tests for static_double.rs: the `let` and `loop` locals the JVM's
//! compiler types as primitive doubles (#1508).

use super::*;

/// A call of the primitive `prim` with `args`.
fn prim(prim: Prim, args: Vec<Ast>) -> Ast {
    Ast::Call {
        callee: Callee::Prim(prim),
        args,
        span: None,
    }
}

/// A call of the function `name` with `args`.
fn call(name: &str, args: Vec<Ast>) -> Ast {
    Ast::Call {
        callee: Callee::Fn(name.into()),
        args,
        span: None,
    }
}

/// `(loop [<slot> <init> k 0] (if c (recur <step> (inc k)) d))`, whose `k`
/// is slot `slot + 1`.
fn counted_loop(slot: u32, init: Ast, step: Ast) -> Ast {
    Ast::Loop {
        slots: vec![(slot, init), (slot + 1, Ast::Int(0))],
        body: Box::new(Ast::If(
            Box::new(Ast::Bool(true)),
            Box::new(Ast::Recur(vec![
                step,
                prim(Prim::Inc, vec![Ast::Local(slot + 1)]),
            ])),
            Box::new(Ast::Local(slot)),
        )),
    }
}

/// A `let` local bound to a double or to the arithmetic of one is a double,
/// also through a chain of locals; a local bound to a call is not.
#[test]
fn a_let_local_bound_to_a_double_is_a_double() {
    let body = Ast::Let {
        slots: vec![
            (1, prim(Prim::Mul, vec![Ast::Local(0), Ast::Float(1.0)])),
            (2, prim(Prim::Add, vec![Ast::Local(1), Ast::Int(1)])),
            (3, call("identity", vec![Ast::Float(1.0)])),
            (4, prim(Prim::Add, vec![Ast::Local(3), Ast::Int(1)])),
        ],
        body: Box::new(Ast::Nil),
    };
    let doubles = StaticDoubles::of(&body);
    let double = |slot| doubles.contains(&Ast::Local(slot));
    assert_eq!(
        [0, 1, 2, 3, 4].map(double),
        [false, true, true, false, false]
    );
    assert!(doubles.contains(&prim(Prim::Div, vec![Ast::Local(2), Ast::Int(0)])));
}

/// A `loop` slot is a double when its initializer and every `recur` argument
/// in its position are; the `recur` argument may read the slot itself.
#[test]
fn a_loop_slot_is_a_double_when_every_recur_keeps_it_double() {
    let step = prim(Prim::Mul, vec![Ast::Local(0), Ast::Float(2.0)]);
    let doubles = StaticDoubles::of(&counted_loop(0, Ast::Float(1.0), step));
    assert!(doubles.contains(&Ast::Local(0)));
    assert!(!doubles.contains(&Ast::Local(1)));
    let fixnum_step = prim(Prim::Add, vec![Ast::Local(0), Ast::Local(1)]);
    let doubles = StaticDoubles::of(&counted_loop(0, Ast::Float(1.0), fixnum_step));
    assert!(doubles.contains(&Ast::Local(0)));
}

/// A `recur` that passes a boxed value, a fixnum or a nested loop's value
/// leaves the slot an Object, as the JVM's second analysis of the loop does.
#[test]
fn a_recur_of_another_value_leaves_the_loop_slot_an_object() {
    let nested = Ast::Loop {
        slots: vec![(2, Ast::Local(0))],
        body: Box::new(Ast::Local(2)),
    };
    for step in [call("identity", vec![Ast::Local(0)]), Ast::Local(1), nested] {
        let doubles = StaticDoubles::of(&counted_loop(0, Ast::Float(1.0), step));
        assert!(!doubles.contains(&Ast::Local(0)));
    }
}

/// Dropping a loop slot drops the `let` locals inside the loop that were
/// doubles only through it.
#[test]
fn a_let_inside_a_loop_follows_the_final_loop_slots() {
    let inner = Ast::Let {
        slots: vec![(2, prim(Prim::Mul, vec![Ast::Local(0), Ast::Int(3)]))],
        body: Box::new(Ast::Recur(vec![
            call("identity", vec![Ast::Local(2)]),
            Ast::Local(1),
        ])),
    };
    let body = Ast::Loop {
        slots: vec![(0, Ast::Float(1.0)), (1, Ast::Int(0))],
        body: Box::new(inner),
    };
    let doubles = StaticDoubles::of(&body);
    assert!(!doubles.contains(&Ast::Local(0)));
    assert!(!doubles.contains(&Ast::Local(2)));
}

/// The top-level forms of the entry share one set.
#[test]
fn top_level_forms_collect_their_double_locals() {
    let forms = [
        Ast::Let {
            slots: vec![(0, Ast::Float(0.5))],
            body: Box::new(Ast::Nil),
        },
        Ast::Let {
            slots: vec![(1, Ast::Local(0))],
            body: Box::new(Ast::Nil),
        },
    ];
    let doubles = StaticDoubles::of_forms(&forms);
    assert!(doubles.contains(&Ast::Local(1)));
}
