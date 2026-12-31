//! Unit tests for verify_double.rs (#1488): where an unboxed double may and
//! may not appear.

use crate::{
    verify_function, Arity, Constant, DoubleOp, Effects, Function, FunctionBuilder,
    InstructionKind, MethodEntry, Representation, Terminator, ValueId, VerifyOptions,
};

/// A tagged function of one parameter whose body `body` writes from the
/// method block with that parameter and an unboxed double constant.
fn generic(body: impl FnOnce(&mut FunctionBuilder, ValueId, ValueId)) -> Function {
    let mut builder = FunctionBuilder::new("f");
    builder.add_entry_parameter(Representation::CallableTagged);
    let arity = Arity::fixed(1);
    let method = builder.create_method_block(arity);
    builder.terminate(Terminator::ArityDispatch(vec![MethodEntry::new(
        arity, method,
    )]));
    builder.switch_to_block(method);
    let parameter = builder.parameters(method)[0];
    let double = builder.append(
        InstructionKind::Constant(Constant::Double(1.5_f64.to_bits())),
        Representation::DoubleUnboxed,
        Effects::none(),
        None,
    );
    body(&mut builder, parameter, double);
    builder.finish()
}

/// The verifier's message for `function`, or `None` when it passes.
fn error(function: &Function) -> Option<String> {
    verify_function(function, VerifyOptions::default())
        .err()
        .map(|error| error.to_string())
}

#[test]
fn boxing_an_unboxed_double_is_valid() {
    let function = generic(|builder, _, double| {
        let boxed = builder.append(
            InstructionKind::DoubleBox(double),
            Representation::HeapReference,
            Effects::MAY_ALLOCATE.union(Effects::MAY_SAFEPOINT),
            None,
        );
        builder.terminate(Terminator::Return(boxed));
    });
    assert_eq!(error(&function), None);
}

#[test]
fn an_unboxed_double_is_rejected_as_a_runtime_call_argument() {
    let function = generic(|builder, _, double| {
        let printed = builder.append(
            InstructionKind::RuntimeCall {
                symbol: "cljn_print".into(),
                arguments: vec![double],
            },
            Representation::NilImmediate,
            Effects::MAY_PERFORM_IO,
            None,
        );
        builder.terminate(Terminator::Return(printed));
    });
    assert!(error(&function).unwrap().contains("DoubleUnboxed"));
}

#[test]
fn double_arithmetic_on_a_tagged_operand_is_rejected() {
    let function = generic(|builder, parameter, double| {
        let sum = builder.append(
            InstructionKind::DoubleArith {
                op: DoubleOp::Add,
                left: double,
                right: parameter,
            },
            Representation::DoubleUnboxed,
            Effects::none(),
            None,
        );
        let boxed = builder.append(
            InstructionKind::DoubleBox(sum),
            Representation::HeapReference,
            Effects::MAY_ALLOCATE,
            None,
        );
        builder.terminate(Terminator::Return(boxed));
    });
    assert!(error(&function)
        .unwrap()
        .contains("precisa ser DoubleUnboxed"));
}

#[test]
fn an_unboxed_double_is_rejected_as_a_result_or_a_branch_condition() {
    let returned = generic(|builder, _, double| builder.terminate(Terminator::Return(double)));
    assert!(error(&returned).unwrap().contains("unboxed"));
    let branched = generic(|builder, parameter, double| {
        let (then_target, else_target) = (builder.create_block(&[]), builder.create_block(&[]));
        builder.terminate(Terminator::CondBranch {
            condition: double,
            then_target,
            then_arguments: Vec::new(),
            else_target,
            else_arguments: Vec::new(),
        });
        for block in [then_target, else_target] {
            builder.switch_to_block(block);
            builder.terminate(Terminator::Return(parameter));
        }
    });
    assert!(error(&branched).unwrap().contains("DoubleUnboxed"));
}

#[test]
fn an_unboxed_double_is_rejected_for_a_tagged_block_parameter() {
    let function = generic(|builder, _, double| {
        let join = builder.create_block(&[Representation::UnknownTagged]);
        builder.terminate(Terminator::Branch {
            target: join,
            arguments: vec![double],
        });
        builder.switch_to_block(join);
        let value = builder.parameters(join)[0];
        builder.terminate(Terminator::Return(value));
    });
    assert!(error(&function).is_some());
}

#[test]
fn a_copy_must_keep_the_double_representation() {
    let function = generic(|builder, _, double| {
        let copy = builder.append(
            InstructionKind::Copy(double),
            Representation::UnknownTagged,
            Effects::none(),
            None,
        );
        builder.terminate(Terminator::Return(copy));
    });
    assert!(error(&function).unwrap().contains("cópia"));
}
