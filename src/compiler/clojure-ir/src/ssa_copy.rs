//! Copies of a set of blocks in SSA form, for the versioning passes (#1164).
//!
//! A [`BlockCopier`] hands out identifiers no block or value of the function
//! uses, assigns each block of a set and each value it defines a fresh copy,
//! and builds the copy of each block: its parameters, results and operands
//! renamed, and its edges to blocks of the set redirected to their copies.
//! A value defined outside the set keeps its identifier in the copy, so the
//! copy is valid SSA wherever the original's definitions dominate it.
//!
//! The helpers rewrite operands and edges in place, and [`type_test`] builds
//! the test that guards a versioned copy.

use crate::{
    Block, BlockId, Effects, Function, Instruction, InstructionKind, Representation, Terminator,
    TypeTestKind, ValueId,
};
use std::collections::{BTreeMap, BTreeSet};

/// Fresh identifiers and the renaming of blocks into their copies.
pub(crate) struct BlockCopier {
    next_value: u32,
    next_block: u32,
    /// Each renamed value to its copy.
    pub(crate) values: BTreeMap<ValueId, ValueId>,
    /// Each renamed block to its copy.
    pub(crate) blocks: BTreeMap<BlockId, BlockId>,
}

impl BlockCopier {
    /// A copier whose identifiers follow every one `function` uses.
    pub(crate) fn new(function: &Function) -> Self {
        let defined = function.blocks.iter().flat_map(block_values);
        let last_value = function
            .representations
            .keys()
            .copied()
            .chain(defined)
            .max();
        let last_block = function.blocks.iter().map(|block| block.id.0).max();
        Self {
            next_value: last_value.map_or(0, |value| value.0 + 1),
            next_block: last_block.map_or(0, |block| block + 1),
            values: BTreeMap::new(),
            blocks: BTreeMap::new(),
        }
    }

    /// Makes the next identifiers follow every value and block of `blocks`
    /// too, so that copying them from another function never hands out one
    /// of their own identifiers, which a renaming would then chain.
    pub(crate) fn skip_past(&mut self, blocks: &[Block]) {
        for block in blocks {
            self.next_block = self.next_block.max(block.id.0 + 1);
            for value in block_values(block) {
                self.next_value = self.next_value.max(value.0 + 1);
            }
        }
    }

    /// Assigns a copy to each block of `set` and to each value it defines;
    /// returns the original blocks, in the function's order.
    pub(crate) fn rename(
        &mut self,
        function: &mut Function,
        set: &BTreeSet<BlockId>,
    ) -> Vec<Block> {
        let originals: Vec<Block> = function
            .blocks
            .iter()
            .filter(|block| set.contains(&block.id))
            .cloned()
            .collect();
        for block in &originals {
            let copy = self.fresh_block();
            self.blocks.insert(block.id, copy);
            for value in block_values(block) {
                let copy = self.fresh_value(function, value);
                self.values.insert(value, copy);
            }
        }
        originals
    }

    /// The copy of the renamed `block`: its identifier, parameters, results
    /// and operands renamed, and its edges to renamed blocks redirected.
    pub(crate) fn copy(&self, block: &Block) -> Block {
        let mut copy = block.clone();
        copy.id = self.blocks[&block.id];
        copy.region = None;
        for parameter in &mut copy.parameters {
            parameter.value = self.values[&parameter.value];
        }
        for instruction in &mut copy.instructions {
            instruction.result = instruction.result.map(|value| self.values[&value]);
        }
        rewrite_block(&mut copy, &self.values);
        retarget(&mut copy.terminator, &self.blocks);
        copy
    }

    /// A fresh block identifier.
    pub(crate) fn fresh_block(&mut self) -> BlockId {
        let block = BlockId(self.next_block);
        self.next_block += 1;
        block
    }

    /// A fresh value with the representation of `like`.
    pub(crate) fn fresh_value(&mut self, function: &mut Function, like: ValueId) -> ValueId {
        let representation = function.representations[&like];
        self.fresh_typed(function, representation)
    }

    /// A fresh value of `representation`.
    pub(crate) fn fresh_typed(
        &mut self,
        function: &mut Function,
        representation: Representation,
    ) -> ValueId {
        let value = ValueId(self.next_value);
        self.next_value += 1;
        function.representations.insert(value, representation);
        value
    }
}

/// The pure test `result` of whether `value` is of the type `kind`.
pub(crate) fn type_test(kind: TypeTestKind, result: ValueId, value: ValueId) -> Instruction {
    Instruction {
        result: Some(result),
        kind: InstructionKind::TypeTest { kind, value },
        representation: Some(Representation::BooleanImmediate),
        effects: Effects::none(),
        span: None,
    }
}

/// The pure `result = value` of `representation`.
pub(crate) fn copy_of(
    result: ValueId,
    value: ValueId,
    representation: Representation,
) -> Instruction {
    Instruction {
        result: Some(result),
        kind: InstructionKind::Copy(value),
        representation: Some(representation),
        effects: Effects::none(),
        span: None,
    }
}

/// The parameters and instruction results of `block`.
pub(crate) fn block_values(block: &Block) -> Vec<ValueId> {
    let parameters = block.parameters.iter().map(|parameter| parameter.value);
    let results = block
        .instructions
        .iter()
        .filter_map(|instruction| instruction.result);
    parameters.chain(results).collect()
}

/// Rewrites the operands of `block`'s instructions and terminator.
pub(crate) fn rewrite_block(block: &mut Block, replacements: &BTreeMap<ValueId, ValueId>) {
    for instruction in &mut block.instructions {
        instruction.kind.rewrite_operands(replacements);
    }
    block.terminator.rewrite_operands(replacements);
}

/// Redirects the branch targets of `terminator` that `blocks` renames.
pub(crate) fn retarget(terminator: &mut Terminator, blocks: &BTreeMap<BlockId, BlockId>) {
    let rename = |block: &mut BlockId| {
        if let Some(copy) = blocks.get(block) {
            *block = *copy;
        }
    };
    match terminator {
        Terminator::Branch { target, .. } => rename(target),
        Terminator::CondBranch {
            then_target,
            else_target,
            ..
        } => {
            rename(then_target);
            rename(else_target);
        }
        _ => {}
    }
}

/// Appends `values` to the arguments of each edge of `terminator` to
/// `target`.
pub(crate) fn extend_edges(terminator: &mut Terminator, target: BlockId, values: &[ValueId]) {
    match terminator {
        Terminator::Branch {
            target: to,
            arguments,
        } if *to == target => arguments.extend_from_slice(values),
        Terminator::CondBranch {
            then_target,
            then_arguments,
            else_target,
            else_arguments,
            ..
        } => {
            if *then_target == target {
                then_arguments.extend_from_slice(values);
            }
            if *else_target == target {
                else_arguments.extend_from_slice(values);
            }
        }
        _ => {}
    }
}

/// Whether versioning can copy a block ending in `terminator`: it redirects
/// only the edges of `Branch` and `CondBranch`.
pub(crate) fn is_copyable(terminator: &Terminator) -> bool {
    matches!(
        terminator,
        Terminator::Branch { .. }
            | Terminator::CondBranch { .. }
            | Terminator::Return(_)
            | Terminator::Throw(_)
            | Terminator::Unreachable
    )
}
