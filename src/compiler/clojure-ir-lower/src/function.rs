//! Lowering of analyzer functions and `main` into IR functions (D35).
//!
//! A function's entry takes `self` and ends in `ArityDispatch`; each method
//! block forwards its arguments to a header block whose parameters bind the
//! method's slots, so a method `recur` re-enters the header, not the dispatch.
//! Parameters occupy slots `0..n`, then the rest sequence, which the generic
//! entry builds (D48). A lambda's `self` is the closure whose captures its
//! body reads (#501). A protocol-method or multimethod stub has only its
//! entry, which ends in `ForwardDispatch` to the runtime dispatcher (#504). No
//! ADR-0015 private entry is chosen: the generic entry lowered here is valid
//! for every caller.

use crate::error::LowerError;
use crate::expression::Lowerer;
use crate::linkage::Linkage;
use clojure_analyzer::{Ast, Dispatch, FnMethod, Function as AstFunction};
use clojure_ir::{
    Arity, Constant, DispatchTarget, Effects, Function, InstructionKind, MethodEntry, Module,
    Representation, Terminator,
};

/// Lowers `function` into one tagged IR function.
///
/// # Errors
///
/// A dispatch stub, or the first unsupported construct of a body.
pub(crate) fn lower_function(
    function: &AstFunction,
    module: &mut Module,
    linkage: &mut Linkage,
) -> Result<Function, LowerError> {
    let mut lowerer = Lowerer::new(&function.name, function.span, module, linkage);
    let this = lowerer
        .builder
        .add_entry_parameter(Representation::CallableTagged);
    if let Some(target) = dispatch_target(&function.dispatch) {
        lowerer
            .builder
            .terminate(Terminator::ForwardDispatch(target));
        return Ok(lowerer.builder.finish());
    }
    if function.is_lambda {
        lowerer.enter_closure(this);
    }
    let entries = method_entries(&mut lowerer, &function.methods);
    lowerer
        .builder
        .terminate(Terminator::ArityDispatch(entries.clone()));
    for (method, entry) in function.methods.iter().zip(&entries) {
        lower_method(&mut lowerer, method, entry)?;
    }
    let captures = lowerer.captures_read();
    lowerer.builder.set_captures(captures);
    Ok(lowerer.builder.finish())
}

/// The runtime dispatcher a protocol-method or multimethod stub forwards its
/// arguments to, or `None` for an ordinary function.
fn dispatch_target(dispatch: &Dispatch) -> Option<DispatchTarget> {
    match dispatch {
        Dispatch::None => None,
        Dispatch::Protocol { mid, missing } => Some(DispatchTarget::Protocol {
            method_id: *mid,
            missing: missing.clone(),
        }),
        Dispatch::Multi(mid) => Some(DispatchTarget::Multi { method_id: *mid }),
    }
}

/// One method block per method of `methods`, in order, with its arity.
fn method_entries(lowerer: &mut Lowerer<'_>, methods: &[FnMethod]) -> Vec<MethodEntry> {
    methods
        .iter()
        .map(|method| {
            let arity = Arity {
                fixed: method.params.len() as u32,
                variadic: method.rest.is_some(),
            };
            let target = lowerer.builder.create_method_block(arity);
            MethodEntry { arity, target }
        })
        .collect()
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
pub(crate) fn lower_main(
    body: &[Ast],
    module: &mut Module,
    linkage: &mut Linkage,
) -> Result<Function, LowerError> {
    let mut lowerer = Lowerer::new("main", None, module, linkage);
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
