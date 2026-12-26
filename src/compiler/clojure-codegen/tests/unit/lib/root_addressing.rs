//! Unit tests of the shadow-stack slot addresses in lib.rs (#509): a slot
//! address scales its index by a shift, which the target folds into a scaled
//! addressing mode, and a constant slot offset is the immediate of the store.

use crate::runtime_imports::capture_clif;
use crate::{compile_program, CodegenOptions};
use clojure_analyzer::{Ast, Callee, FnMethod, Function, Program};

/// The CLIF text of `(defn f [x y] (g y x))`, whose frame roots both
/// parameters and whose call to the generic entry of `g` spills two
/// arguments into `argv`.
fn two_root_call_clif() -> String {
    let parameters = vec!["x".to_owned(), "y".to_owned()];
    let call = Ast::call(
        Callee::Fn("user__g".to_owned()),
        vec![Ast::Local(1), Ast::Local(0)],
        None,
    );
    let caller = FnMethod::new(parameters.clone(), None, call, None);
    let callee = FnMethod::new(parameters, None, Ast::Local(0), None);
    let program = Program {
        functions: vec![
            Function::of_methods("user__f".to_owned(), vec![caller], 2, false, None),
            Function::of_methods("user__g".to_owned(), vec![callee], 2, false, None),
        ],
        main_body: vec![Ast::Nil],
        main_local_count: 0,
        global_count: 0,
    };
    let (compiled, texts) = capture_clif(|| compile_program(&program, CodegenOptions::default()));
    compiled.expect("compiles");
    texts.first().expect("f is defined first").clone()
}

/// #509: no slot address multiplies its index; every one shifts it by 3.
#[test]
fn slot_addresses_shift_the_index() {
    let clif = two_root_call_clif();
    assert!(
        !clif.contains("imul"),
        "a slot index is multiplied:\n{clif}"
    );
    assert!(clif.contains("ishl"), "{clif}");
}

/// #509: the second root of the frame is stored at offset 8 from the frame
/// base, not at an address computed from `base + 1`.
#[test]
fn constant_slot_offsets_are_store_immediates() {
    let clif = two_root_call_clif();
    let offset_stores = clif
        .lines()
        .filter(|line| line.contains("store") && line.trim_end().ends_with("+8"))
        .count();
    assert!(offset_stores >= 2, "{clif}");
}
