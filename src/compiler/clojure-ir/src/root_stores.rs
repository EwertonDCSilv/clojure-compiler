//! Root stores of the GC plan (D40 of #498).
//!
//! A rooted value is stored in its slot right after its definition: after the
//! instruction that produces it, or at the start of the block whose parameter
//! it is, behind a landing block's leading `RestoreState`. The collector does
//! not move objects and slots are never reused, so a slot keeps its value from
//! that store until the function returns.
//!
//! GC: [`prove_root_stores`] checks that claim instead of trusting it. A
//! forward *must* dataflow over every reachable edge, unwind edges included,
//! finds which value each slot certainly holds; every heap-capable value live
//! across a safepoint must be the certain content of its own slot there.

use crate::analysis::Site;
use crate::{BlockId, Effects, Function, Instruction, InstructionKind, ValueId, VerifyError};
use std::collections::{BTreeMap, BTreeSet};

/// The value each root slot certainly holds at one program point.
type SlotContents = BTreeMap<u32, ValueId>;

/// Removes every `RootStore` of `function`, so planning can start over.
pub(crate) fn strip_root_stores(function: &mut Function) {
    for block in &mut function.blocks {
        block
            .instructions
            .retain(|instruction| !matches!(instruction.kind, InstructionKind::RootStore { .. }));
    }
}

/// Inserts one `RootStore` right after the definition of each value that
/// `function.root_slots` assigns a slot.
pub(crate) fn insert_root_stores(function: &mut Function) {
    let slots = &function.root_slots;
    for block in &mut function.blocks {
        let mut parameters: Vec<_> = block
            .parameters
            .iter()
            .filter_map(|parameter| store(slots, parameter.value))
            .collect();
        let leading = block
            .instructions
            .iter()
            .take_while(|instruction| {
                matches!(instruction.kind, InstructionKind::RestoreState { .. })
            })
            .count();
        let original = std::mem::take(&mut block.instructions);
        let mut instructions = Vec::with_capacity(original.len() + parameters.len());
        for (index, instruction) in original.into_iter().enumerate() {
            if index == leading {
                instructions.append(&mut parameters);
            }
            let stored = instruction.result.and_then(|value| store(slots, value));
            instructions.push(instruction);
            instructions.extend(stored);
        }
        instructions.append(&mut parameters);
        block.instructions = instructions;
    }
}

/// The store of `value` in its slot, or `None` when it has no slot.
fn store(slots: &BTreeMap<ValueId, u32>, value: ValueId) -> Option<Instruction> {
    let slot = *slots.get(&value)?;
    Some(Instruction {
        result: None,
        kind: InstructionKind::RootStore { value, slot },
        representation: None,
        effects: Effects::WRITES_STATE,
        span: None,
    })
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
    let entries = entry_contents(function);
    let mut sites = safepoints.iter().peekable();
    for block in &function.blocks {
        // An unreachable block never runs, so its safepoints need no proof.
        let mut contents = entries.get(&block.id).cloned();
        for (index, instruction) in block.instructions.iter().enumerate() {
            while let Some((site, live)) =
                sites.next_if(|(site, _)| *site == Site::Instruction(block.id, index))
            {
                check_site(function, contents.as_ref(), *site, live)?;
            }
            if let Some(contents) = contents.as_mut() {
                apply(contents, instruction);
            }
        }
        while let Some((site, live)) =
            sites.next_if(|(site, _)| *site == Site::Terminator(block.id))
        {
            check_site(function, contents.as_ref(), *site, live)?;
        }
    }
    Ok(())
}

/// Checks one safepoint: each heap-capable value of `live` is the content of
/// its slot. `contents` is `None` in an unreachable block.
fn check_site(
    function: &Function,
    contents: Option<&SlotContents>,
    site: Site,
    live: &BTreeSet<ValueId>,
) -> Result<(), VerifyError> {
    let Some(contents) = contents else {
        return Ok(());
    };
    let heap = live.iter().filter(|value| {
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

/// Checks that each `RootStore` writes its value's own slot.
fn check_store_targets(function: &Function) -> Result<(), VerifyError> {
    for instruction in function.blocks.iter().flat_map(|block| &block.instructions) {
        let InstructionKind::RootStore { value, slot } = instruction.kind else {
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

/// The effect of `instruction` on the slot contents.
fn apply(contents: &mut SlotContents, instruction: &Instruction) {
    if let InstructionKind::RootStore { value, slot } = instruction.kind {
        contents.insert(slot, value);
    }
}

/// The slots that hold the same value in both `left` and `right`.
fn meet(left: &SlotContents, right: &SlotContents) -> SlotContents {
    left.iter()
        .filter(|(slot, value)| right.get(slot) == Some(value))
        .map(|(slot, value)| (*slot, *value))
        .collect()
}
