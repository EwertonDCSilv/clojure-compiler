//! Cross-check of the backend-neutral primitive catalog of `clojure-ir-lower`
//! (#500, D45) against this backend: every runtime symbol a row names is in
//! `runtime/abi.tsv` with the row's arity and at least its GC effects, the
//! result facts match the ones the direct path uses, and compiling each
//! primitive imports a symbol its row names. The IR lowering of every
//! primitive call and computed collection literal (#1435), record, and
//! registration (#504) satisfies the ABI.

use super::AbiRuntimeTable;
use crate::value::{prim_fixnum_result, prim_imm_result};
use crate::{compile_program, CodegenOptions};
use clojure_analyzer::{Ast, Callee, FnMethod, Function, Prim, Program};
use clojure_ir::{verify_runtime_calls, RuntimeTable};
use clojure_ir_lower::{
    descriptor, lower_program, FastPath, PrimArity, PrimPath, PrimResult, PRIMITIVES,
};

#[test]
fn every_catalog_symbol_is_in_the_abi_with_its_effects() {
    let table = AbiRuntimeTable::shared();
    let mut failures = Vec::new();
    for prim in PRIMITIVES {
        let row = descriptor(prim);
        for symbol in row.path.symbols() {
            let Some(abi) = table.descriptor(symbol) else {
                panic!("{prim:?}: {symbol} is not in runtime/abi.tsv");
            };
            if !row.effects.contains(abi.minimum) {
                failures.push(format!(
                    "{prim:?}: effects 0x{:02x} lack the minimum 0x{:02x} of {symbol}",
                    row.effects.bits(),
                    abi.minimum.bits()
                ));
            }
        }
        let calls: Vec<(u8, &str)> = match row.path {
            PrimPath::Runtime(symbol) => match row.arity {
                PrimArity::Exact(n) => vec![(n, symbol)],
                other => panic!("{prim:?}: a runtime row needs an exact arity, not {other:?}"),
            },
            PrimPath::ByArity(choices) => choices.to_vec(),
            _ => Vec::new(),
        };
        for (arity, symbol) in calls {
            let abi = table.descriptor(symbol).map(|abi| abi.arity);
            assert_eq!(
                abi,
                Some(usize::from(arity)),
                "{prim:?}: C arity of {symbol}"
            );
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn result_facts_match_the_direct_path() {
    for prim in PRIMITIVES {
        let result = descriptor(prim).result;
        assert_eq!(
            prim_fixnum_result(prim),
            result == PrimResult::Fixnum,
            "{prim:?}"
        );
        assert_eq!(
            prim_imm_result(prim),
            result != PrimResult::Value,
            "{prim:?}"
        );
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

/// `(defn user__f [a0 .. an] (prim a0 .. an))`.
fn calling(prim: Prim, count: usize) -> Program {
    let args = (0..count as u32).map(Ast::Local).collect();
    returning(Ast::call(Callee::Prim(prim), args, None), count)
}

/// `(defn user__f [a0 .. an] body)`.
fn returning(body: Ast, count: usize) -> Program {
    let params = (0..count).map(|index| format!("a{index}")).collect();
    let method = FnMethod::new(params, None, body, None);
    let function = Function::of_methods(
        "user__f".to_owned(),
        vec![method],
        count as u32,
        false,
        None,
    );
    Program {
        functions: vec![function],
        main_body: vec![Ast::Nil],
        main_local_count: 0,
        global_count: 0,
    }
}

/// The runtime symbols the object of [`calling`] `prim` imports, or the
/// diagnostics when it does not compile.
fn imports_of(prim: Prim, count: usize) -> Result<Vec<String>, String> {
    compile_program(&calling(prim, count), CodegenOptions::default())
        .map(|object| object.runtime_symbols)
        .map_err(|errors| format!("{:?}", errors.items))
}

#[test]
fn compiling_each_primitive_imports_a_symbol_of_its_row() {
    let baseline = imports_of(Prim::Not, 1).expect("baseline compiles");
    let mut failures = Vec::new();
    for prim in PRIMITIVES {
        let row = descriptor(prim);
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
            let imported = match imports_of(prim, count) {
                Ok(imported) => imported,
                Err(error) => {
                    failures.push(format!("{prim:?}/{count}: não compila: {error}"));
                    continue;
                }
            };
            let expected: Vec<&str> = match row.path {
                PrimPath::ByArity(choices) => choices
                    .iter()
                    .filter(|(n, _)| usize::from(*n) == count)
                    .map(|(_, symbol)| *symbol)
                    .collect(),
                path => path.symbols(),
            };
            let new = imported.iter().any(|symbol| {
                expected.contains(&symbol.as_str()) && (symbol != "cljn_not" || prim == Prim::Not)
            });
            if !new {
                let extra: Vec<_> = imported.iter().filter(|s| !baseline.contains(s)).collect();
                failures.push(format!(
                    "{prim:?}/{count}: espera {expected:?}, importa {extra:?}"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Checks every runtime call of the lowering of `program` against the ABI;
/// a program the lowering does not support yet is skipped, as
/// `clojure-ir-lower` tests those.
fn check_lowered_calls(program: &Program, case: &str) {
    let Ok(module) = lower_program(program) else {
        return;
    };
    for function in &module.functions {
        verify_runtime_calls(function, AbiRuntimeTable::shared())
            .unwrap_or_else(|error| panic!("{case}: {error}"));
    }
}

#[test]
fn every_lowered_primitive_call_satisfies_the_abi() {
    for prim in PRIMITIVES {
        let arity = descriptor(prim).arity;
        let mut counts = sample_counts(arity);
        counts.extend([0, 1, 3, 5].into_iter().filter(|n| arity.accepts(*n)));
        for count in counts {
            check_lowered_calls(&calling(prim, count), &format!("{prim:?}/{count}"));
        }
    }
    let item = || Ast::Local(0);
    for literal in [
        Ast::VecLit(vec![item(), Ast::Int(2)]),
        Ast::SetLit(vec![item(), Ast::Int(2)]),
        Ast::MapLit(vec![(item(), Ast::Int(2))]),
    ] {
        let case = format!("{literal:?}");
        check_lowered_calls(&returning(literal, 1), &case);
    }
}

#[test]
fn lowered_records_and_registrations_satisfy_the_abi() {
    let local = || Box::new(Ast::Local(0));
    for body in [
        Ast::MakeRecord {
            type_name: "R".into(),
            fields: vec![("a".into(), Ast::Local(0)), ("b".into(), Ast::Int(2))],
        },
        Ast::RegisterMethod {
            method_id: 3,
            key: Box::new(Ast::Keyword("k".into())),
            impl_fn: local(),
        },
        Ast::RegisterMulti {
            method_id: 4,
            dispatch_fn: local(),
        },
    ] {
        let case = format!("{body:?}");
        let program = returning(body, 1);
        assert!(lower_program(&program).is_ok(), "{case} lowers");
        check_lowered_calls(&program, &case);
    }
}
