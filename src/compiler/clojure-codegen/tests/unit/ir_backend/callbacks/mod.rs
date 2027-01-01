//! Unit tests for ir_backend/callbacks.rs: which capture-free closures the
//! emitter builds once.

use super::*;
use clojure_ir::{Effects, FunctionAbi, FunctionBuilder, FunctionId, Representation, Terminator};

/// A module whose function 0 is the compiled `reduce` and function 1 a lambda.
fn module() -> Module {
    let mut module = Module::default();
    for name in ["clojure_core__reduce", "__lambda_1"] {
        let mut builder = FunctionBuilder::new(name);
        let nil = builder.append(
            InstructionKind::Constant(clojure_ir::Constant::Nil),
            Representation::NilImmediate,
            Effects::none(),
            None,
        );
        builder.terminate(Terminator::Return(nil));
        module.add_function(builder.finish());
    }
    module
}

/// A function that builds a closure of the lambda over `captures` copies of
/// its parameter, passes it to `reduce`, and returns the closure itself when
/// `escapes`, else the result of `reduce`.
fn passing(captures: usize, escapes: bool) -> (Function, ValueId) {
    let mut builder = FunctionBuilder::new("f");
    let parameter = builder.add_entry_parameter(Representation::UnknownTagged);
    let closure = builder.append(
        InstructionKind::MakeClosure {
            function: FunctionId(1),
            captures: vec![parameter; captures],
        },
        Representation::CallableTagged,
        Effects::MAY_ALLOCATE.union(Effects::MAY_SAFEPOINT),
        None,
    );
    let result = builder.append(
        InstructionKind::Call {
            callee: FunctionId(0),
            arguments: vec![closure, parameter],
        },
        Representation::UnknownTagged,
        Effects::MAY_ALLOCATE.union(Effects::MAY_SAFEPOINT),
        None,
    );
    builder.terminate(Terminator::Return(if escapes { closure } else { result }));
    (builder.finish(), closure)
}

/// Only a capture-free closure whose sole use is the argument of `reduce` is
/// built once; one with a capture, or that escapes, is built each time.
#[test]
fn only_a_capture_free_closure_that_reduce_only_calls_is_built_once() {
    let module = module();
    let (hidden, closure) = passing(0, false);
    assert_eq!(hidden_callbacks(&module, &hidden), HashSet::from([closure]));
    let (captured, _) = passing(1, false);
    assert!(hidden_callbacks(&module, &captured).is_empty());
    let (escaping, _) = passing(0, true);
    assert!(hidden_callbacks(&module, &escaping).is_empty());
}

/// A closure passed to the private entry of `reduce` (#512) is built once,
/// as one passed to its tagged entry is.
#[test]
fn a_closure_passed_to_a_private_entry_of_reduce_is_built_once() {
    let mut module = module();
    let mut private = module.functions[0].clone();
    private.name = "clojure_core__reduce.private".to_owned();
    private.abi = FunctionAbi::Private { of: FunctionId(0) };
    let private = module.add_function(private);
    let (mut function, closure) = passing(0, false);
    for instruction in function
        .blocks
        .iter_mut()
        .flat_map(|block| &mut block.instructions)
    {
        if let InstructionKind::Call { callee, .. } = &mut instruction.kind {
            *callee = private;
        }
    }
    assert_eq!(
        hidden_callbacks(&module, &function),
        HashSet::from([closure])
    );
}
