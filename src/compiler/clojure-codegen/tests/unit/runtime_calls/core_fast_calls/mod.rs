//! Unit tests for runtime_calls/core_fast_calls.rs.

use super::*;
use crate::runtime_imports::capture_clif;
use crate::{compile_object_with_options_and_stats, compile_program, CodegenOptions};
use clojure_analyzer::{Callee, FnMethod, Function, Program};

/// Only the fixed arities of the listed core functions have a fast path;
/// another arity, namespace or name keeps the ordinary call.
#[test]
fn the_fast_operations_are_the_fixed_arities_of_core_functions() {
    assert_eq!(
        core_fast_op("clojure_core__bit-and", 2),
        Some(CoreFastOp::BitAnd)
    );
    assert_eq!(
        core_fast_op("clojure_core__bit-not", 1),
        Some(CoreFastOp::BitNot)
    );
    assert_eq!(
        core_fast_op("clojure_core__unsigned-bit-shift-right", 2),
        Some(CoreFastOp::UnsignedShiftRight)
    );
    assert_eq!(core_fast_op("clojure_core__pos?", 1), Some(CoreFastOp::Pos));
    assert_eq!(core_fast_op("clojure_core__==", 2), Some(CoreFastOp::NumEq));
    assert_eq!(
        core_fast_op("clojure_core__zero?", 1),
        Some(CoreFastOp::Zero)
    );
    assert_eq!(
        core_fast_op("clojure_core__even?", 1),
        Some(CoreFastOp::Even)
    );
    assert_eq!(core_fast_op("clojure_core__odd?", 1), Some(CoreFastOp::Odd));
    assert_eq!(
        core_fast_op("clojure_core__integer?", 1),
        Some(CoreFastOp::IsInteger)
    );
    assert_eq!(
        core_fast_op("clojure_core__reduced?", 1),
        Some(CoreFastOp::IsReduced)
    );
    assert_eq!(core_fast_op("clojure_core__zero?", 2), None);
    assert_eq!(core_fast_op("clojure_core__bit-and", 3), None);
    assert_eq!(core_fast_op("clojure_core__==", 1), None);
    assert_eq!(core_fast_op("user__bit-and", 2), None);
    assert_eq!(core_fast_op("clojure_core__bit-test", 2), None);
}

/// A stand-in for compiled-core `name`, returning its first parameter.
fn core_stub(name: &str, params: usize) -> Function {
    let params = (0..params).map(|index| format!("p{index}")).collect();
    let method = FnMethod::new(params, None, Ast::Local(0), None);
    Function::of_methods(name.to_owned(), vec![method], 2, false, None)
}

/// #1160: `(bit-and i 7)` gets the inline fast path, not a generic call; the
/// slow path keeps the call for a boxed Long or a non-integer.
#[test]
fn a_call_to_core_bit_and_is_inlined() {
    let name = "clojure_core__bit-and";
    let program = Program {
        functions: vec![core_stub(name, 2)],
        main_body: vec![Ast::Let {
            slots: vec![(0, Ast::Int(12))],
            body: Box::new(Ast::call(
                Callee::Fn(name.to_owned()),
                vec![Ast::Local(0), Ast::Int(7)],
                None,
            )),
        }],
        main_local_count: 1,
        global_count: 0,
    };
    let (_, stats) = compile_object_with_options_and_stats(&program, CodegenOptions::default())
        .expect("compiles");
    assert_eq!(stats.inline_core_calls, 1);
    assert_eq!(stats.generic_direct_calls, 0);
}

/// Every fast operation lowers, with or without a range check, and each call
/// keeps its slow path.
#[test]
fn every_fast_operation_compiles() {
    let names = [
        ("bit-and", 2),
        ("bit-or", 2),
        ("bit-xor", 2),
        ("bit-and-not", 2),
        ("bit-not", 1),
        ("bit-shift-left", 2),
        ("bit-shift-right", 2),
        ("unsigned-bit-shift-right", 2),
        ("pos?", 1),
        ("neg?", 1),
        ("==", 2),
        ("zero?", 1),
        ("even?", 1),
        ("odd?", 1),
        ("integer?", 1),
        ("reduced?", 1),
    ];
    let functions: Vec<Function> = names
        .iter()
        .map(|(name, arity)| core_stub(&format!("clojure_core__{name}"), *arity))
        .collect();
    let calls = names
        .iter()
        .map(|(name, arity)| {
            let args = (0..*arity).map(|_| Ast::Local(0)).collect();
            Ast::call(Callee::Fn(format!("clojure_core__{name}")), args, None)
        })
        .collect();
    let program = Program {
        functions,
        main_body: vec![Ast::Let {
            slots: vec![(0, Ast::Int(5))],
            body: Box::new(Ast::Do(calls)),
        }],
        main_local_count: 1,
        global_count: 0,
    };
    let (_, stats) = compile_object_with_options_and_stats(&program, CodegenOptions::default())
        .expect("compiles");
    assert_eq!(stats.inline_core_calls, names.len() as u64);
    assert_eq!(stats.generic_direct_calls, 0);
}

/// The CLIF text of `(let [x 5] body)`'s `main`, with the compiled-core
/// stand-ins `functions`.
fn main_clif(body: Ast, functions: Vec<Function>) -> String {
    let program = Program {
        functions,
        main_body: vec![Ast::Let {
            slots: vec![(0, Ast::Int(5))],
            body: Box::new(body),
        }],
        main_local_count: 1,
        global_count: 0,
    };
    let (compiled, texts) = capture_clif(|| compile_program(&program, CodegenOptions::default()));
    compiled.expect("compiles");
    texts.last().expect("main is defined last").clone()
}

/// #1380: `some?`, `true?` and `false?` as a value compare their operand with
/// one word and call nothing: `main` makes as many calls as when it returns
/// the operand itself.
#[test]
fn total_core_predicates_as_a_value_call_nothing() {
    let calls = |clif: &str| clif.matches(" call ").count();
    let plain = calls(&main_clif(Ast::Local(0), Vec::new()));
    for name in ["some?", "true?", "false?"] {
        let linkage = format!("clojure_core__{name}");
        let test = Ast::call(Callee::Fn(linkage.clone()), vec![Ast::Local(0)], None);
        let clif = main_clif(test, vec![core_stub(&linkage, 1)]);
        assert_eq!(calls(&clif), plain, "{name}:\n{clif}");
        assert!(clif.contains("select"), "{name}:\n{clif}");
    }
}

/// #1180: `(reduced? x)` tests the type byte of a heap operand inline, so
/// only a host object, the class of a `Reduced`, calls the core; as a value
/// and as the test of an `if`.
#[test]
fn reduced_tests_the_host_type_inline() {
    let name = "clojure_core__reduced?";
    let test = || Ast::call(Callee::Fn(name.to_owned()), vec![Ast::Local(0)], None);
    let value = main_clif(test(), vec![core_stub(name, 1)]);
    assert_eq!(value.matches("uload8").count(), 1, "{value}");
    let branch = Ast::If(
        Box::new(test()),
        Box::new(Ast::Int(1)),
        Box::new(Ast::Int(2)),
    );
    let branch = main_clif(branch, vec![core_stub(name, 1)]);
    assert_eq!(branch.matches("uload8").count(), 1, "{branch}");
}
