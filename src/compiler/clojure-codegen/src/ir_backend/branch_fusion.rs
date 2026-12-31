//! Fusion of a checked comparison into the conditional branch that tests it
//! (#1463), as the direct path's `branch_on_comparison`.
//!
//! A comparison whose only use is the condition of its block's `CondBranch`
//! needs no boolean: the fast path branches on the `icmp` of the fixnum words,
//! and the slow path on the Clojure truth of the runtime call's result. The
//! comparison must be the last instruction of the block, so that fusing it
//! into the terminator reorders nothing; or it is followed only by a `not` of
//! it, whose only use is the condition, and the fused branch swaps its
//! targets.
//!
//! A fixnum type test of loop or region versioning (#1164, #513) fuses the
//! same way: the branch tests the tag bit without a boolean; so does a
//! double comparison, whose branch tests the `fcmp` flag (#1529).
//!
//! GC: the slow path stores the pending `SlowPathRootStore`s before the call,
//! as the unfused comparison does; the fast path never allocates.

use super::scalar::{self, Operand};
use crate::constants::{FALSEV, NIL};
use crate::inline_double::double_condition;
use crate::{CValue, FnGen};
use clojure_ir::{
    BinaryOp, Block, Instruction, InstructionKind, Terminator, TypeTestKind, UnaryOp, ValueId,
};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{Block as ClBlock, BlockArg, InstBuilder};
use std::collections::HashMap;

/// A branch edge: the Cranelift block and its arguments.
pub(super) type Edge<'a> = (ClBlock, &'a [BlockArg]);

/// The number of uses of every value of `blocks`, as an instruction or a
/// terminator operand.
pub(super) fn use_counts<'a>(
    blocks: impl IntoIterator<Item = &'a Block>,
) -> HashMap<ValueId, usize> {
    let mut counts = HashMap::new();
    for block in blocks {
        let instructions = block.instructions.iter().map(|i| i.kind.operands());
        for operand in instructions.flatten().chain(block.terminator.operands()) {
            *counts.entry(operand).or_insert(0) += 1;
        }
    }
    counts
}

/// A comparison fused into its block's terminator.
pub(super) struct Fusion<'b> {
    /// The comparison instruction.
    pub(super) comparison: &'b Instruction,
    /// Whether the branch tests its `not`, so the targets swap.
    pub(super) negated: bool,
    /// The instructions the fusion replaces at the end of the block.
    pub(super) replaced: usize,
}

/// The comparison of `block` to fuse into its `CondBranch`: a checked
/// comparison, the last instruction, whose only use is the condition; or one
/// followed by a `not` of it, each used only once, ending the block.
pub(super) fn fused_comparison<'b>(
    block: &'b Block,
    uses: &HashMap<ValueId, usize>,
) -> Option<Fusion<'b>> {
    let Terminator::CondBranch { condition, .. } = block.terminator else {
        return None;
    };
    let used_once = |value: Option<ValueId>| value.is_some_and(|v| uses.get(&v) == Some(&1));
    let (last, rest) = block.instructions.split_last()?;
    if last.result != Some(condition) || !used_once(last.result) {
        return None;
    }
    if let InstructionKind::Unary {
        op: UnaryOp::Not,
        value,
    } = last.kind
    {
        let comparison = rest
            .last()
            .filter(|c| c.result == Some(value) && used_once(c.result))?;
        return is_comparison(comparison).then_some(Fusion {
            comparison,
            negated: true,
            replaced: 2,
        });
    }
    is_comparison(last).then_some(Fusion {
        comparison: last,
        negated: false,
        replaced: 1,
    })
}

/// Whether `instruction` is a checked comparison, a fixnum type test or a
/// double comparison.
fn is_comparison(instruction: &Instruction) -> bool {
    match instruction.kind {
        InstructionKind::Binary { op, .. } => {
            !matches!(op, BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul)
        }
        InstructionKind::TypeTest { kind, .. } => kind == TypeTestKind::Fixnum,
        InstructionKind::DoubleCompare { .. } => true,
        _ => false,
    }
}

/// Branches to `then` when the fused instruction `kind` holds on `operands`,
/// its operands in order, else to `otherwise`. `None`, with nothing emitted,
/// when `kind` is not one [`fused_comparison`] fuses.
pub(super) fn branch_on(
    generator: &mut FnGen<'_>,
    kind: &InstructionKind,
    operands: &[Operand],
    then: Edge<'_>,
    otherwise: Edge<'_>,
) -> Option<()> {
    match (kind, operands) {
        (InstructionKind::Binary { op, .. }, [left, right]) => {
            compare_branch(generator, *op, (*left, *right), then, otherwise)
        }
        (
            InstructionKind::TypeTest {
                kind: TypeTestKind::Fixnum,
                ..
            },
            [operand],
        ) => {
            fixnum_branch(generator, *operand, then, otherwise);
            Some(())
        }
        (InstructionKind::DoubleCompare { op, .. }, [left, right]) => {
            let holds = super::double::holds(generator, *op, (left.value, right.value));
            branch(generator, holds, then, otherwise);
            Some(())
        }
        _ => None,
    }
}

/// Branches to `then` when `operand` is a fixnum, else to `otherwise`: a jump
/// for a fixnum-represented operand, a tag-bit test otherwise.
fn fixnum_branch(generator: &mut FnGen<'_>, operand: Operand, then: Edge<'_>, otherwise: Edge<'_>) {
    if operand.is_fixnum() {
        generator.builder.ins().jump(then.0, then.1);
        return;
    }
    let fixnum = generator.fix_guard(operand.value);
    branch(generator, fixnum, then, otherwise);
}

/// Branches to `then` when the checked comparison `op` of `left` and `right`
/// holds, else to `otherwise`. Without a fixnum proof, a non-fixnum operand
/// takes the slow path, which branches on the truth of the runtime result.
/// `None`, with nothing emitted, when `op` is not a comparison.
fn compare_branch(
    generator: &mut FnGen<'_>,
    op: BinaryOp,
    (left, right): (Operand, Operand),
    then: Edge<'_>,
    otherwise: Edge<'_>,
) -> Option<()> {
    let (condition, slow) = scalar::comparison(generator, op)?;
    let fixnums = left.is_fixnum() && right.is_fixnum();
    let (a, b) = (
        scalar::tagged(generator, left),
        scalar::tagged(generator, right),
    );
    if !fixnums {
        let both = generator.fix_both_guard(a, b);
        let fast = generator.builder.create_block();
        // A boxed double takes the slow block on its hot path.
        let slow_block = if scalar::known_double(left, right) {
            generator.builder.create_block()
        } else {
            generator.slow_path_block()
        };
        generator
            .builder
            .ins()
            .brif(both, fast, &[], slow_block, &[]);
        generator.builder.switch_to_block(slow_block);
        generator.builder.seal_block(slow_block);
        if scalar::known_double(left, right) {
            double_branch(generator, condition, (a, b), then, otherwise);
        }
        generator.store_slow_path_roots();
        let answer = generator.call2(slow, a, b);
        let not_nil = generator
            .builder
            .ins()
            .icmp_imm_s(IntCC::NotEqual, answer, NIL);
        let not_false = generator
            .builder
            .ins()
            .icmp_imm_s(IntCC::NotEqual, answer, FALSEV);
        let truth = generator.builder.ins().band(not_nil, not_false);
        branch(generator, truth, then, otherwise);
        generator.builder.switch_to_block(fast);
        generator.builder.seal_block(fast);
    }
    // INVARIANT: tagging preserves signed fixnum ordering and equality.
    let holds = generator.builder.ins().icmp(condition, a, b);
    branch(generator, holds, then, otherwise);
    Some(())
}

/// In the slow block of a fused comparison `cc` of the tagged `a` and `b`,
/// one of which may be a boxed number ([`scalar::known_double`]):
/// branches on the comparison of their doubles (#1181), then leaves a new
/// block current, sealed, for the runtime call, which two fixnums, other
/// numbers and non-numbers take. Emits nothing for equality.
fn double_branch(
    generator: &mut FnGen<'_>,
    cc: IntCC,
    operands: (CValue, CValue),
    then: Edge<'_>,
    otherwise: Edge<'_>,
) {
    let Some(condition) = double_condition(cc) else {
        return;
    };
    let call = generator.builder.create_block();
    let holds = generator.double_order(condition, operands, call);
    branch(generator, holds, then, otherwise);
    generator.builder.switch_to_block(call);
    generator.builder.seal_block(call);
}

/// `brif condition, then, otherwise`.
fn branch(generator: &mut FnGen<'_>, condition: CValue, then: Edge<'_>, otherwise: Edge<'_>) {
    generator
        .builder
        .ins()
        .brif(condition, then.0, then.1, otherwise.0, otherwise.1);
}

#[cfg(test)]
#[path = "../../tests/unit/ir_backend/branch_fusion/mod.rs"]
mod tests;
