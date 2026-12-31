//! Unit tests for ir_backend/branch_fusion.rs.

use super::*;
use clojure_ir::{Effects, FunctionBuilder, Representation};

/// A block that compares or adds its two parameters with `op` and branches on
/// the result, which the then branch also returns when `reuse` is set.
fn branching(op: BinaryOp, reuse: bool) -> clojure_ir::Function {
    let mut builder = FunctionBuilder::new("f");
    let left = builder.add_entry_parameter(Representation::UnknownTagged);
    let right = builder.add_entry_parameter(Representation::UnknownTagged);
    let result = builder.append(
        InstructionKind::Binary { op, left, right },
        Representation::UnknownTagged,
        Effects::none(),
        None,
    );
    let then = builder.create_block(&[]);
    let otherwise = builder.create_block(&[]);
    builder.terminate(Terminator::CondBranch {
        condition: result,
        then_target: then,
        then_arguments: Vec::new(),
        else_target: otherwise,
        else_arguments: Vec::new(),
    });
    builder.switch_to_block(then);
    builder.terminate(Terminator::Return(if reuse { result } else { left }));
    builder.switch_to_block(otherwise);
    builder.terminate(Terminator::Return(right));
    builder.finish()
}

/// Only a comparison whose sole use is the branch, as the last instruction,
/// is fused; arithmetic and a reused comparison are not.
#[test]
fn only_a_comparison_used_once_by_the_branch_is_fused() {
    let fused = branching(BinaryOp::LessThan, false);
    let uses = use_counts(&fused.blocks);
    let fusion = fused_comparison(&fused.blocks[0], &uses).expect("fused");
    assert!(!fusion.negated && fusion.replaced == 1);
    let reused = branching(BinaryOp::LessThan, true);
    let uses = use_counts(&reused.blocks);
    assert!(fused_comparison(&reused.blocks[0], &uses).is_none());
    let arithmetic = branching(BinaryOp::Add, false);
    let uses = use_counts(&arithmetic.blocks);
    assert!(fused_comparison(&arithmetic.blocks[0], &uses).is_none());
}

/// `(if (not (< a b)) …)` fuses the comparison and its `not`, swapping the
/// targets; a `not` of a reused comparison is not fused.
#[test]
fn a_negated_comparison_is_fused_with_swapped_targets() {
    for reuse in [false, true] {
        let mut builder = FunctionBuilder::new("g");
        let left = builder.add_entry_parameter(Representation::UnknownTagged);
        let right = builder.add_entry_parameter(Representation::UnknownTagged);
        let less = builder.append(
            InstructionKind::Binary {
                op: BinaryOp::LessThan,
                left,
                right,
            },
            Representation::UnknownTagged,
            Effects::none(),
            None,
        );
        let negation = builder.append(
            InstructionKind::Unary {
                op: UnaryOp::Not,
                value: less,
            },
            Representation::BooleanImmediate,
            Effects::none(),
            None,
        );
        let (then, otherwise) = (builder.create_block(&[]), builder.create_block(&[]));
        builder.terminate(Terminator::CondBranch {
            condition: negation,
            then_target: then,
            then_arguments: Vec::new(),
            else_target: otherwise,
            else_arguments: Vec::new(),
        });
        builder.switch_to_block(then);
        builder.terminate(Terminator::Return(if reuse { less } else { left }));
        builder.switch_to_block(otherwise);
        builder.terminate(Terminator::Return(right));
        let function = builder.finish();
        let uses = use_counts(&function.blocks);
        let fusion = fused_comparison(&function.blocks[0], &uses);
        assert_eq!(
            fusion.as_ref().map(|f| (f.negated, f.replaced)),
            (!reuse).then_some((true, 2))
        );
    }
}

/// A fixnum type test used only by the branch is fused (#513), so the
/// branch tests the tag bit without a boolean; another type test is not.
#[test]
fn a_fixnum_type_test_used_once_by_the_branch_is_fused() {
    for (kind, fused) in [
        (clojure_ir::TypeTestKind::Fixnum, true),
        (clojure_ir::TypeTestKind::Map, false),
    ] {
        let mut builder = FunctionBuilder::new("h");
        let value = builder.add_entry_parameter(Representation::UnknownTagged);
        let test = builder.append(
            InstructionKind::TypeTest { kind, value },
            Representation::BooleanImmediate,
            Effects::none(),
            None,
        );
        let (then, otherwise) = (builder.create_block(&[]), builder.create_block(&[]));
        builder.terminate(Terminator::CondBranch {
            condition: test,
            then_target: then,
            then_arguments: Vec::new(),
            else_target: otherwise,
            else_arguments: Vec::new(),
        });
        for block in [then, otherwise] {
            builder.switch_to_block(block);
            builder.terminate(Terminator::Return(value));
        }
        let function = builder.finish();
        let uses = use_counts(&function.blocks);
        let fusion = fused_comparison(&function.blocks[0], &uses);
        assert_eq!(fusion.is_some(), fused, "{kind:?}");
    }
}

/// A double comparison used only by the branch is fused (#1529), so the
/// branch tests the `fcmp` flag without a boolean.
#[test]
fn a_double_comparison_used_once_by_the_branch_is_fused() {
    let mut builder = FunctionBuilder::new("d");
    let left = builder.add_entry_parameter(Representation::DoubleUnboxed);
    let right = builder.add_entry_parameter(Representation::DoubleUnboxed);
    let greater = builder.append(
        InstructionKind::DoubleCompare {
            op: clojure_ir::DoubleCmp::GreaterThan,
            left,
            right,
        },
        Representation::BooleanImmediate,
        Effects::none(),
        None,
    );
    let (then, otherwise) = (builder.create_block(&[]), builder.create_block(&[]));
    builder.terminate(Terminator::CondBranch {
        condition: greater,
        then_target: then,
        then_arguments: Vec::new(),
        else_target: otherwise,
        else_arguments: Vec::new(),
    });
    for block in [then, otherwise] {
        builder.switch_to_block(block);
        builder.terminate(Terminator::Return(greater));
    }
    let function = builder.finish();
    let uses = use_counts(&function.blocks);
    // The returns read the comparison too, so it is not fused.
    assert!(fused_comparison(&function.blocks[0], &uses).is_none());
    let mut once = function.clone();
    for block in &mut once.blocks[1..] {
        block.terminator = Terminator::Return(left);
    }
    let uses = use_counts(&once.blocks);
    let fusion = fused_comparison(&once.blocks[0], &uses).expect("fused");
    assert!(!fusion.negated && fusion.replaced == 1);
}
