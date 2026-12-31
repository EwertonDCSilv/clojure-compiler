//! Unit tests of the fixnum overflow checks in lib.rs (#1162): the fast
//! paths of `+`, `-`, `*`, `inc`, `dec` and of the promoting arithmetic test
//! the overflow flag of one tagged operation, not the fixnum range bounds.

use crate::runtime_imports::capture_clif;
use crate::{compile_program, CodegenOptions};
use clojure_analyzer::{Ast, Callee, FnMethod, Function, Prim, Program, QueryOp};

/// The CLIF text of `(defn f [x] expression)`, where `expression` reads the
/// parameter `x` as local 0, and the runtime symbols the program imports.
fn main_clif(expression: Ast) -> (String, Vec<String>) {
    let method = FnMethod::new(vec!["x".to_owned()], None, expression, None);
    let function = Function::of_methods("user__f".to_owned(), vec![method], 1, false, None);
    let program = Program {
        functions: vec![function],
        main_body: vec![Ast::Nil],
        main_local_count: 0,
        global_count: 0,
    };
    let (compiled, texts) = capture_clif(|| compile_program(&program, CodegenOptions::default()));
    let symbols = compiled.expect("compiles").runtime_symbols;
    (texts.first().expect("f is defined first").clone(), symbols)
}

fn prim(prim: Prim, args: Vec<Ast>) -> Ast {
    Ast::call(Callee::Prim(prim), args, None)
}

/// Asserts that `clif` checks overflow with `operation` and does not compare
/// a result with the fixnum bounds.
fn assert_overflow_flag(clif: &str, operation: &str) {
    assert!(clif.contains(operation), "no {operation}:\n{clif}");
    assert!(
        !clif.contains(" sge ") && !clif.contains(" sle "),
        "a fixnum range check remains:\n{clif}"
    );
}

#[test]
fn addition_and_subtraction_check_the_overflow_flag() {
    let x = || Ast::Local(0);
    let cases = [
        (prim(Prim::Add, vec![x(), Ast::Int(1)]), "sadd_overflow"),
        (prim(Prim::Sub, vec![x(), Ast::Int(1)]), "ssub_overflow"),
        (prim(Prim::Inc, vec![x()]), "sadd_overflow"),
        (prim(Prim::Dec, vec![x()]), "ssub_overflow"),
        (prim(Prim::UncheckedInc, vec![x()]), "sadd_overflow"),
    ];
    for (expression, operation) in cases {
        let (clif, _) = main_clif(expression);
        assert_overflow_flag(&clif, operation);
    }
}

#[test]
fn multiplication_checks_the_overflow_flag() {
    let (clif, _) = main_clif(prim(Prim::Mul, vec![Ast::Local(0), Ast::Int(5)]));
    assert_overflow_flag(&clif, "smul_overflow");
    assert!(!clif.contains("smulhi"), "{clif}");
}

/// `(+' x 1)`, `(-' x 1)` and `(*' x 5)` call `__cljn-promoting-arith`: two
/// fixnums take the flag-checked fast path and the runtime call promotes.
#[test]
fn promoting_arithmetic_has_a_fixnum_fast_path() {
    for (op, operation) in [
        (0, "sadd_overflow"),
        (1, "ssub_overflow"),
        (2, "smul_overflow"),
    ] {
        let arguments = vec![Ast::Int(op), Ast::Local(0), Ast::Int(5)];
        let call = prim(Prim::Query(QueryOp::PromotingArith), arguments);
        let (clif, symbols) = main_clif(call);
        assert_overflow_flag(&clif, operation);
        assert!(symbols
            .iter()
            .any(|symbol| symbol == "cljn_promoting_arith"));
    }
}

/// The `band` tag tests of `clif`, `x & 1`: the double path's pointer test
/// (#1181) masks with 7 and is not one.
fn tag_tests(clif: &str) -> usize {
    clif.lines()
        .filter(|line| line.contains("= band") && line.ends_with("= 1"))
        .count()
}

/// A constant fixnum operand is folded: `(- x 1)`, `(+ 1 x)` and `(< x 2)`
/// guard only `x`, with one tag test, and the sum uses the shifted constant;
/// `(* x 5)` multiplies by the constant payload, unshifted, after clearing
/// the tag of `x` with its one other `band`. The double path converts the
/// constant at compile time, so it tests no tag either (#1181).
#[test]
fn a_constant_operand_is_folded_into_the_fast_path() {
    let x = || Ast::Local(0);
    for expression in [
        prim(Prim::Sub, vec![x(), Ast::Int(1)]),
        prim(Prim::Add, vec![Ast::Int(1), x()]),
        prim(Prim::Lt, vec![x(), Ast::Int(2)]),
    ] {
        let (clif, _) = main_clif(expression);
        assert_eq!(tag_tests(&clif), 1, "{clif}");
        assert!(!clif.contains("iconst.i64 -2"), "{clif}");
    }
    let (clif, _) = main_clif(prim(Prim::Mul, vec![x(), Ast::Int(5)]));
    assert_eq!(tag_tests(&clif), 1, "{clif}");
    assert_eq!(clif.matches("iconst.i64 -2").count(), 1, "{clif}");
    assert!(!clif.contains("sshr"), "{clif}");
}
