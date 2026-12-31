//! Unit tests for runtime_calls/seq_steps.rs: `next` of a cons cell reads its
//! tail inline and keeps the compiled-core call for every other seq (#1476).

use crate::runtime_imports::capture_clif;
use crate::{compile_program, CodegenOptions};
use clojure_analyzer::{Ast, Callee, FnMethod, Function, Program};

/// A stand-in for compiled-core `name`, returning its first parameter.
fn core_stub(name: &str) -> Function {
    let method = FnMethod::new(vec!["p0".to_owned()], None, Ast::Local(0), None);
    Function::of_methods(name.to_owned(), vec![method], 2, false, None)
}

/// The CLIF text of `main` for `(let [s "Clojure"] (name s))`, with `name`
/// declared as a one-parameter stand-in.
fn next_clif(name: &str) -> String {
    let call = Ast::call(Callee::Fn(name.to_owned()), vec![Ast::Local(0)], None);
    let program = Program {
        functions: vec![core_stub(name)],
        main_body: vec![Ast::Let {
            slots: vec![(0, Ast::Str("Clojure".to_owned()))],
            body: Box::new(call),
        }],
        main_local_count: 1,
        global_count: 0,
    };
    let (compiled, texts) = capture_clif(|| compile_program(&program, CodegenOptions::default()));
    compiled.expect("compiles");
    texts.last().expect("main is defined last").clone()
}

/// `(next xs)` tests the type of the cell and of its tail inline and reads
/// the tail at offset 24, keeping the core call as the slow path.
#[test]
fn next_of_a_cons_cell_reads_its_tail_inline() {
    let clif = next_clif("clojure_core__next");
    assert_eq!(clif.matches("uload8").count(), 2, "{clif}");
    assert!(clif.contains("+24"), "{clif}");
}

/// A function of another namespace with the same name is called as written.
#[test]
fn a_next_of_another_namespace_is_not_inlined() {
    let clif = next_clif("user__next");
    assert!(!clif.contains("uload8"), "{clif}");
}
