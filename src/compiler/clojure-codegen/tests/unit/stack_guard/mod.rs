//! Unit tests for stack_guard.rs: a leaf entry, whose calls cannot re-enter
//! generated code, has no stack check (#1117); every other entry keeps it.

use crate::runtime_imports::capture_clif;
use crate::{compile_program, CodegenOptions};
use clojure_analyzer::{Ast, Callee, FnMethod, Function, Prim, Program};

fn prim(prim: Prim, args: Vec<Ast>) -> Ast {
    Ast::call(Callee::Prim(prim), args, None)
}

/// The CLIF text of `(defn user__f [x y] body)`.
fn clif_of(body: Ast) -> String {
    let params = vec!["x".to_owned(), "y".to_owned()];
    let method = FnMethod::new(params, None, body, None);
    let function = Function::of_methods("user__f".to_owned(), vec![method], 2, false, None);
    let program = Program {
        functions: vec![function],
        main_body: vec![Ast::Nil],
        main_local_count: 0,
        global_count: 0,
    };
    let (compiled, texts) = capture_clif(|| compile_program(&program, CodegenOptions::default()));
    compiled.expect("compiles");
    texts.first().expect("f is defined first").clone()
}

fn checks_the_stack(clif: &str) -> bool {
    clif.contains("get_stack_pointer")
}

/// #1117: `(+ (* x 3) (- y 1))` and `(if (< x y) (inc x) (dec y))` call only
/// arithmetic runtime functions in their slow paths, which never call
/// generated code, so the entry skips the check.
#[test]
fn a_leaf_entry_has_no_stack_check() {
    let x = || Ast::Local(0);
    let y = || Ast::Local(1);
    let arithmetic = prim(
        Prim::Add,
        vec![
            prim(Prim::Mul, vec![x(), Ast::Int(3)]),
            prim(Prim::Sub, vec![y(), Ast::Int(1)]),
        ],
    );
    let branch = Ast::If(
        Box::new(prim(Prim::Lt, vec![x(), y()])),
        Box::new(prim(Prim::Inc, vec![x()])),
        Box::new(prim(Prim::Dec, vec![y()])),
    );
    for body in [arithmetic, branch, Ast::Local(0)] {
        let clif = clif_of(body);
        assert!(!checks_the_stack(&clif), "{clif}");
    }
}

/// #1117: rejection: a recursive call, and `=`, whose runtime slow path may
/// call a user `equals`, keep the check.
#[test]
fn an_entry_that_may_recurse_keeps_the_stack_check() {
    let recursive = Ast::call(
        Callee::Fn("user__f".to_owned()),
        vec![Ast::Local(1), Ast::Local(0)],
        None,
    );
    let equality = prim(Prim::Eq, vec![Ast::Local(0), Ast::Local(1)]);
    for body in [recursive, equality] {
        let clif = clif_of(body);
        assert!(checks_the_stack(&clif), "{clif}");
    }
}
