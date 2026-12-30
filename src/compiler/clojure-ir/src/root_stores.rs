//! Proof of the root stores of the GC plan (D40 of #498, D60 and D61 of #510).
//!
//! [`crate::root_placement`] places the stores: after a definition, before a
//! safepoint, or on a checked operation's slow path only. Values with
//! disjoint lives may share a slot ([`crate::slot_coloring`], #1465). The
//! collector does not move objects, so a slot keeps a stored value until the
//! next store or clear of the slot, or the function's return.
//!
//! GC: [`prove_root_stores`] checks the placement instead of trusting it. A
//! forward *must* dataflow over every reachable edge, unwind edges included,
//! finds which value each slot certainly holds. Every heap-capable value live
//! across a safepoint must be the certain content of its own slot there, or
//! a value the caller roots through `argv`. A `SlowPathRootStore` counts only
//! at the safepoint of the checked operation right after it; a clear, also a
//! slow-path one, makes its slot's content unknown from the safepoint on.
//!
//! [`prove_no_retained_roots`] checks the clears of [`crate::root_clears`]
//! (#1457) the same way: a forward *may* dataflow finds the values each slot
//! may hold, and no safepoint may see a slot that may hold a value dead
//! there. A `SlowPathRootClear` counts only at the safepoint right after it.

use crate::analysis::Site;
use crate::root_clears::MayHold;
use crate::root_placement::is_slow_path_root;
use crate::{BlockId, Function, Instruction, InstructionKind, ValueId, VerifyError};
use std::collections::{BTreeMap, BTreeSet};

/// The value each root slot certainly holds at one program point.
type SlotContents = BTreeMap<u32, ValueId>;

/// Removes every root store and clear of `function`, `argv` clears included,
/// so planning can start over.
pub(crate) fn strip_root_stores(function: &mut Function) {
    for block in &mut function.blocks {
        block.instructions.retain(|instruction| {
            !matches!(
                instruction.kind,
                InstructionKind::RootStore { .. }
                    | InstructionKind::SlowPathRootStore { .. }
                    | InstructionKind::RootClear { .. }
                    | InstructionKind::SlowPathRootClear { .. }
                    | InstructionKind::ArgvClear { .. }
            )
        });
    }
}

/// Proves that at every site of `safepoints` each heap-capable live value is
/// the certain content of its slot. Assumes every such value has a slot and
/// that `safepoints` lists sites in block and instruction order, as
/// [`crate::analysis::safepoints`] does. Each block is walked once:
/// O(instructions + sum of live-set sizes) after the dataflow.
///
/// # Errors
///
/// A store into a slot that is not its value's own, or the first live value
/// whose slot may not hold it at a safepoint, as a Portuguese diagnostic.
pub(crate) fn prove_root_stores(
    function: &Function,
    safepoints: &[(Site, BTreeSet<ValueId>)],
) -> Result<(), VerifyError> {
    check_store_targets(function)?;
    check_slow_path_stores(function)?;
    let entries = entry_contents(function);
    let exempt = crate::root_placement::argv_rooted(function);
    let mut sites = safepoints.iter().peekable();
    for block in &function.blocks {
        // An unreachable block never runs, so its safepoints need no proof.
        let mut contents = entries.get(&block.id).cloned();
        // The slow-path stores and clears of the next instruction, a checked
        // operation.
        let mut slow = SlowRun::default();
        for (index, instruction) in block.instructions.iter().enumerate() {
            let in_run = slow.record(instruction);
            if let Some(contents) = contents.as_mut().filter(|_| in_run) {
                apply(contents, instruction);
            }
            if in_run {
                continue;
            }
            let at_site = contents.as_ref().map(|contents| slow.at_site(contents));
            while let Some((site, live)) =
                sites.next_if(|(site, _)| *site == Site::Instruction(block.id, index))
            {
                check_site(function, at_site.as_ref(), *site, live, &exempt)?;
            }
            if let Some(contents) = contents.as_mut() {
                apply(contents, instruction);
            }
            slow = SlowRun::default();
        }
        while let Some((site, live)) =
            sites.next_if(|(site, _)| *site == Site::Terminator(block.id))
        {
            check_site(function, contents.as_ref(), *site, live, &exempt)?;
        }
    }
    Ok(())
}

/// The slow-path stores of the run before one checked operation, by slot.
#[derive(Default)]
struct SlowRun {
    stores: SlotContents,
}

impl SlowRun {
    /// Records `instruction` when it belongs to a run, and returns whether it
    /// does.
    fn record(&mut self, instruction: &Instruction) -> bool {
        match instruction.kind {
            InstructionKind::SlowPathRootStore { value, slot } => {
                self.stores.insert(slot, value);
            }
            InstructionKind::SlowPathRootClear { slot } => {
                self.stores.remove(&slot);
            }
            _ => return false,
        }
        true
    }

    /// The slot contents at the operation's safepoint, on its slow path,
    /// from the `contents` after the run, which [`apply`] left without the
    /// slots that the run writes.
    fn at_site(&self, contents: &SlotContents) -> SlotContents {
        let mut at_site = contents.clone();
        at_site.extend(self.stores.iter().map(|(slot, value)| (*slot, *value)));
        at_site
    }
}

/// Proves that no safepoint of `safepoints` sees a root slot that may hold a
/// value dead there, so the collector retains no dead object through the
/// frame (#1457). Same ordering assumption and cost as [`prove_root_stores`].
///
/// # Errors
///
/// The first slot that may hold a dead value at a safepoint, as a Portuguese
/// diagnostic.
pub(crate) fn prove_no_retained_roots(
    function: &Function,
    safepoints: &[(Site, BTreeSet<ValueId>)],
) -> Result<(), VerifyError> {
    let entries = may_hold_entries(function);
    let mut sites = safepoints.iter().peekable();
    for block in &function.blocks {
        // An unreachable block never runs, so its safepoints need no proof.
        let mut state = entries.get(&block.id).cloned();
        for (index, instruction) in block.instructions.iter().enumerate() {
            if is_slow_path_root(instruction) {
                // A slow-path store may fill its slot, also after the
                // operation; a slow-path clear leaves it as the fast path does.
                if let Some(state) = state.as_mut() {
                    crate::root_clears::apply(state, instruction);
                }
                continue;
            }
            while let Some((site, live)) =
                sites.next_if(|(site, _)| *site == Site::Instruction(block.id, index))
            {
                let run = crate::root_clears::slow_run(&block.instructions, index);
                check_retained(state.as_ref(), &run, *site, live)?;
            }
            if let Some(state) = state.as_mut() {
                crate::root_clears::apply(state, instruction);
            }
        }
        while let Some((site, live)) =
            sites.next_if(|(site, _)| *site == Site::Terminator(block.id))
        {
            check_retained(state.as_ref(), &BTreeMap::new(), *site, live)?;
        }
    }
    Ok(())
}

/// Checks that each value that a slot of `state` may hold at `site`, after
/// the slow-path `run` before it, is in `live`; `state` is `None` in an
/// unreachable block.
fn check_retained(
    state: Option<&MayHold>,
    run: &BTreeMap<u32, Option<ValueId>>,
    site: Site,
    live: &BTreeSet<ValueId>,
) -> Result<(), VerifyError> {
    let Some(state) = state else {
        return Ok(());
    };
    match crate::root_clears::dead_at_slow_site(state, run, live).first() {
        Some((slot, value)) => Err(VerifyError::new(format!(
            "r{slot} retém v{}, morto no safepoint {}",
            value.0,
            site.name()
        ))),
        None => Ok(()),
    }
}

/// The values each slot may hold at the entry of each reachable block: the
/// union over every incoming edge, from an empty entry.
fn may_hold_entries(function: &Function) -> BTreeMap<BlockId, MayHold> {
    let mut entries = BTreeMap::from([(function.entry, MayHold::new())]);
    let mut pending = vec![function.entry];
    while let Some(id) = pending.pop() {
        let (Some(block), Some(mut state)) = (function.block(id), entries.get(&id).cloned()) else {
            continue;
        };
        for instruction in &block.instructions {
            crate::root_clears::apply(&mut state, instruction);
        }
        for successor in block.terminator.successors() {
            let entry = entries.entry(successor);
            let known = matches!(entry, std::collections::btree_map::Entry::Occupied(_));
            if crate::root_clears::merge_into(entry.or_default(), &state) || !known {
                pending.push(successor);
            }
        }
    }
    entries
}

/// Checks one safepoint: each heap-capable value of `live` that the caller
/// does not root (`exempt`) is the content of its slot. `contents` is `None` in
/// an unreachable block.
fn check_site(
    function: &Function,
    contents: Option<&SlotContents>,
    site: Site,
    live: &BTreeSet<ValueId>,
    exempt: &BTreeSet<ValueId>,
) -> Result<(), VerifyError> {
    let Some(contents) = contents else {
        return Ok(());
    };
    let heap = live
        .iter()
        .filter(|value| !exempt.contains(value))
        .filter(|value| {
            function
                .representations
                .get(value)
                .is_some_and(|representation| representation.is_heap_capable())
        });
    for value in heap {
        let slot = function.root_slots.get(value);
        if slot.and_then(|slot| contents.get(slot)) != Some(value) {
            return Err(VerifyError::new(format!(
                "v{} sem root inicializado no safepoint {}",
                value.0,
                site.name()
            )));
        }
    }
    Ok(())
}

/// Checks that each root store writes its value's own slot.
fn check_store_targets(function: &Function) -> Result<(), VerifyError> {
    for instruction in function.blocks.iter().flat_map(|block| &block.instructions) {
        let (InstructionKind::RootStore { value, slot }
        | InstructionKind::SlowPathRootStore { value, slot }) = instruction.kind
        else {
            continue;
        };
        match function.root_slots.get(&value) {
            Some(&own) if own == slot => {}
            Some(&own) => {
                return Err(VerifyError::new(format!(
                    "root.store r{slot} recebe v{}, mas o slot de v{} é r{own}",
                    value.0, value.0
                )))
            }
            None => {
                return Err(VerifyError::new(format!(
                    "root.store r{slot} recebe v{}, que não tem root slot",
                    value.0
                )))
            }
        }
    }
    Ok(())
}

/// Checks that each run of `SlowPathRootStore` and `SlowPathRootClear` is
/// followed by the checked operation on whose slow path it is emitted.
fn check_slow_path_stores(function: &Function) -> Result<(), VerifyError> {
    for block in &function.blocks {
        for (index, instruction) in block.instructions.iter().enumerate() {
            if !is_slow_path_root(instruction) {
                continue;
            }
            let next = block.instructions[index + 1..]
                .iter()
                .find(|next| !is_slow_path_root(next));
            let checked =
                next.is_some_and(|next| next.effects.may_safepoint() && next.kind.has_slow_path());
            if !checked {
                return Err(VerifyError::new(format!(
                    "root.store.slow em b{} i{index} sem operação checked em seguida",
                    block.id.0
                )));
            }
        }
    }
    Ok(())
}

/// The slot contents on entry to each reachable block: the meet over its
/// predecessors, iterated to a fixed point. A block is absent until an edge
/// reaches it, so contents only shrink and the iteration terminates.
fn entry_contents(function: &Function) -> BTreeMap<BlockId, SlotContents> {
    let mut entries = BTreeMap::from([(function.entry, SlotContents::new())]);
    let mut pending = vec![function.entry];
    while let Some(id) = pending.pop() {
        let (Some(block), Some(mut contents)) = (function.block(id), entries.get(&id).cloned())
        else {
            continue;
        };
        block
            .instructions
            .iter()
            .for_each(|instruction| apply(&mut contents, instruction));
        for successor in block.terminator.successors() {
            let merged = match entries.get(&successor) {
                Some(previous) => meet(previous, &contents),
                None => contents.clone(),
            };
            if entries.get(&successor) != Some(&merged) {
                entries.insert(successor, merged);
                pending.push(successor);
            }
        }
    }
    entries
}

/// The effect of `instruction` on the certain slot contents: a store fills
/// its slot and a clear empties it. A slow-path store or clear runs only if
/// the next operation takes its slow path, so afterwards its slot is certain
/// only when the store writes the value it already held.
fn apply(contents: &mut SlotContents, instruction: &Instruction) {
    match instruction.kind {
        InstructionKind::RootStore { value, slot } => {
            contents.insert(slot, value);
        }
        InstructionKind::RootClear { slot } | InstructionKind::SlowPathRootClear { slot } => {
            contents.remove(&slot);
        }
        InstructionKind::SlowPathRootStore { value, slot }
            if contents.get(&slot) != Some(&value) =>
        {
            contents.remove(&slot);
        }
        _ => {}
    }
}

/// The slots that hold the same value in both `left` and `right`.
fn meet(left: &SlotContents, right: &SlotContents) -> SlotContents {
    left.iter()
        .filter(|(slot, value)| right.get(slot) == Some(value))
        .map(|(slot, value)| (*slot, *value))
        .collect()
}
