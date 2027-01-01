//! Backward liveness and conservative fixed shadow-stack root planning.

use crate::{BlockId, Function, InstructionKind, ValueId};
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
/// - A value the caller roots through `argv` gets no slot; when none is live
///   at a safepoint and some safepoint is more than the slow path of checked
///   arithmetic or of a double box, [`Function::releases_argv`] is set
///   (#1510); otherwise an `ArgvClear` stores nil in the word of each dead
///   argument at a loop entry or before a tail call (#1514).
/// - Values never live at the same point may share a slot
///   (interference coloring, #1465).
/// - A value with a safepoint in a loop that does not contain its definition
///   is stored right after its definition.
/// - Any other value is stored right before each safepoint that needs it and
///   whose slot may not already hold it; at a checked operation, on its slow
///   path only.
///
/// GC: unknown tagged values are heap-capable. A shared slot holds the value
/// stored last, which the strict verifier proves is the live one at each
/// safepoint. The returned liveness is that of the function before the stores
/// are inserted.
pub fn plan_roots(function: &mut Function) -> Liveness {
    crate::root_stores::strip_root_stores(function);
    let liveness = compute_liveness(function);
    let rooted_by_caller = crate::root_placement::argv_rooted(function);
    let sites = safepoints(function, &liveness);
    let (by_caller, needs_root): (BTreeSet<ValueId>, BTreeSet<ValueId>) = sites
        .iter()
        .flat_map(|(_, live)| live.iter().copied())
        .filter(|value| {
            function
                .representations
                .get(value)
                .is_some_and(|representation| representation.is_heap_capable())
        })
        .partition(|value| rooted_by_caller.contains(value));
    function.releases_argv = by_caller.is_empty() && reaches_full_safepoint(function, &sites);
    function.root_slots = crate::slot_coloring::color_slots(function, &liveness, &needs_root);
    crate::root_placement::place_root_stores(function, &sites);
    crate::root_clears::place_root_clears(function);
    crate::argv_clears::place_argv_clears(function);
    liveness
}

/// Whether a site of `sites` is a safepoint other than the slow path of
/// checked arithmetic or of a double box (#1510). Those slow paths allocate a
/// bounded number or box and run no user code, so a dead argument kept alive
/// across them cannot make a walk retain an unbounded prefix; releasing
/// `argv` in a function with no other safepoint would only cost stores.
fn reaches_full_safepoint(function: &Function, sites: &[(Site, BTreeSet<ValueId>)]) -> bool {
    sites.iter().any(|(site, _)| {
        let Site::Instruction(block, index) = *site else {
            return true;
        };
        function
            .block(block)
            .is_none_or(|block| is_full_safepoint(&block.instructions[index].kind))
    })
}

/// Whether a safepoint at an operation of `kind` is a full one: anything but
/// the slow path of checked arithmetic or of a double box, which allocates a
/// bounded number or box and runs no user code (#1510).
pub(crate) fn is_full_safepoint(kind: &InstructionKind) -> bool {
    !matches!(
        kind,
        InstructionKind::Unary { .. }
            | InstructionKind::Binary { .. }
            | InstructionKind::DoubleUnbox { .. }
            | InstructionKind::DoubleBox(_)
    )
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
    /// The block of the site.
    pub(crate) fn block(self) -> BlockId {
        match self {
            Self::Instruction(block, _) | Self::Terminator(block) => block,
        }
    }

    /// The instruction index of the site, `None` for a terminator.
    pub(crate) fn index(self) -> Option<usize> {
        match self {
            Self::Instruction(_, index) => Some(index),
            Self::Terminator(_) => None,
        }
    }

    /// The site as diagnostics name it: `bN iK`, or `de bN (invoke)`.
    pub(crate) fn name(self) -> String {
        match self {
            Self::Instruction(block, index) => format!("b{} i{index}", block.0),
            Self::Terminator(block) => format!("de b{} (invoke)", block.0),
        }
    }
}

/// Every possible safepoint of `function`, in block order, with the values
/// that must survive it: those live after it plus its own operands, except
/// the operands that the final lowering roots for the call itself
/// ([`call_rooted_operands`]). An instruction's own result
/// exists only after it, so it is excluded. An invoke's live set is the
/// block's live-out, so it covers values needed by the landing as well as by
/// the normal successor.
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
                let rooted = call_rooted_operands(function, &instruction.kind);
                let operands = instruction.kind.operands().into_iter();
                live.extend(operands.filter(|operand| !rooted.contains(operand)));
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

/// The operands of `kind` that need no root slot at its safepoint, because
/// the final lowering roots them for the call itself (#1464): the arguments
/// of a `Call` of a generic entry of [`Function::argv_callees`] or of a
/// private entry of [`Function::private_callees`], which roots each
/// parameter it needs before its first safepoint (#512), the callee
/// and the arguments of `CallValue`, and the items of `VectorOf`, which it
/// pushes on the shadow stack, and the callee, the fixed arguments and the
/// sequence of `Apply`. The lowering pushes the first two and passes the
/// sequence to `cljn_spread_args`, which roots what it forces and pushes the
/// items as the arguments, as the direct path does (#1469).
///
/// GC: the push roots each pushed operand for the whole call, so one that
/// dies there needs no slot; one live after the call stays in the live set.
/// The sequence of `Apply` is not rooted during the call: a slot for it would
/// keep the whole realized seq alive while the callee runs.
pub(crate) fn call_rooted_operands(function: &Function, kind: &InstructionKind) -> Vec<ValueId> {
    match kind {
        InstructionKind::Call { callee, arguments }
            if function.argv_callees.contains(callee)
                || function.private_callees.contains(callee) =>
        {
            arguments.clone()
        }
        InstructionKind::CallValue { callee, arguments } => std::iter::once(*callee)
            .chain(arguments.iter().copied())
            .collect(),
        InstructionKind::Apply {
            callee,
            fixed,
            sequence,
        } => std::iter::once(*callee)
            .chain(fixed.iter().copied())
            .chain(std::iter::once(*sequence))
            .collect(),
        InstructionKind::VectorOf { items } => items.clone(),
        _ => Vec::new(),
    }
}
