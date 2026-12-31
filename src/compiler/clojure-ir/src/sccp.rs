//! Sparse conditional propagation of value facts (#1163).
//!
//! The analysis follows the SCCP of *Engineering a Compiler* (Cooper and
//! Torczon, 2nd ed., §9.3 and §10.7.1), over the [`Fact`] lattice of
//! [`crate::facts`]: type × fixnum interval. It runs optimistically. A block is
//! evaluated only once an executable edge reaches it, and a block parameter
//! joins the facts of its executable incoming edges only. A conditional branch
//! whose condition has a known truth makes one edge executable.
//!
//! An edge also refines facts. On the edges of a branch on `(< a b)`, `a` and
//! `b` are numbers, and fixnum bounds follow from each other; on the edges of a
//! type test, the tested value has, or lacks, the tested classes; on the edges
//! of any condition, the condition is truthy or falsy. A refined fact reaches
//! the parameters the edge binds, and the blocks whose only predecessor edge
//! it is, through a per-block overlay that they pass on to their own single
//! successors.
//!
//! The facts of values whose kind fixes their representation (calls, loads,
//! constants) come from that representation. Copies, checked arithmetic,
//! comparisons, negation and type tests compute theirs from their operands, so
//! [`crate::verify_facts`] can check a representation narrowed from them.
//!
//! A derived induction of [`crate::sccp_induction`], a parameter `j` that is
//! always `k` times a counter parameter `i`, is narrowed with `i` in every
//! overlay that narrows `i` (#1528).
//!
//! Termination: an instruction's fact only grows (each result joins its old
//! fact), and a block parameter widens its interval after [`WIDEN_AFTER`]
//! changes (§9.3.6), so every fact climbs a finite chain. The round limit
//! [`MAX_ROUNDS`] is a defensive bound; reaching it gives no facts.

use crate::facts::{Fact, TypeSet};
use crate::sccp_induction::{derived_inductions, refine as refine_derived, Derived};
use crate::sccp_transfer::{
    binary, comparison_refinement, constant_fact, declared, tested_classes, truth_refinement,
    type_test, unary, Side,
};
use crate::{
    Block, BlockId, Function, InstructionKind, Representation, Terminator, UnaryOp, ValueId,
};
use std::collections::{BTreeMap, BTreeSet};

/// Changes of a block parameter's fact after which its interval widens.
pub(crate) const WIDEN_AFTER: u32 = 3;
/// Rounds over the blocks after which the analysis gives up.
const MAX_ROUNDS: usize = 10_000;

/// One control-flow edge: its source block and which successor of the source's
/// terminator it is.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct Edge {
    /// Source block.
    pub(crate) from: BlockId,
    /// Successor index in [`Terminator::successors`] order.
    pub(crate) slot: usize,
}

/// The facts of one function, as [`analyze`] computes them.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    values: BTreeMap<ValueId, Fact>,
    overlays: BTreeMap<BlockId, BTreeMap<ValueId, Fact>>,
    executable: BTreeSet<BlockId>,
    edges: BTreeSet<Edge>,
    converged: bool,
}

impl Facts {
    /// The fact of `value` on every path; `None` for a value that no
    /// executable block defines.
    pub fn fact(&self, value: ValueId) -> Option<Fact> {
        self.values.get(&value).copied()
    }

    /// The fact of `value` inside `block`, with the refinements of the edges
    /// that lead there.
    pub fn fact_in(&self, block: BlockId, value: ValueId) -> Option<Fact> {
        self.overlays
            .get(&block)
            .and_then(|overlay| overlay.get(&value))
            .copied()
            .or_else(|| self.fact(value))
    }

    /// Whether an executable edge reaches `block`, or it is the entry.
    pub fn is_executable(&self, block: BlockId) -> bool {
        self.executable.contains(&block)
    }

    /// Whether the analysis reached its fixed point; when it did not, no fact
    /// may be used.
    pub fn converged(&self) -> bool {
        self.converged
    }

    /// Whether successor `slot` of `from`'s terminator may run.
    pub(crate) fn edge_executable(&self, from: BlockId, slot: usize) -> bool {
        self.edges.contains(&Edge { from, slot })
    }
}

/// Computes the facts of `function`. O(rounds × instructions); see the module
/// documentation for termination.
pub fn analyze(function: &Function) -> Facts {
    let mut engine = Engine::new(function);
    engine.facts.executable.insert(function.entry);
    for _ in 0..MAX_ROUNDS {
        if !engine.round() {
            engine.facts.converged = true;
            return engine.facts;
        }
    }
    Facts::default()
}

/// Where a block parameter takes its value from on one incoming edge.
#[derive(Clone, Copy, Debug)]
enum Source {
    /// Argument `index` of the edge's argument list.
    Argument(usize),
    /// A value the terminator itself delivers, such as a call result or an
    /// arity dispatch argument: known by its representation only.
    Declared,
}

/// One incoming edge of a block.
#[derive(Clone, Copy, Debug)]
struct Incoming {
    edge: Edge,
    /// Number of leading parameters the terminator binds itself.
    declared: usize,
}

/// The analysis state.
struct Engine<'f> {
    function: &'f Function,
    definitions: BTreeMap<ValueId, &'f InstructionKind>,
    incoming: BTreeMap<BlockId, Vec<Incoming>>,
    changes: BTreeMap<ValueId, u32>,
    /// The derived inductions of the function, which an overlay narrows
    /// with their counters.
    derived: Vec<Derived>,
    facts: Facts,
}

impl<'f> Engine<'f> {
    /// The engine of `function`, with its definitions and incoming edges.
    fn new(function: &'f Function) -> Self {
        let definitions = function
            .blocks
            .iter()
            .flat_map(|block| &block.instructions)
            .filter_map(|instruction| instruction.result.map(|value| (value, &instruction.kind)))
            .collect();
        let derived = derived_inductions(function, &definitions);
        Self {
            function,
            definitions,
            incoming: incoming_edges(function),
            changes: BTreeMap::new(),
            derived,
            facts: Facts::default(),
        }
    }

    /// One pass over the executable blocks; whether any fact changed.
    fn round(&mut self) -> bool {
        let mut changed = false;
        for block in &self.function.blocks {
            if self.facts.executable.contains(&block.id) {
                changed |= self.evaluate(block);
            }
        }
        changed
    }

    /// Evaluates `block`: parameters, overlay, instructions, terminator.
    fn evaluate(&mut self, block: &'f Block) -> bool {
        let mut changed = self.parameters(block);
        changed |= self.overlay(block.id);
        for instruction in &block.instructions {
            let Some(result) = instruction.result else {
                continue;
            };
            let fact = self.transfer(block.id, &instruction.kind, instruction.representation);
            changed |= self.raise(result, fact, false);
        }
        changed | self.terminator(block)
    }

    /// Joins `fact` into the fact of `value`, widening a parameter's interval
    /// after [`WIDEN_AFTER`] changes; whether the fact changed.
    fn raise(&mut self, value: ValueId, fact: Fact, parameter: bool) -> bool {
        let old = self.facts.values.get(&value).copied();
        let mut next = old.map_or(fact, |old| old.join(fact));
        if old == Some(next) {
            return false;
        }
        if let Some(old) = old.filter(|_| parameter) {
            let count = self.changes.entry(value).or_insert(0);
            *count += 1;
            if *count > WIDEN_AFTER {
                next.range = old.range.widen(next.range);
            }
        }
        self.facts.values.insert(value, next);
        true
    }

    /// The fact of `value` inside `block`; unknown before its definition runs.
    fn lookup(&self, block: BlockId, value: ValueId) -> Fact {
        self.facts.fact_in(block, value).unwrap_or(Fact::UNKNOWN)
    }

    /// Joins the facts the executable incoming edges give `block`'s
    /// parameters; the entry's parameters are unknown.
    fn parameters(&mut self, block: &Block) -> bool {
        let mut changed = false;
        for (index, parameter) in block.parameters.iter().enumerate() {
            let mut fact = (block.id == self.function.entry).then_some(Fact::UNKNOWN);
            for incoming in self.incoming.get(&block.id).into_iter().flatten() {
                if !self.facts.edges.contains(&incoming.edge) {
                    continue;
                }
                let given = self.incoming_fact(*incoming, index, parameter.representation);
                fact = Some(fact.map_or(given, |fact| fact.join(given)));
            }
            if let Some(fact) = fact {
                changed |= self.raise(parameter.value, fact, true);
            }
        }
        changed
    }

    /// The fact that `incoming` gives parameter `index` of representation
    /// `representation`.
    fn incoming_fact(
        &self,
        incoming: Incoming,
        index: usize,
        representation: Representation,
    ) -> Fact {
        match source(incoming, index) {
            Source::Declared => declared(Some(representation)),
            Source::Argument(argument) => {
                let arguments = edge_arguments(self.function, incoming.edge);
                match arguments.get(argument) {
                    Some(value) => self.edge_fact(incoming.edge, *value),
                    None => Fact::UNKNOWN,
                }
            }
        }
    }

    /// The fact of `value` along `edge`, with the edge's refinement.
    fn edge_fact(&self, edge: Edge, value: ValueId) -> Fact {
        let fact = self.lookup(edge.from, value);
        let Some(block) = self.function.block(edge.from) else {
            return fact;
        };
        let Terminator::CondBranch { condition, .. } = block.terminator else {
            return fact;
        };
        self.refine(edge, condition, value, fact)
    }

    /// Recomputes the overlay of `block`: the refined facts of its only
    /// incoming edge, on top of its predecessor's overlay; whether it changed.
    fn overlay(&mut self, block: BlockId) -> bool {
        let overlay = match self.incoming.get(&block).map(Vec::as_slice) {
            Some([only]) if only.edge.from != block => self.edge_overlay(only.edge),
            _ => BTreeMap::new(),
        };
        if self.facts.overlays.get(&block) == Some(&overlay)
            || (overlay.is_empty() && !self.facts.overlays.contains_key(&block))
        {
            return false;
        }
        self.facts.overlays.insert(block, overlay);
        true
    }

    /// The overlay `edge` gives its target: its source's overlay, then the
    /// values its branch condition refines.
    fn edge_overlay(&self, edge: Edge) -> BTreeMap<ValueId, Fact> {
        let mut overlay = self
            .facts
            .overlays
            .get(&edge.from)
            .cloned()
            .unwrap_or_default();
        for value in self.refined_values(edge.from) {
            overlay.insert(value, self.edge_fact(edge, value));
        }
        for derived in &self.derived {
            if let Some(counter) = overlay.get(&derived.counter).copied() {
                let fact = overlay
                    .get(&derived.value)
                    .copied()
                    .unwrap_or_else(|| self.lookup(edge.from, derived.value));
                overlay.insert(derived.value, refine_derived(*derived, counter, fact));
            }
        }
        overlay
    }

    /// The values the branch condition of `block` refines.
    fn refined_values(&self, block: BlockId) -> Vec<ValueId> {
        let Some(Terminator::CondBranch { condition, .. }) =
            self.function.block(block).map(|block| &block.terminator)
        else {
            return Vec::new();
        };
        let mut values = vec![*condition];
        match self.definitions.get(condition) {
            Some(InstructionKind::TypeTest { value, .. })
            | Some(InstructionKind::Unary {
                op: UnaryOp::Not,
                value,
            }) => values.push(*value),
            Some(InstructionKind::Binary { left, right, .. }) => values.extend([*left, *right]),
            _ => {}
        }
        values
    }

    /// Marks the edges of `block`'s terminator that may run; whether one was
    /// new.
    fn terminator(&mut self, block: &Block) -> bool {
        let successors = block.terminator.successors();
        let taken: Vec<usize> = match &block.terminator {
            Terminator::CondBranch { condition, .. } => {
                match self.lookup(block.id, *condition).truth() {
                    Some(true) => vec![0],
                    Some(false) => vec![1],
                    None => vec![0, 1],
                }
            }
            _ => (0..successors.len()).collect(),
        };
        let mut changed = false;
        for slot in taken {
            changed |= self.facts.edges.insert(Edge {
                from: block.id,
                slot,
            });
            changed |= self.facts.executable.insert(successors[slot]);
        }
        changed
    }
}

/// Every edge that enters each block, in block and successor order.
fn incoming_edges(function: &Function) -> BTreeMap<BlockId, Vec<Incoming>> {
    let mut incoming: BTreeMap<BlockId, Vec<Incoming>> = BTreeMap::new();
    for block in &function.blocks {
        for (slot, target) in block.terminator.successors().into_iter().enumerate() {
            let declared = match &block.terminator {
                Terminator::Branch { .. } | Terminator::CondBranch { .. } => 0,
                Terminator::Invoke(_) => 1,
                _ => usize::MAX,
            };
            let edge = Edge {
                from: block.id,
                slot,
            };
            incoming
                .entry(target)
                .or_default()
                .push(Incoming { edge, declared });
        }
    }
    incoming
}

/// Where parameter `index` takes its value from on `incoming`.
fn source(incoming: Incoming, index: usize) -> Source {
    if index < incoming.declared {
        Source::Declared
    } else {
        Source::Argument(index - incoming.declared)
    }
}

/// The argument list `edge` passes, after the values its terminator binds.
pub(crate) fn edge_arguments(function: &Function, edge: Edge) -> &[ValueId] {
    let Some(block) = function.block(edge.from) else {
        return &[];
    };
    match (&block.terminator, edge.slot) {
        (Terminator::Branch { arguments, .. }, 0) => arguments,
        (Terminator::CondBranch { then_arguments, .. }, 0) => then_arguments,
        (Terminator::CondBranch { else_arguments, .. }, 1) => else_arguments,
        (Terminator::Invoke(invoke), 0) => &invoke.normal_arguments,
        (Terminator::Invoke(invoke), 1) => &invoke.unwind_arguments,
        _ => &[],
    }
}

impl Engine<'_> {
    /// The fact of the result of `kind`, declared `representation`, in
    /// `block`.
    fn transfer(
        &self,
        block: BlockId,
        kind: &InstructionKind,
        representation: Option<Representation>,
    ) -> Fact {
        let fact = |value: &ValueId| self.lookup(block, *value);
        match kind {
            InstructionKind::Constant(constant) => constant_fact(constant),
            InstructionKind::Copy(value) => fact(value),
            InstructionKind::Unary { op, value } => unary(*op, fact(value)),
            InstructionKind::Binary { op, left, right } => binary(*op, fact(left), fact(right)),
            InstructionKind::TypeTest { kind, value } => {
                type_test(tested_classes(*kind), fact(value))
            }
            _ => declared(representation),
        }
    }

    /// `fact`, the fact of `value`, refined by the branch on `condition` that
    /// ends `edge.from` having taken `edge`: its true successor (slot 0) or its
    /// false one.
    fn refine(&self, edge: Edge, condition: ValueId, value: ValueId, fact: Fact) -> Fact {
        let (block, taken) = (edge.from, edge.slot == 0);
        let mut fact = fact;
        if value == condition {
            fact = truth_refinement(fact, taken);
        }
        match self.definitions.get(&condition) {
            Some(InstructionKind::TypeTest {
                kind,
                value: tested,
            }) if *tested == value => {
                let classes = tested_classes(*kind);
                let kept = if taken {
                    classes
                } else {
                    TypeSet::UNKNOWN.difference(classes)
                };
                fact.restrict(kept)
            }
            Some(InstructionKind::Unary {
                op: UnaryOp::Not,
                value: negated,
            }) if *negated == value => truth_refinement(fact, !taken),
            Some(InstructionKind::Binary { op, left, right }) => {
                let operands = (self.lookup(block, *left), self.lookup(block, *right));
                let side = Side::of(value, *left, *right);
                side.map_or(fact, |side| {
                    comparison_refinement(*op, taken, side, operands, fact)
                })
            }
            _ => fact,
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/sccp/mod.rs"]
mod tests;
