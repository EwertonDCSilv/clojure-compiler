//! Clearing of the root slots whose value is dead (#1457).
//!
//! [`crate::root_placement`] stores each slotted value before the safepoints
//! that need it, but a store outlives the value: the slot keeps the object
//! reachable until the next store of the same value or the function's return.
//! The direct path pops a value at the end of its scope, so without clears the
//! integral pipeline retained dead objects, such as a finished tree across the
//! allocations of the next one.
//!
//! After the stores are placed, a forward *may* dataflow finds the slots that
//! may still hold their value at each point. Before a safepoint where that
//! value is dead, a `RootClear` stores nil; at a checked operation, a
//! `SlowPathRootClear` does so on its slow path only, so the fast path stays
//! free of stores. A cleared slot is known to hold nothing until its value is
//! stored again, so a loop clears at most once per iteration and slot.
//!
//! GC: the strict verifier proves that no safepoint sees a slot whose value is
//! dead (`prove_no_retained_roots`). A clear never removes a needed root: a
//! value dead at a point has no use reachable from it, so no later safepoint
//! on any path needs its slot.

use crate::analysis::{compute_liveness, safepoints, Site};
use crate::{BlockId, Effects, Function, Instruction, InstructionKind, ValueId};
use std::collections::{BTreeMap, BTreeSet};

/// The root slots that may hold their value at one program point.
pub(crate) type MayHold = BTreeSet<u32>;

/// The clears to insert into one block: before instruction `index`, and
/// before the terminator.
#[derive(Default)]
struct BlockClears {
    before: BTreeMap<usize, Vec<Instruction>>,
    terminator: Vec<Instruction>,
}

/// What the dataflow needs about `function`: the live set of each safepoint
/// and the value that owns each slot.
struct Plan<'a> {
    sites: BTreeMap<Site, &'a BTreeSet<ValueId>>,
    owners: BTreeMap<u32, ValueId>,
}

/// Inserts the clears of the root slots of `function`, whose stores are
/// already placed, as the module documentation states. O(iterations ×
/// (instructions + slots × safepoints)); the dataflow only grows its sets.
pub(crate) fn place_root_clears(function: &mut Function) {
    if function.root_slots.is_empty() {
        return;
    }
    let liveness = compute_liveness(function);
    let sites = safepoints(function, &liveness);
    let plan = Plan {
        sites: sites.iter().map(|(site, live)| (*site, live)).collect(),
        owners: function
            .root_slots
            .iter()
            .map(|(value, slot)| (*slot, *value))
            .collect(),
    };
    let mut clears = planned_clears(function, &plan);
    for block in &mut function.blocks {
        let Some(mut planned) = clears.remove(&block.id) else {
            continue;
        };
        let original = std::mem::take(&mut block.instructions);
        let mut instructions = Vec::with_capacity(original.len());
        for (index, instruction) in original.into_iter().enumerate() {
            instructions.extend(planned.before.remove(&index).unwrap_or_default());
            instructions.push(instruction);
        }
        instructions.append(&mut planned.terminator);
        block.instructions = instructions;
    }
}

/// The clears of each reachable block, from the entry states of the fixed
/// point.
fn planned_clears(function: &Function, plan: &Plan<'_>) -> BTreeMap<BlockId, BlockClears> {
    let entries = entry_states(function, plan);
    let mut clears = BTreeMap::new();
    for block in &function.blocks {
        let Some(entry) = entries.get(&block.id) else {
            continue;
        };
        let mut state = entry.clone();
        let mut planned = BlockClears::default();
        walk_block(function, block.id, &mut state, plan, Some(&mut planned));
        clears.insert(block.id, planned);
    }
    clears
}

/// The may-hold state at the entry of each reachable block: the union over
/// every incoming edge, unwind edges included, with the entry starting empty
/// because the frame clears every slot on entry.
fn entry_states(function: &Function, plan: &Plan<'_>) -> BTreeMap<BlockId, MayHold> {
    let mut entries = BTreeMap::from([(function.entry, MayHold::new())]);
    let mut pending = vec![function.entry];
    while let Some(id) = pending.pop() {
        let (Some(block), Some(mut state)) = (function.block(id), entries.get(&id).cloned()) else {
            continue;
        };
        walk_block(function, id, &mut state, plan, None);
        for successor in block.terminator.successors() {
            let entry = entries.entry(successor);
            let known = matches!(entry, std::collections::btree_map::Entry::Occupied(_));
            let slots = entry.or_default();
            let before = slots.len();
            slots.extend(state.iter().copied());
            if !known || slots.len() != before {
                pending.push(successor);
            }
        }
    }
    entries
}

/// Walks block `id` from `state`, clearing before each safepoint every slot
/// whose value is dead there, and records the clears in `out` when given.
fn walk_block(
    function: &Function,
    id: BlockId,
    state: &mut MayHold,
    plan: &Plan<'_>,
    mut out: Option<&mut BlockClears>,
) {
    let Some(block) = function.block(id) else {
        return;
    };
    for (index, instruction) in block.instructions.iter().enumerate() {
        if let Some(live) = plan.sites.get(&Site::Instruction(id, index)) {
            let slow = instruction.kind.has_slow_path();
            let cleared = clear_dead(state, live, plan, slow);
            if let Some(out) = out.as_deref_mut() {
                out.before.entry(index).or_default().extend(cleared);
            }
        }
        apply(state, instruction);
    }
    if let Some(live) = plan.sites.get(&Site::Terminator(id)) {
        let cleared = clear_dead(state, live, plan, false);
        if let Some(out) = out {
            out.terminator.extend(cleared);
        }
    }
}

/// The clears of the slots of `state` whose value is not in `live`; a full
/// clear also removes the slot from `state`, a slow-path one does not.
fn clear_dead(
    state: &mut MayHold,
    live: &BTreeSet<ValueId>,
    plan: &Plan<'_>,
    slow: bool,
) -> Vec<Instruction> {
    let dead: Vec<u32> = state
        .iter()
        .copied()
        .filter(|slot| {
            plan.owners
                .get(slot)
                .is_none_or(|value| !live.contains(value))
        })
        .collect();
    if !slow {
        for slot in &dead {
            state.remove(slot);
        }
    }
    dead.into_iter().map(|slot| clear(slot, slow)).collect()
}

/// The effect of `instruction` on the slots that may hold their value: a
/// store, also on a slow path only, may fill its slot; a full clear empties
/// it. A slow-path clear leaves the slot as the fast path does.
pub(crate) fn apply(state: &mut MayHold, instruction: &Instruction) {
    match instruction.kind {
        InstructionKind::RootStore { slot, .. }
        | InstructionKind::SlowPathRootStore { slot, .. } => {
            state.insert(slot);
        }
        InstructionKind::RootClear { slot } => {
            state.remove(&slot);
        }
        _ => {}
    }
}

/// The clear of `slot`, on the slow path only when `slow`.
fn clear(slot: u32, slow: bool) -> Instruction {
    let kind = if slow {
        InstructionKind::SlowPathRootClear { slot }
    } else {
        InstructionKind::RootClear { slot }
    };
    Instruction {
        result: None,
        kind,
        representation: None,
        effects: Effects::WRITES_STATE,
        span: None,
    }
}
