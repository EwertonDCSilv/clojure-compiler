//! Clearing of the root slots whose value is dead (#1457).
//!
//! [`crate::root_placement`] stores each slotted value before the safepoints
//! that need it, but a store outlives the value: the slot keeps the object
//! reachable until the next store of the same value or the function's return.
//! The direct path pops a value at the end of its scope, so without clears the
//! integral pipeline retained dead objects, such as a finished tree across the
//! allocations of the next one.
//!
//! After the stores are placed, a forward *may* dataflow finds the values that
//! each slot may hold at each point; values with disjoint lives may share a
//! slot ([`crate::slot_coloring`]). Before a safepoint where one of them is
//! dead, a `RootClear` stores nil; at a checked operation, a
//! `SlowPathRootClear` does so on its slow path only, so the fast path stays
//! free of stores, unless a later hot safepoint of the same block follows
//! ([`crate::slow_paths`], #1465). Then the clear is a full one: the value
//! stays dead, so every later slow path would repeat the slow-path clear. A
//! fully cleared slot is known to hold nothing until a value is stored in it
//! again, so a loop clears at most once per iteration and slot, and a slot
//! that a live value overwrites before the safepoint needs no clear. A run of
//! cold slow paths after many deaths would repeat the same slow-path clears at
//! each of them, so once a slow path would repeat several, they become full
//! clears there (#1467).
//!
//! GC: the strict verifier proves that no safepoint sees a slot that may hold
//! a dead value (`prove_no_retained_roots`). A clear never removes a needed
//! root: a value dead at a point has no use reachable from it, so no later
//! safepoint on any path needs it, and a slot that holds a live value at a
//! safepoint holds only it.

use crate::analysis::{compute_liveness, safepoints, Site};
use crate::slow_paths::HotSites;
use crate::{BlockId, Effects, Function, Instruction, InstructionKind, ValueId};
use std::collections::{BTreeMap, BTreeSet};

/// The values that each root slot may hold at one program point. A slot that
/// is absent holds nil.
pub(crate) type MayHold = BTreeMap<u32, BTreeSet<ValueId>>;

/// The clears to insert into one block: before instruction `index`, and
/// before the terminator.
#[derive(Default)]
struct BlockClears {
    before: BTreeMap<usize, Vec<Instruction>>,
    terminator: Vec<Instruction>,
}

/// What the dataflow needs about `function`: the live set of each safepoint,
/// and which safepoints are hot.
struct Plan<'a> {
    sites: BTreeMap<Site, &'a BTreeSet<ValueId>>,
    hot: HotSites,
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
        hot: HotSites::new(function),
    };
    let mut clears = planned_clears(function, &plan);
    for block in &mut function.blocks {
        let Some(mut planned) = clears.remove(&block.id) else {
            continue;
        };
        let original = std::mem::take(&mut block.instructions);
        let mut instructions = Vec::with_capacity(original.len());
        for (index, instruction) in original.into_iter().enumerate() {
            insert_clears(&mut instructions, planned.before.remove(&index));
            instructions.push(instruction);
        }
        instructions.append(&mut planned.terminator);
        block.instructions = instructions;
    }
}

/// Appends `clears` to `instructions`, which ends right before a safepoint:
/// the slow-path clears last, and the full ones before the run of slow-path
/// stores that ends `instructions`, so the slow-path run stays contiguous
/// with the checked operation that executes it.
fn insert_clears(instructions: &mut Vec<Instruction>, clears: Option<Vec<Instruction>>) {
    let (slow, full): (Vec<_>, Vec<_>) = clears
        .unwrap_or_default()
        .into_iter()
        .partition(crate::root_placement::is_slow_path_root);
    let run = instructions
        .iter()
        .rev()
        .take_while(|instruction| crate::root_placement::is_slow_path_root(instruction))
        .count();
    let at = instructions.len() - run;
    instructions.splice(at..at, full);
    instructions.extend(slow);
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
            if merge_into(entry.or_default(), &state) || !known {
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
    let last = last_hot_site(function, block, plan);
    let mut repeated = BTreeSet::new();
    for (index, instruction) in block.instructions.iter().enumerate() {
        if let Some(live) = plan.sites.get(&Site::Instruction(id, index)) {
            let later = last.is_some_and(|last| last > Site::Instruction(id, index));
            let slow = instruction.kind.has_slow_path() && !later;
            let run = slow_run(&block.instructions, index);
            let dead = dead_at_slow_site(state, &run, live);
            let cleared = if slow {
                clear_on_slow_path(state, &dead, &mut repeated)
            } else {
                clear_dead(state, &dead, false)
            };
            if let Some(out) = out.as_deref_mut() {
                out.before.entry(index).or_default().extend(cleared);
            }
        }
        forget_written(&mut repeated, instruction);
        apply(state, instruction);
    }
    if let Some(live) = plan.sites.get(&Site::Terminator(id)) {
        let dead = dead_at_slow_site(state, &BTreeMap::new(), live);
        let cleared = clear_dead(state, &dead, false);
        if let Some(out) = out {
            out.terminator.extend(cleared);
        }
    }
}

/// The number of slow-path clears that an earlier slow path of the same block
/// already made, from which a slow path makes them full clears instead.
const REPEATS_BEFORE_FULL: usize = 4;

/// The clears of the `dead` slots at a slow path. A slot in `repeated`, which
/// an earlier slow path of the block cleared, would be cleared again by every
/// later one: once at least [`REPEATS_BEFORE_FULL`] of them repeat, they get
/// one full clear here, which empties them in `state`, and the slow paths
/// after it need no clear of them (#1467). Each slot cleared on the slow path
/// joins `repeated`. The clears of a block thus grow with its slots and slow
/// paths, not with their product.
fn clear_on_slow_path(
    state: &mut MayHold,
    dead: &[(u32, ValueId)],
    repeated: &mut BTreeSet<u32>,
) -> Vec<Instruction> {
    let (again, fresh): (Vec<_>, Vec<_>) =
        dead.iter().partition(|(slot, _)| repeated.contains(slot));
    let mut cleared = Vec::with_capacity(dead.len());
    let slow = if again.len() >= REPEATS_BEFORE_FULL {
        cleared.extend(clear_dead(state, &again, false));
        fresh
    } else {
        dead.to_vec()
    };
    repeated.extend(slow.iter().map(|(slot, _)| *slot));
    cleared.extend(clear_dead(state, &slow, true));
    cleared
}

/// Removes from `repeated` the slot that `instruction` stores or fully
/// clears: its next slow-path clear, if any, is not a repeat.
fn forget_written(repeated: &mut BTreeSet<u32>, instruction: &Instruction) {
    if let InstructionKind::RootStore { slot, .. }
    | InstructionKind::SlowPathRootStore { slot, .. }
    | InstructionKind::RootClear { slot } = instruction.kind
    {
        repeated.remove(&slot);
    }
}

/// The last hot safepoint of `block` of `function`, its terminator or an
/// instruction.
fn last_hot_site(function: &Function, block: &crate::Block, plan: &Plan<'_>) -> Option<Site> {
    let terminator = Site::Terminator(block.id);
    if plan.sites.contains_key(&terminator) {
        return Some(terminator);
    }
    (0..block.instructions.len())
        .rev()
        .map(|index| Site::Instruction(block.id, index))
        .find(|site| plan.sites.contains_key(site) && plan.hot.is_hot(function, *site))
}

/// Adds each value that `state` holds to the same slot of `target`, and
/// returns whether `target` grew.
pub(crate) fn merge_into(target: &mut MayHold, state: &MayHold) -> bool {
    let mut grew = false;
    for (slot, values) in state {
        let held = target.entry(*slot).or_default();
        let before = held.len();
        held.extend(values.iter().copied());
        grew |= held.len() != before;
    }
    grew
}

/// The slow-path stores and clears of the run that ends right before
/// instruction `index` of `instructions`, as the checked operation's slow
/// path sees them at its safepoint: for each slot, the value the run stores
/// last, or `None` when it clears the slot last.
pub(crate) fn slow_run(
    instructions: &[Instruction],
    index: usize,
) -> BTreeMap<u32, Option<ValueId>> {
    let before = &instructions[..index.min(instructions.len())];
    let start = before
        .iter()
        .rposition(|instruction| !crate::root_placement::is_slow_path_root(instruction))
        .map_or(0, |position| position + 1);
    let mut run = BTreeMap::new();
    for instruction in &before[start..] {
        match instruction.kind {
            InstructionKind::SlowPathRootStore { slot, value } => {
                run.insert(slot, Some(value));
            }
            InstructionKind::SlowPathRootClear { slot } => {
                run.insert(slot, None);
            }
            _ => {}
        }
    }
    run
}

/// The slots that may hold a value not in `live` at the safepoint right after
/// `run`, each with the first such value, in slot order. On the slow path that
/// executes the run, a slot it writes holds what it wrote last; every other
/// slot holds what `state` says. O(slots + run), without copying `state`.
pub(crate) fn dead_at_slow_site(
    state: &MayHold,
    run: &BTreeMap<u32, Option<ValueId>>,
    live: &BTreeSet<ValueId>,
) -> Vec<(u32, ValueId)> {
    let mut dead: Vec<(u32, ValueId)> = state
        .iter()
        .filter(|(slot, _)| !run.contains_key(slot))
        .filter_map(|(slot, held)| {
            let value = held.iter().find(|value| !live.contains(value))?;
            Some((*slot, *value))
        })
        .collect();
    dead.extend(run.iter().filter_map(|(slot, value)| {
        value
            .filter(|value| !live.contains(value))
            .map(|value| (*slot, value))
    }));
    dead.sort_unstable();
    dead
}

/// The clears of the `dead` slots, as [`dead_at_slow_site`] finds them; a
/// full clear also removes the slot from `state`, a slow-path one does not.
fn clear_dead(state: &mut MayHold, dead: &[(u32, ValueId)], slow: bool) -> Vec<Instruction> {
    if !slow {
        for (slot, _) in dead {
            state.remove(slot);
        }
    }
    dead.iter().map(|(slot, _)| clear(*slot, slow)).collect()
}

/// The effect of `instruction` on the values the slots may hold: a store
/// replaces its slot's values, a store on a slow path only may add its value,
/// and a full clear empties the slot. A slow-path clear leaves the slot as
/// the fast path does.
pub(crate) fn apply(state: &mut MayHold, instruction: &Instruction) {
    match instruction.kind {
        InstructionKind::RootStore { slot, value } => {
            state.insert(slot, BTreeSet::from([value]));
        }
        InstructionKind::SlowPathRootStore { slot, value } => {
            state.entry(slot).or_default().insert(value);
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
