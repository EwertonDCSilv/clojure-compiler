//! Analyzer-AST adapter for the optional compiler-owned optimization IR.
//!
//! The first delivered slice lowers pure scalar islands to `clojure-ir`, runs
//! the verified local profile, and materializes proven constants back into the
//! analyzer program before the existing Cranelift lowering. Every AST variant is
//! traversed, while unsupported or effectful regions remain byte-for-byte
//! equivalent to the direct path. Full function CFG lowering remains tracked by
//! ADR-0014.
//!
//! [`optimize_for`] selects the direct or the optimized path from the
//! options. [`optimize_program`] orchestrates four independent passes, split
//! by responsibility and invariant: `scalar_lowering` (constant-folds pure
//! scalar islands through `clojure-ir`, recording them in a `dump` for
//! `--ir-dump` when one is attached), `escape`
//! (finds functions taken as a value, for `facts` to treat conservatively),
//! `facts` (an interprocedural fixed point proving which method parameters
//! are always called with a fixnum), and `specialization` (rewrites AST
//! primitive calls proven fixnum-only to their specialized form). Pass order
//! is fixed: scalar folding first, then fact inference (which depends on
//! `escape`), then specialization (applied both per-method with its proven
//! parameter environment, and once more over `main_body` with an empty one).

use crate::diagnostics::single;
use crate::{CodegenOptions, IrExperiment, IrOptimizationMode};
use clojure_analyzer::Program;
use clojure_diagnostics::{Diagnostic, Diagnostics};
use clojure_ir::Representation;
use std::collections::HashMap;

mod dump;
mod escape;
mod facts;
mod scalar_lowering;
mod specialization;

pub(crate) use dump::IrDump;
use facts::{infer_parameter_facts, method_environment};
#[cfg(test)]
use scalar_lowering::optimize_ast;
use scalar_lowering::ScalarFolder;
use specialization::{infer_representation, specialize_fixnums};

#[cfg(test)]
use clojure_analyzer::{Ast, Callee, Dispatch, Prim};

/// The program to lower under `options`: `None` keeps `program` as it is, the
/// direct path; with [`IrOptimizationMode::Safe`] it is a copy optimized by
/// [`optimize_program`], recording in `dump` when given.
///
/// # Errors
///
/// An IR experiment or a dump without the safe mode, and `E0120` if the
/// optimization IR fails verification.
pub(super) fn optimize_for(
    program: &Program,
    options: CodegenOptions,
    dump: Option<&mut IrDump>,
) -> Result<Option<Program>, Diagnostics> {
    if options.ir_optimization == IrOptimizationMode::Safe {
        return optimize_program(program, dump)
            .map(Some)
            .map_err(|diagnostic| {
                let mut diagnostics = Diagnostics::new();
                diagnostics.push(diagnostic);
                diagnostics
            });
    }
    if options.ir_experiment != IrExperiment::None {
        return Err(single("experimentos de IR requerem `--ir-opt safe`"));
    }
    if dump.is_some() {
        return Err(single("--ir-dump requer --ir-opt safe"));
    }
    Ok(None)
}

/// Clones and conservatively optimizes every expression in a program,
/// recording the scalar islands in `dump` when one is given.
pub(super) fn optimize_program(
    program: &Program,
    dump: Option<&mut IrDump>,
) -> Result<Program, Diagnostic> {
    let mut optimized = program.clone();
    fold_scalars(&mut optimized, dump)?;

    let (parameter_facts, directly_called_methods) = infer_parameter_facts(&optimized);
    for function in &mut optimized.functions {
        for (method_index, method) in function.methods.iter_mut().enumerate() {
            let method_id = (function.name.clone(), method_index);
            let environment = method_environment(&parameter_facts, &function.name, method_index);
            method.optimization.proven_fixnum_params = environment
                .iter()
                .filter_map(|(slot, representation)| {
                    (*slot < method.params.len() as u32)
                        .then_some((*slot as usize, *representation))
                })
                .fold(
                    vec![false; method.params.len()],
                    |mut parameters, (slot, representation)| {
                        parameters[slot] = representation == Representation::FixnumTagged;
                        parameters
                    },
                );
            method.body = specialize_fixnums(method.body.clone(), &environment);
            method.optimization.proven_fixnum_return =
                infer_representation(&method.body, &environment) == Representation::FixnumTagged;
            method.optimization.specialized_fixnum_abi = method.rest.is_none()
                && directly_called_methods.contains(&method_id)
                && method
                    .optimization
                    .proven_fixnum_params
                    .iter()
                    .all(|proven| *proven)
                && method.optimization.proven_fixnum_return;
        }
    }
    optimized.main_body = optimized
        .main_body
        .into_iter()
        .map(|expression| specialize_fixnums(expression, &HashMap::new()))
        .collect();
    Ok(optimized)
}

/// Constant-folds the scalar islands of every method, then of the top-level
/// code, recording those of the functions `dump` selects.
fn fold_scalars(program: &mut Program, mut dump: Option<&mut IrDump>) -> Result<(), Diagnostic> {
    for function in &mut program.functions {
        let name = function.name.as_str();
        for (index, method) in function.methods.iter_mut().enumerate() {
            let dump = dump.as_deref_mut().filter(|dump| dump.selects(Some(name)));
            let mut folder = ScalarFolder::new(dump, format!("function {name} method {index}"));
            method.body = folder.fold(method.body.clone())?;
        }
    }
    let dump = dump.filter(|dump| dump.selects(None));
    let mut folder = ScalarFolder::new(dump, "main".to_owned());
    program.main_body = std::mem::take(&mut program.main_body)
        .into_iter()
        .map(|expression| folder.fold(expression))
        .collect::<Result<_, _>>()?;
    Ok(())
}

#[cfg(test)]
#[path = "../tests/unit/ir_adapter/mod.rs"]
mod tests;
