//! Unit tests for runtime_calls/branch_conditions.rs: the test of an `if`
//! branches on the flag of its comparison, without a `true`/`false` value.

use crate::runtime_imports::capture_clif;
use crate::{compile_program, CodegenOptions};
use clojure_analyzer::{Ast, Callee, FnMethod, Function, Prim, Program, QueryOp};

/// `(let [x 3] (if test 1 2))`, with `test` reading the local `x`, and the
/// compiled-core stand-ins `functions` that `test` calls.
fn if_on_local(test: Ast, functions: Vec<Function>) -> Program {
    let branch = Ast::If(Box::new(test), Box::new(Ast::Int(1)), Box::new(Ast::Int(2)));
    Program {
        functions,
        main_body: vec![Ast::Let {
            slots: vec![(0, Ast::Int(3))],
            body: Box::new(branch),
        }],
        main_local_count: 1,
        global_count: 0,
    }
}

fn call(callee: Callee, args: Vec<Ast>) -> Ast {
    Ast::call(callee, args, None)
}

fn prim(prim: Prim, args: Vec<Ast>) -> Ast {
    call(Callee::Prim(prim), args)
}

/// A stand-in for compiled-core `name` with `params` parameters.
fn core_stub(name: &str, params: usize) -> Function {
    let params = (0..params).map(|index| format!("p{index}")).collect();
    let method = FnMethod::new(params, None, Ast::Local(0), None);
    Function::of_methods(name.to_owned(), vec![method], 2, false, None)
}

/// The CLIF text of `main` and the runtime symbols the program imports.
fn main_clif(program: &Program) -> (String, Vec<String>) {
    let (compiled, texts) = capture_clif(|| compile_program(program, CodegenOptions::default()));
    let compiled = compiled.expect("compiles");
    let main = texts.last().expect("main is defined last").clone();
    (main, compiled.runtime_symbols)
}

/// The test materializes no boolean, no `select` of `true` or `false`, and
/// does not ask `cljn_truthy` about a returned value.
fn assert_branches_on_flag(clif: &str, symbols: &[String]) {
    assert!(
        !clif.contains("select"),
        "a boolean is materialized:\n{clif}"
    );
    assert!(
        !symbols.iter().any(|symbol| symbol == "cljn_truthy"),
        "{symbols:?}"
    );
}

/// #1161: `(if (< x 10) …)` branches on `icmp slt` in the fixnum path and
/// on the result of `cljn_lt` in the slow path.
#[test]
fn a_numeric_comparison_test_branches_on_its_flag() {
    let test = prim(Prim::Lt, vec![Ast::Local(0), Ast::Int(10)]);
    let (clif, symbols) = main_clif(&if_on_local(test, Vec::new()));
    assert_branches_on_flag(&clif, &symbols);
    assert!(clif.contains(" slt "), "{clif}");
    assert!(symbols.iter().any(|symbol| symbol == "cljn_lt"));
}

/// A comparison proven fixnum by the IR has no slow path either.
#[test]
fn a_proven_fixnum_comparison_test_branches_on_its_flag() {
    for comparison in [Prim::Le, Prim::Gt, Prim::Ge, Prim::Eq] {
        let test = call(
            Callee::ProvenFixnumPrim(comparison),
            vec![Ast::Local(0), Ast::Int(10)],
        );
        let (clif, symbols) = main_clif(&if_on_local(test, Vec::new()));
        assert_branches_on_flag(&clif, &symbols);
    }
}

/// `not` swaps the branches and `nil?` compares with `nil`, without calling
/// `cljn_not` or `cljn_nilp`.
#[test]
fn not_and_nil_tests_branch_without_a_runtime_call() {
    let test = prim(Prim::Not, vec![prim(Prim::NilP, vec![Ast::Local(0)])]);
    let (clif, symbols) = main_clif(&if_on_local(test, Vec::new()));
    assert_branches_on_flag(&clif, &symbols);
    let called = |name: &str| symbols.iter().any(|symbol| symbol == name);
    assert!(!called("cljn_not") && !called("cljn_nilp"), "{symbols:?}");
}

/// `identical?` branches on the word comparison; only a pair of different
/// words asks `cljn_identical`, for two handles of one Java object.
#[test]
fn an_identical_test_branches_on_the_word_comparison() {
    let test = prim(
        Prim::Query(QueryOp::Identical),
        vec![Ast::Local(0), Ast::Int(3)],
    );
    let (clif, symbols) = main_clif(&if_on_local(test, Vec::new()));
    assert_branches_on_flag(&clif, &symbols);
    assert!(symbols.iter().any(|symbol| symbol == "cljn_identical"));
}

/// The compiled-core predicates `pos?`, `neg?`, `==`, `some?`, `true?`,
/// `false?`, `zero?`, `even?`, `odd?`, `integer?` and `reduced?` in a test
/// branch on their flag, keeping the call of the numeric ones for a
/// non-fixnum operand.
#[test]
fn core_predicate_tests_branch_on_their_flag() {
    for (name, params) in [
        ("pos?", 1),
        ("neg?", 1),
        ("==", 2),
        ("some?", 1),
        ("true?", 1),
        ("false?", 1),
        ("zero?", 1),
        ("even?", 1),
        ("odd?", 1),
        ("integer?", 1),
        ("reduced?", 1),
    ] {
        let linkage = format!("clojure_core__{name}");
        let args = vec![Ast::Local(0); params];
        let test = call(Callee::Fn(linkage.clone()), args);
        let program = if_on_local(test, vec![core_stub(&linkage, params)]);
        let (clif, symbols) = main_clif(&program);
        assert_branches_on_flag(&clif, &symbols);
    }
}

/// The expansion of `(and (< x 10) (> x 0))`, `(let [g (< x 10)] (if g (> x
/// 0) g))`, and of the matching `or` jump on both comparison flags, with no
/// boolean bound to `g` or tested again.
#[test]
fn and_and_or_of_flag_tests_jump_on_their_flags() {
    let less = prim(Prim::Lt, vec![Ast::Local(0), Ast::Int(10)]);
    let more = prim(Prim::Gt, vec![Ast::Local(0), Ast::Int(0)]);
    let and = Ast::If(
        Box::new(Ast::Local(1)),
        Box::new(more.clone()),
        Box::new(Ast::Local(1)),
    );
    let or = Ast::If(
        Box::new(Ast::Local(1)),
        Box::new(Ast::Local(1)),
        Box::new(more),
    );
    for body in [and, or] {
        let test = Ast::Let {
            slots: vec![(1, less.clone())],
            body: Box::new(body),
        };
        let mut program = if_on_local(test, Vec::new());
        program.main_local_count = 2;
        let (clif, symbols) = main_clif(&program);
        assert_branches_on_flag(&clif, &symbols);
        assert_eq!(clif.matches("brif").count(), 2 + 2 + 2 + 1, "{clif}");
    }
}
