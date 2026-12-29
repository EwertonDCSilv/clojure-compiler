//! Backward liveness and conservative fixed shadow-stack root planning.

use crate::{BlockId, Function, ValueId};
use std::collections::{BTreeMap, BTreeSet};

/// Block and instruction liveness sets for one verified function.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Liveness {
    /// Values live on entry to each block.
    pub live_in: BTreeMap<BlockId, BTreeSet<ValueId>>,
    /// Values live after each block.
    pub live_out: BTreeMap<BlockId, BTreeSet<ValueId>>,
    /// Values live immediately after `(block, instruction index)`.
    pub live_after_instruction: BTreeMap<(BlockId, usize), BTreeSet<ValueId>>,
}

/// Computes deterministic backward SSA liveness.
pub fn compute_liveness(function: &Function) -> Liveness {
    let mut uses = BTreeMap::<BlockId, BTreeSet<ValueId>>::new();
    let mut defs = BTreeMap::<BlockId, BTreeSet<ValueId>>::new();
    for block in &function.blocks {
        let mut block_defs: BTreeSet<ValueId> =
            block.parameters.iter().map(|param| param.value).collect();
        let mut block_uses = BTreeSet::new();
        for instruction in &block.instructions {
            for operand in instruction.kind.operands() {
                if !block_defs.contains(&operand) {
                    block_uses.insert(operand);
                }
            }
            if let Some(result) = instruction.result {
                block_defs.insert(result);
            }
        }
        for operand in block.terminator.operands() {
            if !block_defs.contains(&operand) {
                block_uses.insert(operand);
            }
        }
        uses.insert(block.id, block_uses);
        defs.insert(block.id, block_defs);
    }

    let mut live_in: BTreeMap<_, _> = function
        .blocks
        .iter()
        .map(|block| (block.id, BTreeSet::new()))
        .collect();
    let mut live_out = live_in.clone();
    loop {
        let mut changed = false;
        for block in function.blocks.iter().rev() {
            let mut out = BTreeSet::new();
            for successor in block.terminator.successors() {
                if let Some(values) = live_in.get(&successor) {
                    out.extend(values);
                }
            }
            let mut input = uses[&block.id].clone();
            input.extend(out.difference(&defs[&block.id]).copied());
            if live_out[&block.id] != out {
                live_out.insert(block.id, out);
                changed = true;
            }
            if live_in[&block.id] != input {
                live_in.insert(block.id, input);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    let mut live_after_instruction = BTreeMap::new();
    for block in &function.blocks {
        let mut live = live_out[&block.id].clone();
        live.extend(block.terminator.operands());
        for (index, instruction) in block.instructions.iter().enumerate().rev() {
            live_after_instruction.insert((block.id, index), live.clone());
            if let Some(result) = instruction.result {
                live.remove(&result);
            }
            live.extend(instruction.kind.operands());
        }
    }
    Liveness {
        live_in,
        live_out,
        live_after_instruction,
    }
}

/// Assigns deterministic root slots to heap-capable values crossing safepoints
/// and places their stores (D40, D60 and D61 of #510). Earlier root stores are
/// replaced, so planning again changes nothing.
///
/// - A value the caller roots through `argv` gets no slot.
/// - A value with a safepoint in a loop that does not contain its definition
///   is stored right after its definition.
/// - Any other value is stored right before each safepoint that needs it and
///   whose slot may not already hold it; at a checked operation, on its slow
///   path only.
///
/// GC: unknown tagged values are heap-capable. Slots are unique in this initial
/// implementation; later interval coloring may reuse them without changing the
/// public root-visibility invariant. The returned liveness is that of the
/// function before the stores are inserted.
pub fn plan_roots(function: &mut Function) -> Liveness {
    crate::root_stores::strip_root_stores(function);
    let liveness = compute_liveness(function);
    let rooted_by_caller = crate::root_placement::argv_rooted(function);
    let sites = safepoints(function, &liveness);
    let mut needs_root = BTreeSet::new();
    for (_, live) in &sites {
        needs_root.extend(live.iter().copied().filter(|value| {
            !rooted_by_caller.contains(value)
                && function
                    .representations
                    .get(value)
                    .is_some_and(|representation| representation.is_heap_capable())
        }));
    }
    function.root_slots = needs_root
        .into_iter()
        .enumerate()
        .map(|(slot, value)| (value, slot as u32))
        .collect();
    crate::root_placement::place_root_stores(function, &sites);
    crate::root_clears::place_root_clears(function);
    liveness
}

/// Position of a possible safepoint.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Site {
    /// Instruction `index` of a block.
    Instruction(BlockId, usize),
    /// The block's terminator: an invoke.
    Terminator(BlockId),
}

impl Site {
    /// The site as diagnostics name it: `bN iK`, or `de bN (invoke)`.
    pub(crate) fn name(self) -> String {
        match self {
            Self::Instruction(block, index) => format!("b{} i{index}", block.0),
            Self::Terminator(block) => format!("de b{} (invoke)", block.0),
        }
    }
}

/// Every possible safepoint of `function`, in block order, with the values
/// that must survive it: those live after it plus its own operands. An
/// instruction's own result exists only after it, so it is excluded. An
/// invoke's live set is the block's live-out, so it covers values needed by
/// the landing as well as by the normal successor.
pub(crate) fn safepoints(
    function: &Function,
    liveness: &Liveness,
) -> Vec<(Site, BTreeSet<ValueId>)> {
    let mut sites = Vec::new();
    for block in &function.blocks {
        for (index, instruction) in block.instructions.iter().enumerate() {
            if instruction.effects.may_safepoint() {
                let mut live = liveness
                    .live_after_instruction
                    .get(&(block.id, index))
                    .cloned()
                    .unwrap_or_default();
                if let Some(result) = instruction.result {
                    live.remove(&result);
                }
                live.extend(instruction.kind.operands());
                sites.push((Site::Instruction(block.id, index), live));
            }
        }
        if block.terminator.effects().may_safepoint() {
            let mut live = liveness
                .live_out
                .get(&block.id)
                .cloned()
                .unwrap_or_default();
            live.extend(block.terminator.operands());
            sites.push((Site::Terminator(block.id), live));
        }
    }
    sites
}
