//! The cached `gc_sp` across the edges of an emitted IR function (#511).
//!
//! Within one Cranelift block, [`FnGen`](crate::FnGen) knows when the
//! global `gc_sp` holds the cached value, and elides a flush of that value
//! (#483). The fact is per block, so the first call of every block flushed
//! again, even after a branch from a block that had just reloaded `gc_sp`,
//! or at the method entry reached through the arity dispatch from the entry
//! load. Here each IR edge records the synchronized value at its jump, and a
//! block inherits it when every incoming edge has been emitted with the
//! same value and the cached `gc_sp` resolves to that value in the block.
//!
//! Blocks are emitted in reverse postorder, so a block's forward edges are
//! all emitted when it is entered, and a loop header, whose back edge comes
//! later, never inherits. An edge emitted without the fact, a push, a frame
//! entry or a call between the record and the jump each leave the block
//! unknown: the reload of a call defines a new value, which the check of the
//! cached `gc_sp` rejects.
//!
//! GC: inheriting elides only stores of the value the global already holds,
//! so the collector and every callee see the same `gc_sp` as before.
//! Exception handlers are separate functions (`cljn_try` callbacks), and a
//! `longjmp` never reaches an IR block of this function.

use super::{reverse_postorder, Emitter};
use clojure_ir::{BlockId, Function};
use cranelift_codegen::ir::Block;
use std::collections::HashMap;

/// The synchronized `gc_sp` that each block's incoming edges carry.
#[derive(Debug)]
pub(super) struct SpEdges<V> {
    /// The number of edges into each block from blocks reachable from the
    /// entry; computed on first use.
    incoming: Option<HashMap<BlockId, usize>>,
    /// The state of each emitted edge into each block: the value the global
    /// `gc_sp` held at the jump, or `None` when unknown.
    emitted: HashMap<BlockId, Vec<Option<V>>>,
    /// The state recorded at the last terminator, which the blocks of an
    /// arity dispatch chain keep.
    last: Option<V>,
}

impl<V> Default for SpEdges<V> {
    fn default() -> Self {
        Self {
            incoming: None,
            emitted: HashMap::new(),
            last: None,
        }
    }
}

impl<V: Copy + PartialEq> SpEdges<V> {
    /// Records that an edge into `target` was emitted with `state`.
    pub(super) fn record(&mut self, target: BlockId, state: Option<V>) {
        self.emitted.entry(target).or_default().push(state);
    }

    /// Records `state` as the one of the terminator being emitted.
    pub(super) fn set_last(&mut self, state: Option<V>) {
        self.last = state;
    }

    /// The state of the terminator being emitted.
    pub(super) fn last(&self) -> Option<V> {
        self.last
    }

    /// The value every incoming edge of `target` carried, when all of them
    /// were emitted and carried the same one.
    pub(super) fn inherited(&mut self, function: &Function, target: BlockId) -> Option<V> {
        let expected = *self
            .incoming
            .get_or_insert_with(|| incoming_edges(function))
            .get(&target)?;
        let states = self.emitted.get(&target)?;
        if states.len() != expected {
            return None;
        }
        let first = states.first().copied().flatten()?;
        states
            .iter()
            .all(|state| *state == Some(first))
            .then_some(first)
    }
}

/// The number of edges into each block from the blocks reachable from the
/// entry, which are the blocks the emitter emits. A block that is the
/// target of both edges of one branch counts two.
fn incoming_edges(function: &Function) -> HashMap<BlockId, usize> {
    let mut counts = HashMap::new();
    for id in reverse_postorder(function) {
        let successors = function
            .block(id)
            .map(|block| block.terminator.successors())
            .unwrap_or_default();
        for successor in successors {
            *counts.entry(successor).or_insert(0) += 1;
        }
    }
    counts
}

impl Emitter<'_, '_> {
    /// Records the synchronized `gc_sp` of the current block for each edge
    /// into `targets`, the successors of the terminator about to be emitted.
    ///
    /// INVARIANT: what the terminator emits before its jumps (edge argument
    /// conversions, the branch test, the arity dispatch chain) never stores
    /// the global `gc_sp` without a call, and the reload after a call defines
    /// a new cached value, which [`FnGen::inherit_synchronized_sp`] rejects at
    /// the target; the dispatch chain only compares `argc`, loads from `argv`
    /// and stores nil in it.
    ///
    /// [`FnGen::inherit_synchronized_sp`]: crate::FnGen::inherit_synchronized_sp
    pub(super) fn record_edges(&mut self, targets: &[BlockId]) {
        let state = self.generator.synchronized_sp();
        self.sp_edges.set_last(state);
        for &target in targets {
            self.sp_edges.record(target, state);
        }
    }

    /// At the entry of block `id`, the current block, inherits the value its
    /// incoming edges all carried ([`SpEdges::inherited`]).
    pub(super) fn inherit_synchronized_sp(&mut self, id: BlockId) {
        if let Some(sp) = self.sp_edges.inherited(self.function, id) {
            self.generator.inherit_synchronized_sp(sp);
        }
    }

    /// Switches to `block` of the arity dispatch chain, whose only
    /// predecessor is the chain's branch just emitted, seals it, and carries
    /// into it the synchronized `gc_sp` recorded before the dispatch: the
    /// cached `gc_sp` of a method block then resolves through the chain to
    /// the entry's value, and the arity error's call needs no flush.
    ///
    /// INVARIANT: no chain block stores the global `gc_sp`. A variadic
    /// method's `cljn_collect_rest` does, in its own branch, after which it
    /// only jumps to the method block, and it reloads `gc_sp`: the value the
    /// method block resolves then differs, and the check rejects it.
    pub(super) fn enter_chain_block(&mut self, block: Block) {
        self.generator.builder.switch_to_block(block);
        match self.sp_edges.last() {
            Some(sp) => self.generator.inherit_synchronized_sp(sp),
            None => self.generator.builder.seal_block(block),
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/ir_backend/sp_edges/mod.rs"]
mod tests;
