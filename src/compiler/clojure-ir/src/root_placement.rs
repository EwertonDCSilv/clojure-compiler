//! Placement of the root stores of the GC plan (D60 and D61 of #510).
//!
//! [`crate::plan_roots`] gives a slot to each heap-capable value live across a
//! safepoint, except a value the caller roots ([`argv_rooted`]). This module
//! places the stores of those slots:
//! - a value with a safepoint in a loop that does not contain its definition is
//!   *hoisted*: stored once, right after its definition, so the loop does not
//!   repeat the store;
//! - every other value is *sunk*: stored right before each safepoint that needs
//!   it and whose slot may not already hold it, so a path without a safepoint
//!   stores nothing;
//! - at a checked `Unary` or `Binary` operation, whose only safepoint is its
//!   slow path, a sunk value gets a `SlowPathRootStore`, which the final
//!   lowering emits on that cold path only; the slot is not known to hold the
//!   value after the operation. When a later *hot* safepoint of the same
//!   block ([`crate::slow_paths`]) also needs the value, it gets one full
//!   store there instead (#1465): every later slow path would repeat the
//!   slow-path store, and in code whose operations all take the slow path,
//!   such as double arithmetic, that cost one store per value and operation.
//!   Checked operations on fixnums keep their slow-path stores, so the fast
//!   path of such a loop stays free of stores.
//!
//! GC: the strict verifier proves the placed stores (`prove_root_stores`), so a
//! placement defect is a diagnostic, never a missing root. Values with
//! disjoint lives may share a slot ([`crate::slot_coloring`]); a store of one
//! then overwrites the other after its last use. The frame clears each slot
//! to nil on entry, so a slot that a path has not stored yet holds nil or an
//! earlier value, never garbage.
//! [`crate::root_clears`] then clears the slots of dead values (#1457).

use crate::analysis::Site;
use crate::slow_paths::HotSites;
use crate::verify::{dominators, predecessors, reachable_blocks};
use crate::{
    BlockId, Effects, Function, FunctionAbi, Instruction, InstructionKind, Terminator, ValueId,
};
use std::collections::{BTreeMap, BTreeSet};

/// The value each root slot certainly holds at one program point.
type SlotContents = BTreeMap<u32, ValueId>;

/// The stores to insert into one block: before instruction `index`, and before
/// the terminator.
#[derive(Default)]
struct BlockStores {
    before: BTreeMap<usize, Vec<Instruction>>,
    terminator: Vec<Instruction>,
}

/// The values of `function` that its caller already roots (D61 of #510).
///
/// In a tagged function, each fixed argument that the arity dispatch loads from
/// `argv` into a method block reached only from that dispatch, then each block
/// parameter that receives only such values on every edge, and each copy of
/// one. GC: every caller passes `argv` inside the shadow stack and keeps it
/// there for the whole call, so these values stay reachable. The rest list of
/// a variadic method is allocated by the callee and is never included, nor is
/// any value of a private entry, whose arguments arrive in registers.
pub(crate) fn argv_rooted(function: &Function) -> BTreeSet<ValueId> {
    if function.abi != FunctionAbi::Tagged {
        return BTreeSet::new();
    }
    let edges = incoming_edges(function);
    let seeds: BTreeSet<ValueId> = argv_arguments(function, &edges).into_keys().collect();
    let sources = candidate_sources(function, &edges);
    let mut rooted: BTreeSet<ValueId> = seeds.iter().chain(sources.keys()).copied().collect();
    // Greatest fixed point: drop each candidate that may hold another value.
    loop {
        let dropped: Vec<ValueId> = sources
            .iter()
            .filter(|(value, _)| rooted.contains(value) && !seeds.contains(value))
            .filter(|(_, holds)| {
                holds.is_empty()
                    || holds
                        .iter()
                        .any(|held| !held.is_some_and(|held| rooted.contains(&held)))
            })
            .map(|(value, _)| *value)
            .collect();
        if dropped.is_empty() {
            return rooted;
        }
        for value in dropped {
            rooted.remove(&value);
        }
    }
}

/// The `argv` words that each value of [`argv_rooted`] may hold (#1514): its
/// own word for a fixed argument, and the union of the words of the values a
/// block parameter or copy may hold. A least fixed point; every set is
/// non-empty and bounded by the largest fixed arity.
pub(crate) fn argv_words(function: &Function) -> BTreeMap<ValueId, BTreeSet<u32>> {
    let rooted = argv_rooted(function);
    if rooted.is_empty() {
        return BTreeMap::new();
    }
    let edges = incoming_edges(function);
    let mut words: BTreeMap<ValueId, BTreeSet<u32>> = argv_arguments(function, &edges)
        .into_iter()
        .map(|(value, word)| (value, BTreeSet::from([word])))
        .collect();
    let sources = candidate_sources(function, &edges);
    loop {
        let mut changed = false;
        for (value, holds) in sources.iter().filter(|(value, _)| rooted.contains(value)) {
            let held: BTreeSet<u32> = holds
                .iter()
                .flatten()
                .filter_map(|held| words.get(held))
                .flatten()
                .copied()
                .collect();
            let known = words.entry(*value).or_default();
            let before = known.len();
            known.extend(held);
            changed |= known.len() != before;
        }
        if !changed {
            return words;
        }
    }
}

/// For each block parameter and copy, the values it may hold: the argument of
/// each incoming edge at its position, `None` for an edge without one, or the
/// copied value.
fn candidate_sources(
    function: &Function,
    edges: &BTreeMap<BlockId, Vec<Option<Vec<ValueId>>>>,
) -> BTreeMap<ValueId, Vec<Option<ValueId>>> {
    let mut sources = BTreeMap::new();
    for block in &function.blocks {
        let entries = edges.get(&block.id).map(Vec::as_slice).unwrap_or_default();
        for (position, parameter) in block.parameters.iter().enumerate() {
            let holds = entries
                .iter()
                .map(|arguments| {
                    arguments
                        .as_ref()
                        .and_then(|arguments| arguments.get(position).copied())
                })
                .collect();
            sources.insert(parameter.value, holds);
        }
        for instruction in &block.instructions {
            if let (InstructionKind::Copy(source), Some(result)) =
                (&instruction.kind, instruction.result)
            {
                sources.insert(result, vec![Some(*source)]);
            }
        }
    }
    sources
}

/// The argument lists of every edge into each block, in deterministic order;
/// `None` for an edge that passes no explicit arguments (an arity dispatch or
/// an invoke).
fn incoming_edges(function: &Function) -> BTreeMap<BlockId, Vec<Option<Vec<ValueId>>>> {
    let mut edges: BTreeMap<BlockId, Vec<Option<Vec<ValueId>>>> = BTreeMap::new();
    for block in &function.blocks {
        let mut add = |target: BlockId, arguments: Option<&Vec<ValueId>>| {
            edges.entry(target).or_default().push(arguments.cloned());
        };
        match &block.terminator {
            Terminator::Branch { target, arguments } => add(*target, Some(arguments)),
            Terminator::CondBranch {
                then_target,
                then_arguments,
                else_target,
                else_arguments,
                ..
            } => {
                add(*then_target, Some(then_arguments));
                add(*else_target, Some(else_arguments));
            }
            terminator => {
                for target in terminator.successors() {
                    add(target, None);
                }
            }
        }
    }
    edges
}

/// The fixed parameters of each method block whose only entry is the arity
/// dispatch that fills them from `argv`, each with its `argv` word.
fn argv_arguments(
    function: &Function,
    edges: &BTreeMap<BlockId, Vec<Option<Vec<ValueId>>>>,
) -> BTreeMap<ValueId, u32> {
    let mut seeds = BTreeMap::new();
    for block in &function.blocks {
        let Terminator::ArityDispatch(methods) = &block.terminator else {
            continue;
        };
        for method in methods {
            let only_entry = edges
                .get(&method.target)
                .is_some_and(|entries| entries.len() == 1);
            let Some(target) = function.block(method.target).filter(|_| only_entry) else {
                continue;
            };
            let fixed = usize::try_from(method.arity.fixed).unwrap_or(usize::MAX);
            seeds.extend(
                target
                    .parameters
                    .iter()
                    .take(fixed)
                    .zip(0..)
                    .map(|(parameter, word)| (parameter.value, word)),
            );
        }
    }
    seeds
}

/// Inserts the stores of the slots of `function.root_slots`, whose
/// safepoints and live sets are `sites`, as the module documentation states.
pub(crate) fn place_root_stores(function: &mut Function, sites: &[(Site, BTreeSet<ValueId>)]) {
    let hoisted = hoisted_values(function, sites);
    let hot = HotSites::new(function);
    let mut stores = sunk_stores(function, sites, &hoisted, &hot);
    let slots = function.root_slots.clone();
    for block in &mut function.blocks {
        let mut planned = stores.remove(&block.id).unwrap_or_default();
        let original = std::mem::take(&mut block.instructions);
        let mut instructions = Vec::with_capacity(original.len());
        let leading = original
            .iter()
            .take_while(|instruction| {
                matches!(instruction.kind, InstructionKind::RestoreState { .. })
            })
            .count();
        let mut parameters: Vec<Instruction> = block
            .parameters
            .iter()
            .filter(|parameter| hoisted.contains(&parameter.value))
            .filter_map(|parameter| store(&slots, parameter.value, false))
            .collect();
        for (index, instruction) in original.into_iter().enumerate() {
            if index == leading {
                instructions.append(&mut parameters);
            }
            instructions.extend(planned.before.remove(&index).unwrap_or_default());
            let result = instruction.result.filter(|value| hoisted.contains(value));
            instructions.push(instruction);
            instructions.extend(result.and_then(|value| store(&slots, value, false)));
        }
        instructions.append(&mut parameters);
        instructions.append(&mut planned.terminator);
        block.instructions = instructions;
    }
}

/// The slotted values with a safepoint inside a loop that does not contain
/// their definition.
fn hoisted_values(function: &Function, sites: &[(Site, BTreeSet<ValueId>)]) -> BTreeSet<ValueId> {
    let nesting = loop_nesting(function);
    let definitions = definition_blocks(function);
    let empty = BTreeSet::new();
    let mut hoisted = BTreeSet::new();
    for (site, live) in sites {
        let inside = nesting.get(&site_block(*site)).unwrap_or(&empty);
        for value in live
            .iter()
            .filter(|value| function.root_slots.contains_key(value))
        {
            let defined = definitions
                .get(value)
                .and_then(|block| nesting.get(block))
                .unwrap_or(&empty);
            if !inside.is_subset(defined) {
                hoisted.insert(*value);
            }
        }
    }
    hoisted
}

/// The block of `site`.
fn site_block(site: Site) -> BlockId {
    match site {
        Site::Instruction(block, _) | Site::Terminator(block) => block,
    }
}

/// The block that defines each value: as a parameter or by an instruction.
fn definition_blocks(function: &Function) -> BTreeMap<ValueId, BlockId> {
    let mut definitions = BTreeMap::new();
    for block in &function.blocks {
        for parameter in &block.parameters {
            definitions.insert(parameter.value, block.id);
        }
        for value in block
            .instructions
            .iter()
            .filter_map(|instruction| instruction.result)
        {
            definitions.insert(value, block.id);
        }
    }
    definitions
}

/// The headers of the natural loops that contain each reachable block. A back
/// edge goes from a block to one of its dominators; its loop is the header and
/// every block that reaches the edge's source without passing the header.
/// O(blocks × edges) per back edge.
fn loop_nesting(function: &Function) -> BTreeMap<BlockId, BTreeSet<BlockId>> {
    let blocks = function
        .blocks
        .iter()
        .map(|block| (block.id, block))
        .collect();
    let (Ok(reachable), Ok(predecessors)) = (
        reachable_blocks(function, &blocks),
        predecessors(function, &blocks),
    ) else {
        // INVARIANT: a verified function has no edge to a missing block; for
        // any other, no loop is assumed and every value is sunk, which the
        // strict verifier then checks.
        return BTreeMap::new();
    };
    let dominators = dominators(function.entry, &reachable, &predecessors);
    let mut nesting: BTreeMap<BlockId, BTreeSet<BlockId>> = BTreeMap::new();
    for (&source, dominated_by) in &dominators {
        for header in function
            .block(source)
            .map(|block| block.terminator.successors())
            .unwrap_or_default()
        {
            if !dominated_by.contains(&header) {
                continue;
            }
            let body = natural_loop(header, source, &predecessors, &reachable);
            for block in body {
                nesting.entry(block).or_default().insert(header);
            }
        }
    }
    nesting
}

/// The blocks of the natural loop of the back edge `source` → `header`: the
/// header and every reachable block that reaches `source` without passing it.
fn natural_loop(
    header: BlockId,
    source: BlockId,
    predecessors: &BTreeMap<BlockId, BTreeSet<BlockId>>,
    reachable: &BTreeSet<BlockId>,
) -> BTreeSet<BlockId> {
    let mut body = BTreeSet::from([header]);
    let mut pending = vec![source];
    while let Some(block) = pending.pop() {
        if body.insert(block) {
            let incoming = predecessors.get(&block).into_iter().flatten();
            pending.extend(incoming.filter(|pred| reachable.contains(pred)));
        }
    }
    body
}

/// The stores of the sunk values, by block: a forward walk in reverse
/// postorder over the reachable blocks, with the slot contents of each block's
/// end. A block with an unvisited predecessor, a back edge, starts with no slot
/// known, which is exact for a sunk value: it is defined inside every loop of
/// its safepoints, so no store of it reaches the loop header. `hot` names the
/// safepoints whose needs promote a slow-path store.
fn sunk_stores(
    function: &Function,
    sites: &[(Site, BTreeSet<ValueId>)],
    hoisted: &BTreeSet<ValueId>,
    hot: &HotSites,
) -> BTreeMap<BlockId, BlockStores> {
    let mut by_block: BTreeMap<BlockId, Vec<(Site, &BTreeSet<ValueId>)>> = BTreeMap::new();
    for (site, live) in sites {
        by_block
            .entry(site_block(*site))
            .or_default()
            .push((*site, live));
    }
    let mut predecessors: BTreeMap<BlockId, Vec<BlockId>> = BTreeMap::new();
    for block in &function.blocks {
        for successor in block.terminator.successors() {
            predecessors.entry(successor).or_default().push(block.id);
        }
    }
    let mut ends: BTreeMap<BlockId, SlotContents> = BTreeMap::new();
    let mut stores = BTreeMap::new();
    for block in reverse_postorder(function) {
        let incoming = predecessors.get(&block).into_iter().flatten();
        let mut contents = meet_all(incoming.map(|pred| ends.get(pred)));
        let planned: &mut BlockStores = stores.entry(block).or_default();
        let block_sites = by_block.remove(&block).unwrap_or_default();
        let last_hot = last_hot_needs(&block_sites, |site| hot.is_hot(function, site));
        for (position, (site, live)) in block_sites.into_iter().enumerate() {
            let needs = Needs {
                live,
                last_hot: &last_hot,
                position,
            };
            let placed = stores_at(function, site, needs, hoisted, &mut contents);
            match site {
                Site::Instruction(_, index) => {
                    planned.before.entry(index).or_default().extend(placed)
                }
                Site::Terminator(_) => planned.terminator.extend(placed),
            }
        }
        ends.insert(block, contents);
    }
    stores
}

/// The values a safepoint needs: its live set, and, through the position of
/// the last hot safepoint of its block that needs each value, which values a
/// later hot safepoint also needs.
#[derive(Clone, Copy)]
struct Needs<'a> {
    live: &'a BTreeSet<ValueId>,
    last_hot: &'a BTreeMap<ValueId, usize>,
    position: usize,
}

impl Needs<'_> {
    /// Whether a hot safepoint after this one in the block needs `value`.
    fn later(&self, value: &ValueId) -> bool {
        self.last_hot
            .get(value)
            .is_some_and(|last| *last > self.position)
    }
}

/// For each value in the live set of one of the block's `sites` for which
/// `hot` holds, the position of the last such site. O(total live-set size).
fn last_hot_needs(
    sites: &[(Site, &BTreeSet<ValueId>)],
    hot: impl Fn(Site) -> bool,
) -> BTreeMap<ValueId, usize> {
    let mut last = BTreeMap::new();
    for (position, (site, live)) in sites.iter().enumerate() {
        if hot(*site) {
            last.extend(live.iter().map(|value| (*value, position)));
        }
    }
    last
}

/// The stores that safepoint `site` needs for the sunk values of its live set
/// whose slot `contents` does not already hold them. At a checked operation a
/// value gets a slow-path store, unless a later hot safepoint of the block
/// also needs it (#1465); a full store updates `contents`, and a slow-path one
/// leaves its slot uncertain there.
fn stores_at(
    function: &Function,
    site: Site,
    needs: Needs<'_>,
    hoisted: &BTreeSet<ValueId>,
    contents: &mut SlotContents,
) -> Vec<Instruction> {
    let checked =
        matches!(site, Site::Instruction(block, index) if is_checked(function, block, index));
    let mut placed = Vec::new();
    for value in needs.live.iter().filter(|value| !hoisted.contains(value)) {
        let Some(&slot) = function.root_slots.get(value) else {
            continue;
        };
        if contents.get(&slot) == Some(value) {
            continue;
        }
        let slow = checked && !needs.later(value);
        if slow {
            // After the operation the slot holds the value only if the slow
            // path ran, so its content is no longer certain.
            contents.remove(&slot);
        } else {
            contents.insert(slot, *value);
        }
        placed.extend(store(&function.root_slots, *value, slow));
    }
    // The slow-path stores end the run right before the operation.
    placed.sort_by_key(is_slow_path_root);
    placed
}

/// Whether `instruction` writes a root slot on a slow path only.
pub(crate) fn is_slow_path_root(instruction: &Instruction) -> bool {
    matches!(
        instruction.kind,
        InstructionKind::SlowPathRootStore { .. } | InstructionKind::SlowPathRootClear { .. }
    )
}

/// The slots that every one of `ends` holds with the same value; none when
/// `ends` is empty or one of them is not computed yet.
fn meet_all<'a>(mut ends: impl Iterator<Item = Option<&'a SlotContents>>) -> SlotContents {
    let Some(Some(first)) = ends.next() else {
        return SlotContents::new();
    };
    let mut contents = first.clone();
    for end in ends {
        let Some(end) = end else {
            return SlotContents::new();
        };
        contents.retain(|slot, value| end.get(slot) == Some(value));
    }
    contents
}

/// Whether instruction `index` of `block` is a checked scalar operation, whose
/// only safepoint is its slow path.
fn is_checked(function: &Function, block: BlockId, index: usize) -> bool {
    function
        .block(block)
        .and_then(|block| block.instructions.get(index))
        .is_some_and(|instruction| {
            instruction.effects.may_safepoint() && instruction.kind.has_slow_path()
        })
}

/// The reachable blocks of `function` in reverse postorder from the entry.
fn reverse_postorder(function: &Function) -> Vec<BlockId> {
    let mut visited = BTreeSet::new();
    let mut order = Vec::new();
    let mut stack = vec![(function.entry, false)];
    while let Some((block, done)) = stack.pop() {
        if done {
            order.push(block);
            continue;
        }
        if !visited.insert(block) {
            continue;
        }
        stack.push((block, true));
        let successors = function
            .block(block)
            .map(|body| body.terminator.successors())
            .unwrap_or_default();
        for successor in successors.into_iter().rev() {
            if !visited.contains(&successor) {
                stack.push((successor, false));
            }
        }
    }
    order.reverse();
    order
}

/// The store of `value` in its slot, on the slow path only when `slow`;
/// `None` when it has no slot.
fn store(slots: &BTreeMap<ValueId, u32>, value: ValueId, slow: bool) -> Option<Instruction> {
    let slot = *slots.get(&value)?;
    let kind = if slow {
        InstructionKind::SlowPathRootStore { value, slot }
    } else {
        InstructionKind::RootStore { value, slot }
    };
    Some(Instruction {
        result: None,
        kind,
        representation: None,
        effects: Effects::WRITES_STATE,
        span: None,
    })
}

#[cfg(test)]
#[path = "../tests/unit/root_placement/mod.rs"]
mod tests;
