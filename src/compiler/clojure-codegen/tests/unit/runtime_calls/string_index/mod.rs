//! Unit tests for runtime_calls/string_index.rs: `nth` and `.charAt` of an
//! ASCII string read the byte inline and keep the general call (#1386).

use crate::runtime_imports::capture_clif;
use crate::{compile_program, CodegenOptions};
use clojure_analyzer::{Ast, Callee, FnMethod, Function, Prim, Program};

/// A stand-in for compiled-core `name`, returning its first parameter.
fn core_stub(name: &str, params: usize) -> Function {
    let params = (0..params).map(|index| format!("p{index}")).collect();
    let method = FnMethod::new(params, None, Ast::Local(0), None);
    Function::of_methods(name.to_owned(), vec![method], 2, false, None)
}

/// The CLIF text of `(let [s "Clojure"] body)`'s `main`, with `functions`.
fn main_clif(body: Ast, functions: Vec<Function>) -> String {
    let program = Program {
        functions,
        main_body: vec![Ast::Let {
            slots: vec![(0, Ast::Str("Clojure".to_owned()))],
            body: Box::new(body),
        }],
        main_local_count: 1,
        global_count: 0,
    };
    let (compiled, texts) = capture_clif(|| compile_program(&program, CodegenOptions::default()));
    compiled.expect("compiles");
    texts.last().expect("main is defined last").clone()
}

/// The receiver and index of `(nth s 2)` or `(.charAt s 2)`.
fn string_and_index() -> Vec<Ast> {
    vec![Ast::Local(0), Ast::Int(2)]
}

/// `(nth s i)` reads byte `i` of an ASCII string inline, besides the vector
/// path, and keeps `cljn_nth` for every other case.
#[test]
fn nth_reads_an_ascii_string_byte_inline() {
    let nth = Ast::call(Callee::Prim(Prim::Nth), string_and_index(), None);
    let clif = main_clif(nth, Vec::new());
    assert_eq!(clif.matches("uload8").count(), 1, "{clif}");
    // `cljn_set_args`, the cold shadow-stack growth, the string literal and
    // the slow `cljn_nth`: the inline path adds no call.
    assert_eq!(clif.matches(" call ").count(), 4, "{clif}");
}

/// `(.charAt s i)`, the compiled-core `__cljn-host-charAt-1`, reads the byte
/// inline and keeps the core call as its slow path.
#[test]
fn char_at_reads_an_ascii_string_byte_inline() {
    let name = "clojure_core____cljn-host-charAt-1";
    let char_at = Ast::call(Callee::Fn(name.to_owned()), string_and_index(), None);
    let clif = main_clif(char_at, vec![core_stub(name, 2)]);
    assert_eq!(clif.matches("uload8").count(), 1, "{clif}");
}

/// A function of another namespace with the same name is called as written.
#[test]
fn a_char_at_of_another_namespace_is_not_inlined() {
    let name = "user____cljn-host-charAt-1";
    let char_at = Ast::call(Callee::Fn(name.to_owned()), string_and_index(), None);
    let clif = main_clif(char_at, vec![core_stub(name, 2)]);
    assert!(!clif.contains("uload8"), "{clif}");
}
