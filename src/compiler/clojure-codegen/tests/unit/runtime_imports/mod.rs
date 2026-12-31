//! Unit tests for runtime_imports.rs: a compiled object reports the runtime
//! symbols its functions call, and only those.

use crate::{compile_program, CodegenOptions};
use clojure_analyzer::{Ast, Callee, Prim, Program, QueryOp};

fn runtime_symbols(main_body: Vec<Ast>) -> Vec<String> {
    let program = Program {
        functions: Vec::new(),
        main_body,
        main_local_count: 0,
        global_count: 0,
    };
    compile_program(&program, CodegenOptions::default())
        .expect("should compile")
        .runtime_symbols
}

fn math_call() -> Ast {
    Ast::Call {
        span: None,
        callee: Callee::Prim(Prim::Query(QueryOp::Math)),
        args: vec![Ast::Int(0), Ast::Float(2.0), Ast::Float(0.0)],
    }
}

#[test]
fn the_imports_are_sorted_runtime_symbols_without_local_definitions() {
    let symbols = runtime_symbols(vec![Ast::Str("text".into())]);
    assert!(!symbols.is_empty());
    assert!(symbols.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(!symbols
        .iter()
        .any(|symbol| symbol == "main" || symbol.starts_with("str")));
}

#[test]
fn a_runtime_call_is_recorded_only_where_the_program_makes_it() {
    let plain = runtime_symbols(vec![Ast::Int(1)]);
    let math = runtime_symbols(vec![math_call()]);
    assert!(!plain.contains(&"cljn_math".to_owned()));
    assert!(math.contains(&"cljn_math".to_owned()));
}

#[test]
fn declared_but_unused_runtime_entries_are_not_imports() {
    // declare_runtime declares every entry point in every object.
    let symbols = runtime_symbols(vec![Ast::Int(1)]);
    assert!(!symbols.contains(&"cljn_process_control".to_owned()));
}
