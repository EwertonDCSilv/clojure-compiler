//! Unit tests for callables.rs: a call of a function value reads its code
//! inline and calls `cljn_as_fn` only for another callable (#1180).

use crate::runtime_imports::capture_clif;
use crate::{compile_program, CodegenOptions};
use clojure_analyzer::{Ast, Program};

/// The CLIF text of `main` for `(let [f 5] (f 1))`.
fn call_value_clif() -> String {
    let call = Ast::CallValue {
        span: None,
        f: Box::new(Ast::Local(0)),
        args: vec![Ast::Int(1)],
    };
    let program = Program {
        functions: Vec::new(),
        main_body: vec![Ast::Let {
            slots: vec![(0, Ast::Int(5))],
            body: Box::new(call),
        }],
        main_local_count: 1,
        global_count: 0,
    };
    let (compiled, texts) = capture_clif(|| compile_program(&program, CodegenOptions::default()));
    compiled.expect("compiles");
    texts.last().expect("main is defined last").clone()
}

/// The callee's type byte is tested inline and its entry is loaded from
/// `Fn.code` at offset 16, without a call of `cljn_fn_code`.
#[test]
fn a_function_value_is_called_through_its_code_field() {
    let clif = call_value_clif();
    assert_eq!(clif.matches("uload8").count(), 1, "{clif}");
    assert!(clif.contains("+16"), "{clif}");
    assert_eq!(clif.matches("call_indirect").count(), 1, "{clif}");
}
