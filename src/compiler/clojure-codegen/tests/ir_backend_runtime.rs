//! Contract of the IR backend's runtime calls, heap constants, and globals
//! (#1445). Each module is lowered by `clojure-ir-lower` from a hand-built
//! analyzer program, so the backend compiles the IR the lowering emits:
//! - every primitive of the catalog compiles, and the object imports each
//!   runtime symbol its IR calls, except one the backend computes inline
//!   without a fallback, which it never imports;
//! - a runtime call that the ABI rejects is a diagnostic;
//! - the C harness `tests/c/ir_backend_runtime.c` runs constants, computed
//!   collection literals, lookups, `str`, and globals, also under GC stress,
//!   and the bounds and type errors are the runtime function's own;
//! - a function without root slots that loads a constant in only one branch
//!   leaves its caller's shadow stack intact on both paths (#1446).

#[allow(dead_code)]
mod ir_support;

use clojure_analyzer::{Ast, Callee, FnMethod, Function, Prim, Program};
use clojure_codegen::{compile_ir_module, CodegenOptions};
use clojure_ir::{Effects, FunctionBuilder, InstructionKind, Module, Representation, Terminator};
use clojure_ir_lower::{descriptor, lower_program, FastPath, PrimArity, PrimPath, PRIMITIVES};
use ir_support::{rejection, Harness};

/// `(defn name [a0 .. an] body)`.
fn defn(name: &str, count: usize, body: Ast) -> Function {
    let params = (0..count).map(|index| format!("a{index}")).collect();
    let method = FnMethod::new(params, None, body, None);
    Function::of_methods(name.to_owned(), vec![method], count as u32, false, None)
}

/// A program of `functions` with `globals` `def` globals and a nil `main`.
fn program(functions: Vec<Function>, globals: u32) -> Program {
    Program {
        functions,
        main_body: vec![Ast::Nil],
        main_local_count: 0,
        global_count: globals,
    }
}

/// The lowered module of `program`.
fn lowered(program: &Program) -> Module {
    lower_program(program).unwrap_or_else(|error| panic!("{error}"))
}

/// The primitive call `(prim args…)`.
fn prim(prim: Prim, args: Vec<Ast>) -> Ast {
    Ast::call(Callee::Prim(prim), args, None)
}

/// The keyword `:name`.
fn keyword(name: &str) -> Ast {
    Ast::Keyword(name.to_owned())
}

/// The functions the C harness calls, in its order.
fn runtime_program() -> Program {
    let local = Ast::Local;
    let functions = vec![
        defn("user__kw", 0, keyword("a")),
        defn(
            "user__vec",
            0,
            Ast::VecLit(vec![
                Ast::Int(1),
                keyword("a"),
                Ast::Str("s".into()),
                Ast::Float(2.5),
            ]),
        ),
        defn(
            "user__map",
            0,
            Ast::MapLit(vec![
                (keyword("a"), Ast::Int(1)),
                (Ast::Str("b".into()), Ast::VecLit(vec![Ast::Int(2)])),
            ]),
        ),
        defn(
            "user__set",
            0,
            Ast::SetLit(vec![keyword("a"), keyword("b")]),
        ),
        defn(
            "user__pair",
            1,
            Ast::VecLit(vec![
                local(0),
                Ast::MapLit(vec![(keyword("k"), local(0))]),
                Ast::SetLit(vec![local(0), keyword("s")]),
            ]),
        ),
        defn("user__get", 2, prim(Prim::Get, vec![local(0), local(1)])),
        defn("user__nth", 2, prim(Prim::Nth, vec![local(0), local(1)])),
        defn("user__count", 1, prim(Prim::Count, vec![local(0)])),
        defn(
            "user__str",
            1,
            prim(Prim::Str, vec![Ast::Str("n=".into()), local(0)]),
        ),
        defn(
            "user__def",
            1,
            Ast::DefGlobal {
                index: 0,
                value: Box::new(local(0)),
                span: None,
            },
        ),
        defn("user__read", 0, Ast::GlobalRef(0)),
        defn(
            "user__branch",
            1,
            Ast::If(
                Box::new(local(0)),
                Box::new(keyword("then")),
                Box::new(keyword("else")),
            ),
        ),
        defn(
            "user__conj2",
            3,
            prim(
                Prim::Conj,
                vec![prim(Prim::Conj, vec![local(0), local(1)]), local(2)],
            ),
        ),
    ];
    program(functions, 1)
}

#[test]
fn runtime_calls_constants_and_globals_run_through_the_c_harness() {
    let harness = Harness::build(&lowered(&runtime_program()), "ir_backend_runtime");
    harness.expect_ok("ir backend runtime: ok\n");
}

#[test]
fn bounds_and_type_errors_are_the_runtime_functions() {
    let harness = Harness::build(&lowered(&runtime_program()), "ir_backend_runtime");
    for error in ["nth-bounds", "count-type"] {
        let ir = harness.run(&[error], false);
        let runtime = harness.run(&[&format!("{error}-runtime")], false);
        assert!(!ir.status.success(), "{error}: the IR call fails");
        assert_eq!(
            ir.status.code(),
            runtime.status.code(),
            "{error}: exit status"
        );
        let stderr = String::from_utf8_lossy(&ir.stderr);
        assert!(!stderr.is_empty(), "{error}: a message");
        assert_eq!(stderr, String::from_utf8_lossy(&runtime.stderr), "{error}");
    }
}

/// Argument counts that exercise each symbol of `arity`.
fn sample_counts(arity: PrimArity) -> Vec<usize> {
    match arity {
        PrimArity::Exact(n) => vec![usize::from(n)],
        PrimArity::Either(a, b) => vec![usize::from(a), usize::from(b)],
        PrimArity::AtLeast(n) => vec![usize::from(n).max(2)],
        PrimArity::Even => vec![2],
        PrimArity::OddAtLeast3 => vec![3],
        PrimArity::Any => vec![2],
    }
}

/// Runtime symbols whose call the backend replaces by inline code with no
/// fallback, so the object never imports them: `nil?` compares with the nil
/// word (#1471).
const COMPUTED_INLINE: [&str; 1] = ["cljn_nilp"];

/// The runtime symbols the IR of `module` calls.
fn called_symbols(module: &Module) -> Vec<String> {
    let mut symbols = Vec::new();
    for function in &module.functions {
        for block in &function.blocks {
            for instruction in &block.instructions {
                if let InstructionKind::RuntimeCall { symbol, .. } = &instruction.kind {
                    symbols.push(symbol.clone());
                }
            }
        }
    }
    symbols
}

#[test]
fn every_primitive_compiles_and_imports_the_symbols_its_ir_calls() {
    let mut failures = Vec::new();
    for primitive in PRIMITIVES {
        let row = descriptor(primitive);
        if matches!(
            row.path,
            PrimPath::Inline {
                fast: FastPath::TypeTest,
                ..
            }
        ) {
            continue;
        }
        for count in sample_counts(row.arity) {
            let args = (0..count as u32).map(Ast::Local).collect();
            let module = lowered(&program(
                vec![defn("user__f", count, prim(primitive, args))],
                0,
            ));
            match compile_ir_module(&module, CodegenOptions::default()) {
                Ok(compiled) => {
                    let imported = compiled.object.runtime_symbols;
                    for symbol in called_symbols(&module) {
                        let inline = COMPUTED_INLINE.contains(&symbol.as_str());
                        if imported.contains(&symbol) == inline {
                            let state = if inline { "imported" } else { "not imported" };
                            failures.push(format!("{primitive:?}/{count}: {symbol} {state}"));
                        }
                    }
                }
                Err(errors) => failures.push(format!("{primitive:?}/{count}: {:?}", errors.items)),
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Every effect a runtime call may declare.
const EVERY_EFFECT: Effects = Effects::READS_STATE
    .union(Effects::WRITES_STATE)
    .union(Effects::MAY_ALLOCATE)
    .union(Effects::MAY_SAFEPOINT)
    .union(Effects::MAY_THROW)
    .union(Effects::MAY_PERFORM_IO);

/// A module of one function that calls `symbol` on `count` nil arguments and
/// returns nil.
fn calling_runtime(symbol: &str, count: usize) -> Module {
    let mut module = Module::default();
    let function = ir_support::function("ir_bad", 0, |builder: &mut FunctionBuilder, _| {
        let nil = builder.append(
            InstructionKind::Constant(clojure_ir::Constant::Nil),
            Representation::NilImmediate,
            Effects::none(),
            None,
        );
        let arguments = vec![nil; count];
        builder.append(
            InstructionKind::RuntimeCall {
                symbol: symbol.to_owned(),
                arguments,
            },
            Representation::UnknownTagged,
            EVERY_EFFECT,
            None,
        );
        builder.terminate(Terminator::Return(nil));
    });
    module.add_function(function);
    module
}

#[test]
fn a_runtime_call_the_abi_rejects_is_a_diagnostic() {
    assert_eq!(
        rejection(&calling_runtime("cljn_nao_existe", 0)),
        "ir_bad: símbolo de runtime desconhecido: cljn_nao_existe"
    );
    assert_eq!(
        rejection(&calling_runtime("cljn_count", 2)),
        "ir_bad: cljn_count recebe 2 argumentos, a ABI declara 1"
    );
}
