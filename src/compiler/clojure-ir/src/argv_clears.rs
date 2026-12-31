//! Clearing of the `argv` words of dead arguments (#1514).
//!
//! A tagged function reads its fixed arguments from the `argv` of its generic
//! entry without copying them: the caller roots them there for the whole call
//! (D61 of #510). [`crate::plan_roots`] releases the whole `argv` at the entry
//! when no such argument is live at a safepoint (#1510). Otherwise one
//! argument live across a call, such as `s` in `(loop [s (seq s)] …)`, kept
//! every word alive, and with it the head of a seq walked afterwards.
//!
//! This pass stores nil in a word (`ArgvClear`) once every value that may hold
//! it ([`crate::root_placement::argv_words`]) is dead, at the two points after
//! which the call may run unboundedly, as the direct path's clears do (#1511):
//! - at the end of a block whose edge enters a loop from outside it;
//! - right before a call whose result the block returns, a tail call of
//!   another Clojure function, not of a runtime operation.
//!
//! A non-tail call outside a loop gets no clear, so a recursive function such
//! as `fib` keeps its instructions; nor does a tail runtime operation such as
//! `cons`, or a tail call of itself such as `tak`'s, whose frames the native
//! stack keeps alive anyway. A forward dataflow tracks the words not yet
//! cleared, so a path clears each word at most once outside loops, and only a
//! word below the fixed arity of every method that reaches the clear.
//!
//! GC: [`prove_argv_clears`] checks, for the strict verifier, that no safepoint
//! sees a live argument whose word may be cleared and that each clear stays
//! inside `argv`. A clear never removes a needed root: every value that may
//! hold the word is dead at that point, so no later safepoint on any path
//! needs it.

use crate::analysis::{compute_liveness, safepoints, Site};
use crate::verify::{dominators, predecessors, reachable_blocks};
use crate::{
    Block, BlockId, Effects, Function, FunctionAbi, Instruction, InstructionKind, Terminator,
    ValueId, VerifyError,
};
use std::collections::{BTreeMap, BTreeSet};

/// The dataflow state at one program point: the `argv` words of interest, and
/// the smallest fixed arity of the methods that reach the point. For planning
/// the words are those that some path has not cleared yet; for the proof,
/// those that some path has cleared.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct Words {
    words: BTreeSet<u32>,
    bound: u32,
}

impl Words {
    /// Merges `other`, an incoming state, into `self`; returns whether it
    /// changed.
    fn merge(&mut self, other: &Self) -> bool {
        let before = (self.words.len(), self.bound);
        self.words.extend(&other.words);
        self.bound = self.bound.min(other.bound);
        before != (self.words.len(), self.bound)
    }
}

/// What planning needs about `function`.
struct Plan {
    /// For each `argv` word, the values that may hold it.
    holders: BTreeMap<u32, BTreeSet<ValueId>>,
    /// The values that must survive each safepoint.
    sites: BTreeMap<Site, BTreeSet<ValueId>>,
    /// The values that must survive each block's end ([`live_at_end`]).
    at_end: BTreeMap<BlockId, BTreeSet<ValueId>>,
    /// The index of the tail call of each block that ends with one.
    tail_calls: BTreeMap<BlockId, usize>,
    /// The blocks with an edge into a loop from outside it.
    loop_entries: BTreeSet<BlockId>,
}

/// The clears to insert in one block, by the index of the instruction they
/// precede; the block's length stands for its terminator.
type BlockClears = BTreeMap<usize, Vec<u32>>;

/// Inserts the `argv` clears of `function`, whose root stores and clears are
/// already placed, as the module documentation states. A function that
/// releases its whole `argv` at the entry, or that is not tagged, gets none.
/// O(iterations × (instructions + words × values live at a clear point)).
pub(crate) fn place_argv_clears(function: &mut Function) {
    if function.releases_argv || function.abi != FunctionAbi::Tagged {
        return;
    }
    let Some(plan) = plan_of(function) else {
        return;
    };
    let entries = fixed_point(function, |block, state| {
        walk_plan(&plan, block, state, None);
    });
    let mut planned: BTreeMap<BlockId, BlockClears> = BTreeMap::new();
    for block in &function.blocks {
        if let Some(entry) = entries.get(&block.id) {
            let mut clears = BlockClears::new();
            walk_plan(&plan, block, &mut entry.clone(), Some(&mut clears));
            planned.insert(block.id, clears);
        }
    }
    for block in &mut function.blocks {
        if let Some(clears) = planned
            .remove(&block.id)
            .filter(|clears| !clears.is_empty())
        {
            insert_clears(block, clears);
        }
    }
}

/// The facts planning needs, or `None` when no value is rooted by `argv`.
fn plan_of(function: &Function) -> Option<Plan> {
    let mut holders: BTreeMap<u32, BTreeSet<ValueId>> = BTreeMap::new();
    for (value, words) in crate::root_placement::argv_words(function) {
        for word in words {
            holders.entry(word).or_default().insert(value);
        }
    }
    if holders.is_empty() {
        return None;
    }
    let liveness = compute_liveness(function);
    let rooted: BTreeSet<ValueId> = holders.values().flatten().copied().collect();
    let at_end = function
        .blocks
        .iter()
        .map(|block| (block.id, live_at_end(function, block, &liveness, &rooted)))
        .collect();
    let tail_calls = function
        .blocks
        .iter()
        .filter_map(|block| tail_call(function, block).map(|index| (block.id, index)))
        .collect();
    Some(Plan {
        holders,
        sites: safepoints(function, &liveness).into_iter().collect(),
        at_end,
        tail_calls,
        loop_entries: loop_entries(function),
    })
}

/// The values that must survive the end of `block`, after a clear placed
/// before its terminator: those live out of it, an edge argument whose target
/// parameter `rooted`, the values rooted by `argv`, includes, and every operand
/// of an invoke, which is a safepoint. Any other edge argument moves into a
/// parameter with a root slot of its own, so `argv` need not hold it.
fn live_at_end(
    function: &Function,
    block: &Block,
    liveness: &crate::Liveness,
    rooted: &BTreeSet<ValueId>,
) -> BTreeSet<ValueId> {
    let mut live = liveness
        .live_out
        .get(&block.id)
        .cloned()
        .unwrap_or_default();
    let edges: Vec<(BlockId, &Vec<ValueId>)> = match &block.terminator {
        Terminator::Branch { target, arguments } => vec![(*target, arguments)],
        Terminator::CondBranch {
            then_target,
            then_arguments,
            else_target,
            else_arguments,
            ..
        } => vec![
            (*then_target, then_arguments),
            (*else_target, else_arguments),
        ],
        terminator => {
            live.extend(terminator.operands());
            Vec::new()
        }
    };
    for (target, arguments) in edges {
        let Some(target) = function.block(target) else {
            continue;
        };
        let parameters = target.parameters.iter().map(|parameter| parameter.value);
        live.extend(
            parameters
                .zip(arguments)
                .filter(|(parameter, _)| rooted.contains(parameter))
                .map(|(_, argument)| *argument),
        );
    }
    live
}

/// Walks `block` from `state`, the words it has not cleared yet: clears before
/// its tail call, and at its end when it enters a loop, each such word whose
/// holders are all dead there, and records the clears in `out` when given.
fn walk_plan(plan: &Plan, block: &Block, state: &mut Words, out: Option<&mut BlockClears>) {
    let mut points = Vec::new();
    if let Some(&index) = plan.tail_calls.get(&block.id) {
        points.push((index, plan.sites.get(&Site::Instruction(block.id, index))));
    }
    if plan.loop_entries.contains(&block.id) {
        points.push((block.instructions.len(), plan.at_end.get(&block.id)));
    }
    let mut clears = BlockClears::new();
    for (index, live) in points {
        let empty = BTreeSet::new();
        let live = live.unwrap_or(&empty);
        let dead: Vec<u32> = state
            .words
            .iter()
            .copied()
            .filter(|word| *word < state.bound && holders_dead(plan, *word, live))
            .collect();
        for word in &dead {
            state.words.remove(word);
        }
        if !dead.is_empty() {
            clears.entry(index).or_default().extend(dead);
        }
    }
    if let Some(out) = out {
        *out = clears;
    }
}

/// Whether no value that may hold `word` is in `live`.
fn holders_dead(plan: &Plan, word: u32, live: &BTreeSet<ValueId>) -> bool {
    plan.holders
        .get(&word)
        .is_none_or(|holders| holders.is_disjoint(live))
}

/// The index of the call whose result `block` returns ([`returned_value`]),
/// directly or through copies, when it invokes a Clojure function
/// ([`runs_user_code`]) and nothing after it but root stores and clears.
fn tail_call(function: &Function, block: &Block) -> Option<usize> {
    let mut value = returned_value(function, block, MAX_JOINS)?;
    for (index, instruction) in block.instructions.iter().enumerate().rev() {
        if instruction.result != Some(value) {
            if instruction.result.is_some() || instruction.effects.may_safepoint() {
                return None;
            }
            continue;
        }
        match instruction.kind {
            InstructionKind::Copy(source) => value = source,
            _ if runs_user_code(function, instruction) => return Some(index),
            _ => return None,
        }
    }
    None
}

/// Whether `instruction` invokes a Clojure function, which may run for long:
/// a `Call` of another function, a `CallValue` or an `Apply` (#1514). A
/// runtime operation, even one that may call back such as `cons` of a host
/// seq, gets no clear, and the native stack keeps every frame of a recursion
/// without `recur` alive anyway, so a call of `function` itself needs none.
fn runs_user_code(function: &Function, instruction: &Instruction) -> bool {
    match instruction.kind {
        InstructionKind::Call { callee, .. } => Some(callee) != function.own_id,
        InstructionKind::CallValue { .. } | InstructionKind::Apply { .. } => true,
        _ => false,
    }
}

/// Most join blocks crossed when looking for a returned value.
const MAX_JOINS: usize = 4;

/// The value that `block` returns, up to `joins` join blocks away: the operand
/// of its `Return`, or the argument it passes to an empty join block that
/// returns that parameter, as the join of a `cond` in tail position does.
fn returned_value(function: &Function, block: &Block, joins: usize) -> Option<ValueId> {
    match &block.terminator {
        Terminator::Return(value) => Some(*value),
        Terminator::Branch { target, arguments } if joins > 0 => {
            let join = function
                .block(*target)
                .filter(|join| join.instructions.is_empty())?;
            let returned = returned_value(function, join, joins - 1)?;
            let index = join
                .parameters
                .iter()
                .position(|parameter| parameter.value == returned)?;
            arguments.get(index).copied()
        }
        _ => None,
    }
}

/// The blocks with an edge to a loop header that they are not inside: a
/// successor that dominates one of its predecessors but not the block.
/// O(blocks × edges) for the dominators.
fn loop_entries(function: &Function) -> BTreeSet<BlockId> {
    let blocks: BTreeMap<BlockId, &Block> = function
        .blocks
        .iter()
        .map(|block| (block.id, block))
        .collect();
    let (Ok(reachable), Ok(predecessors)) = (
        reachable_blocks(function, &blocks),
        predecessors(function, &blocks),
    ) else {
        // INVARIANT: a verified function has no edge to a missing block; for
        // any other, no clear is placed.
        return BTreeSet::new();
    };
    let dominators = dominators(function.entry, &reachable, &predecessors);
    let dominated =
        |block: &BlockId, by: BlockId| dominators.get(block).is_some_and(|set| set.contains(&by));
    let headers: BTreeSet<BlockId> = predecessors
        .iter()
        .filter(|(header, incoming)| incoming.iter().any(|pred| dominated(pred, **header)))
        .map(|(header, _)| *header)
        .collect();
    function
        .blocks
        .iter()
        .filter(|block| reachable.contains(&block.id))
        .filter(|block| {
            block
                .terminator
                .successors()
                .iter()
                .any(|target| headers.contains(target) && !dominated(&block.id, *target))
        })
        .map(|block| block.id)
        .collect()
}

/// Inserts `clears` into `block` before the instructions they precede: before
/// the run of slow-path root writes that ends right before the instruction, so
/// that run stays contiguous with the checked operation that executes it.
fn insert_clears(block: &mut Block, mut clears: BlockClears) {
    let original = std::mem::take(&mut block.instructions);
    let mut instructions = Vec::with_capacity(original.len() + clears.len());
    for (index, instruction) in original.into_iter().enumerate() {
        splice_clears(&mut instructions, clears.remove(&index));
        instructions.push(instruction);
    }
    splice_clears(
        &mut instructions,
        clears.pop_first().map(|(_, words)| words),
    );
    block.instructions = instructions;
}

/// Appends a clear of each of `words` to `instructions`, before the run of
/// slow-path root writes that ends it.
fn splice_clears(instructions: &mut Vec<Instruction>, words: Option<Vec<u32>>) {
    let Some(words) = words else {
        return;
    };
    let run = instructions
        .iter()
        .rev()
        .take_while(|instruction| crate::root_placement::is_slow_path_root(instruction))
        .count();
    let at = instructions.len() - run;
    instructions.splice(at..at, words.into_iter().map(clear));
}

/// An `ArgvClear` of `word`.
fn clear(word: u32) -> Instruction {
    Instruction {
        result: None,
        kind: InstructionKind::ArgvClear { word },
        representation: None,
        effects: Effects::WRITES_STATE,
        span: None,
    }
}

/// The state at the entry of each block reached from a method of the arity
/// dispatch, by a forward fixed point that applies `walk` to each block. A
/// method's entry starts with its fixed arity as the bound and, as the words
/// of interest, those its arity covers. Planning clears a word only where it
/// is uncleared on some path, so `walk` only removes words there; the proof
/// only adds them. Unwind edges count as edges.
fn fixed_point(function: &Function, walk: impl Fn(&Block, &mut Words)) -> BTreeMap<BlockId, Words> {
    let initial = |fixed: u32| Words {
        words: (0..fixed).collect(),
        bound: fixed,
    };
    entry_fixed_point(function, initial, walk)
}

/// [`fixed_point`] with `initial` giving the entry state of a method of
/// `fixed` fixed arguments.
fn entry_fixed_point(
    function: &Function,
    initial: impl Fn(u32) -> Words,
    walk: impl Fn(&Block, &mut Words),
) -> BTreeMap<BlockId, Words> {
    let mut entries: BTreeMap<BlockId, Words> = BTreeMap::new();
    let mut pending = Vec::new();
    for block in &function.blocks {
        let Terminator::ArityDispatch(methods) = &block.terminator else {
            continue;
        };
        for method in methods {
            let state = initial(method.arity.fixed);
            entries
                .entry(method.target)
                .or_insert(state.clone())
                .merge(&state);
            pending.push(method.target);
        }
    }
    while let Some(id) = pending.pop() {
        let (Some(block), Some(mut state)) = (function.block(id), entries.get(&id).cloned()) else {
            continue;
        };
        walk(block, &mut state);
        for successor in block.terminator.successors() {
            let changed = match entries.get_mut(&successor) {
                Some(known) => known.merge(&state),
                None => entries.insert(successor, state.clone()).is_none(),
            };
            if changed {
                pending.push(successor);
            }
        }
    }
    entries
}

/// Proves the `argv` clears of `function`, whose safepoints and live sets are
/// `sites`: an `ArgvClear` appears only in a tagged function, below the fixed
/// arity of every method reaching it, and no live value at a safepoint may
/// hold a word that some path has cleared, the whole `argv` counting as
/// cleared after the entry of a function that releases it (#1510).
///
/// # Errors
///
/// The first misplaced clear or retained argument, as a Portuguese diagnostic.
pub(crate) fn prove_argv_clears(
    function: &Function,
    sites: &[(Site, BTreeSet<ValueId>)],
) -> Result<(), VerifyError> {
    let has_clear = function.blocks.iter().any(|block| {
        block
            .instructions
            .iter()
            .any(|instruction| matches!(instruction.kind, InstructionKind::ArgvClear { .. }))
    });
    if !has_clear && !function.releases_argv {
        return Ok(());
    }
    if has_clear && function.abi != FunctionAbi::Tagged {
        return Err(VerifyError::new(
            "argv.clear numa função sem entrada genérica",
        ));
    }
    let releases = function.releases_argv;
    let initial = |fixed: u32| Words {
        words: if releases {
            (0..fixed).collect()
        } else {
            BTreeSet::new()
        },
        bound: fixed,
    };
    let entries = entry_fixed_point(function, initial, |block, state| {
        for instruction in &block.instructions {
            if let InstructionKind::ArgvClear { word } = instruction.kind {
                state.words.insert(word);
            }
        }
    });
    let words = crate::root_placement::argv_words(function);
    let mut by_block: BTreeMap<BlockId, Vec<(Site, &BTreeSet<ValueId>)>> = BTreeMap::new();
    for (site, live) in sites {
        by_block
            .entry(site.block())
            .or_default()
            .push((*site, live));
    }
    for block in &function.blocks {
        let Some(entry) = entries.get(&block.id) else {
            continue;
        };
        let block_sites = by_block.remove(&block.id).unwrap_or_default();
        prove_block(block, entry.clone(), &block_sites, &words)?;
    }
    Ok(())
}

/// Proves one block from `state`, its entry's cleared words: each clear below
/// the bound, and no live value of a site in `sites` holding a cleared word.
fn prove_block(
    block: &Block,
    mut state: Words,
    sites: &[(Site, &BTreeSet<ValueId>)],
    words: &BTreeMap<ValueId, BTreeSet<u32>>,
) -> Result<(), VerifyError> {
    let mut sites = sites.iter().peekable();
    for (index, instruction) in block.instructions.iter().enumerate() {
        while let Some((site, live)) = sites.next_if(|(site, _)| site.index() == Some(index)) {
            check_site(*site, live, &state, words)?;
        }
        if let InstructionKind::ArgvClear { word } = instruction.kind {
            if word >= state.bound {
                return Err(VerifyError::new(format!(
                    "argv.clear a{word} em b{} além da aridade fixa {}",
                    block.id.0, state.bound
                )));
            }
            state.words.insert(word);
        }
    }
    for (site, live) in sites {
        check_site(*site, live, &state, words)?;
    }
    Ok(())
}

/// Checks that no value of `live`, the live set of `site`, may hold a word of
/// `state`, the cleared ones.
fn check_site(
    site: Site,
    live: &BTreeSet<ValueId>,
    state: &Words,
    words: &BTreeMap<ValueId, BTreeSet<u32>>,
) -> Result<(), VerifyError> {
    let retained = live.iter().find_map(|value| {
        let held = words.get(value)?;
        held.intersection(&state.words)
            .next()
            .map(|word| (value, *word))
    });
    match retained {
        Some((value, word)) => Err(VerifyError::new(format!(
            "v{} vivo no safepoint {} com a palavra a{word} do argv liberada",
            value.0,
            site.name()
        ))),
        None => Ok(()),
    }
}

#[cfg(test)]
#[path = "../tests/unit/argv_clears/mod.rs"]
mod tests;
