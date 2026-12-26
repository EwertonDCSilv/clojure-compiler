//! Lowering of analyzer functions and `main` into IR functions (D35).
//!
//! A function's entry takes `self` and ends in `ArityDispatch`; each method
//! block forwards its arguments to a header block whose parameters bind the
//! method's slots, so a method `recur` re-enters the header, not the dispatch.
//! Parameters occupy slots `0..n`, then the rest sequence. Lambdas (captures,
//! closures) belong to #501 and protocol or multimethod stubs to #504; the
//! ADR-0015 private entry is an optimization of #501, and the generic entry
//! lowered here stays valid without it.

use crate::error::{LowerError, LowerErrorKind};
use crate::expression::Lowerer;
use clojure_analyzer::{Ast, Dispatch, FnMethod, Function as AstFunction};
use clojure_ir::{
    Arity, Constant, Effects, Function, InstructionKind, MethodEntry, Module, Representation,
    Terminator,
};

/// Lowers `function` into one tagged IR function.
///
/// # Errors
///
/// A lambda, a dispatch stub, or the first unsupported construct of a body.
pub(crate) fn lower_function(
    function: &AstFunction,
    module: &mut Module,
) -> Result<Function, LowerError> {
    let mut lowerer = Lowerer::new(&function.name, function.span, module);
    let not_yet = match function.dispatch {
        _ if function.is_lambda => Some(("lambda", 501)),
        Dispatch::None => None,
        Dispatch::Protocol { .. } => Some(("stub de protocolo", 504)),
        Dispatch::Multi { .. } => Some(("stub de multimétodo", 504)),
    };
    if let Some((construct, owner)) = not_yet {
        return Err(lowerer.error(LowerErrorKind::Unsupported { construct, owner }));
    }
    lowerer
        .builder
        .add_entry_parameter(Representation::CallableTagged);
    let entries: Vec<MethodEntry> = function
        .methods
        .iter()
        .map(|method| {
            let arity = Arity {
                fixed: method.params.len() as u32,
                variadic: method.rest.is_some(),
            };
            let target = lowerer.builder.create_method_block(arity);
            MethodEntry { arity, target }
        })
        .collect();
    lowerer
        .builder
        .terminate(Terminator::ArityDispatch(entries.clone()));
    for (method, entry) in function.methods.iter().zip(&entries) {
        lower_method(&mut lowerer, method, entry)?;
    }
    Ok(lowerer.builder.finish())
}

/// Lowers one method body behind the header that its block enters.
fn lower_method(
    lowerer: &mut Lowerer<'_>,
    method: &FnMethod,
    entry: &MethodEntry,
) -> Result<(), LowerError> {
    lowerer.builder.switch_to_block(entry.target);
    let arguments = lowerer.builder.parameters(entry.target);
    let header = lowerer
        .builder
        .create_block(&vec![Representation::UnknownTagged; arguments.len()]);
    let slots = (0..arguments.len() as u32).collect();
    lowerer.builder.terminate(Terminator::Branch {
        target: header,
        arguments,
    });
    lowerer.builder.switch_to_block(header);
    if let Some(value) = lowerer.recur_body(header, slots, &method.body)? {
        lowerer.builder.terminate(Terminator::Return(value));
    }
    Ok(())
}

/// Lowers the top-level forms into `main`: each form in order, results
/// discarded, then `nil`, as the direct path discards every top-level value.
///
/// # Errors
///
/// The first unsupported construct or invalid form.
pub(crate) fn lower_main(body: &[Ast], module: &mut Module) -> Result<Function, LowerError> {
    let mut lowerer = Lowerer::new("main", None, module);
    for form in body {
        if lowerer.expression(form)?.is_none() {
            return Ok(lowerer.builder.finish());
        }
    }
    let nil = lowerer.builder.append(
        InstructionKind::Constant(Constant::Nil),
        Representation::NilImmediate,
        Effects::none(),
        None,
    );
    lowerer.builder.terminate(Terminator::Return(nil));
    Ok(lowerer.builder.finish())
}
