//! Cross-check of the backend-neutral primitive catalog of `clojure-ir-lower`
//! (#500, D45) against this backend: every runtime symbol a row names is in
//! `runtime/abi.tsv` with the row's arity and at least its GC effects, the
//! result facts match the ones the direct path uses, and compiling each
//! primitive imports a symbol its row names.

use super::AbiRuntimeTable;
use crate::value::{prim_fixnum_result, prim_imm_result};
use crate::{compile_program, CodegenOptions};
use clojure_analyzer::{Ast, Callee, FnMethod, Function, Prim, Program};
use clojure_ir::RuntimeTable;
use clojure_ir_lower::{descriptor, FastPath, PrimArity, PrimPath, PrimResult, PRIMITIVES};

#[test]
fn every_catalog_symbol_is_in_the_abi_with_its_effects() {
    let table = AbiRuntimeTable::shared();
    for prim in PRIMITIVES {
        let row = descriptor(prim);
        for symbol in row.path.symbols() {
            let Some(abi) = table.descriptor(symbol) else {
                panic!("{prim:?}: {symbol} is not in runtime/abi.tsv");
            };
            assert!(
                row.effects.contains(abi.minimum),
                "{prim:?}: effects 0x{:02x} lack the minimum 0x{:02x} of {symbol}",
                row.effects.bits(),
                abi.minimum.bits()
            );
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

/// The runtime symbols the object of `(defn user__f [a0 .. an] (prim a0 .. an))`
/// imports, or the diagnostics when it does not compile.
fn imports_of(prim: Prim, count: usize) -> Result<Vec<String>, String> {
    let params = (0..count).map(|index| format!("a{index}")).collect();
    let args = (0..count as u32).map(Ast::Local).collect();
    let body = Ast::call(Callee::Prim(prim), args, None);
    let method = FnMethod::new(params, None, body, None);
    let function = Function::of_methods(
        "user__f".to_owned(),
        vec![method],
        count as u32,
        false,
        None,
    );
    let program = Program {
        functions: vec![function],
        main_body: vec![Ast::Nil],
        main_local_count: 0,
        global_count: 0,
    };
    compile_program(&program, CodegenOptions::default())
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
