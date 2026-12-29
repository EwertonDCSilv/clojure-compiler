//! Root slot assignment by interference coloring (#1465).
//!
//! [`crate::plan_roots`] roots each heap-capable value live across a
//! safepoint. Two such values may share a slot when they are never live at
//! the same program point: a store of one happens where it is live, so it can
//! only overwrite the other after the other's last use. Sharing shrinks the
//! frame, so the entry writes fewer nils, and the store of a new value takes
//! the place of the clear of a dead one (#1457).
//!
//! Interference is built from definitions, as for register allocation
//! (*Engineering a Compiler*, 2nd ed., §13.4.3, Figure 13.5): in strict SSA,
//! two values live at one point meet where the later one is defined. The
//! coloring is greedy, in `ValueId` order, so it is deterministic. A value
//! first tries the slot of a value it is passed to or receives through a
//! branch argument, so that the parameter of a loop and the value of the next
//! iteration share one slot when their lives allow it; then the lowest free
//! slot; then a new one. The free-slot search is O(slots × members) per value.
//!
//! GC: the coloring is a proposal. The strict verifier rejects two values of
//! one slot that are live at the same safepoint, and its store and retention
//! proofs track slot contents, so a coloring defect is a diagnostic, never a
//! missing root.

use crate::analysis::Liveness;
use crate::{Function, ValueId};
use std::collections::{BTreeMap, BTreeSet};

/// For each value, the values it interferes with.
type Interference = BTreeMap<ValueId, BTreeSet<ValueId>>;

/// The root slot of each value of `values`, which are the values of
/// `function` that need one, given the function's `liveness`.
pub(crate) fn color_slots(
    function: &Function,
    liveness: &Liveness,
    values: &BTreeSet<ValueId>,
) -> BTreeMap<ValueId, u32> {
    let interference = interference(function, liveness, values);
    let hints = branch_hints(function, values);
    let empty = BTreeSet::new();
    let mut slots: BTreeMap<ValueId, u32> = BTreeMap::new();
    let mut members: Vec<Vec<ValueId>> = Vec::new();
    for value in values {
        let neighbours = interference.get(value).unwrap_or(&empty);
        let free = |slot: u32| {
            members[slot as usize]
                .iter()
                .all(|member| !neighbours.contains(member))
        };
        let preferred = hints
            .get(value)
            .into_iter()
            .flatten()
            .filter_map(|hint| slots.get(hint).copied())
            .find(|slot| free(*slot));
        let count = u32::try_from(members.len()).unwrap_or(u32::MAX);
        let slot = preferred
            .or_else(|| (0..count).find(|slot| free(*slot)))
            .unwrap_or(count);
        if slot == count {
            members.push(Vec::new());
        }
        members[slot as usize].push(*value);
        slots.insert(*value, slot);
    }
    slots
}

/// The interference among `values`: two interfere when one is live where the
/// other is defined, after its instruction or at the entry of its block for a
/// parameter. In strict SSA, which the verifier checks, two values live at a
/// common point always meet this way, so this is the whole relation.
/// O(definitions × live-set size).
fn interference(
    function: &Function,
    liveness: &Liveness,
    values: &BTreeSet<ValueId>,
) -> Interference {
    let mut interference = Interference::new();
    let mut add = |defined: ValueId, live: &BTreeSet<ValueId>| {
        if !values.contains(&defined) {
            return;
        }
        for other in live
            .iter()
            .filter(|other| **other != defined && values.contains(other))
        {
            interference.entry(defined).or_default().insert(*other);
            interference.entry(*other).or_default().insert(defined);
        }
    };
    for block in &function.blocks {
        let mut live = liveness
            .live_out
            .get(&block.id)
            .cloned()
            .unwrap_or_default();
        live.extend(block.terminator.operands());
        for instruction in block.instructions.iter().rev() {
            if let Some(result) = instruction.result {
                add(result, &live);
                live.remove(&result);
            }
            live.extend(instruction.kind.operands());
        }
        // The parameters are defined together, so each interferes with the
        // others that are live and with every value live into the block.
        let parameters: Vec<ValueId> = block.parameters.iter().map(|p| p.value).collect();
        live.extend(parameters.iter().filter(|p| values.contains(p)));
        for parameter in parameters {
            add(parameter, &live);
        }
    }
    interference
}

/// For each value of `values`, the values of `values` it is passed to as a
/// branch argument or receives as a block parameter.
fn branch_hints(
    function: &Function,
    values: &BTreeSet<ValueId>,
) -> BTreeMap<ValueId, Vec<ValueId>> {
    let mut hints: BTreeMap<ValueId, Vec<ValueId>> = BTreeMap::new();
    for block in &function.blocks {
        for (target, arguments) in block.terminator.argument_edges() {
            let parameters = function.block(target).map(|target| &target.parameters);
            for (parameter, argument) in parameters.into_iter().flatten().zip(arguments) {
                let pair = (parameter.value, *argument);
                if values.contains(&pair.0) && values.contains(&pair.1) && pair.0 != pair.1 {
                    hints.entry(pair.0).or_default().push(pair.1);
                    hints.entry(pair.1).or_default().push(pair.0);
                }
            }
        }
    }
    hints
}

#[cfg(test)]
#[path = "../tests/unit/slot_coloring/mod.rs"]
mod tests;
