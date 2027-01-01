//! Counted loops that a fixnum test of their bound and start would let the
//! SCCP prove (#1164), as [`crate::loop_version`] versions them.
//!
//! A *counted loop* is an innermost natural loop (*Engineering a Compiler*,
//! 2nd ed., §8.6.2 and §9.5.1) whose header, entered once from outside by a
//! branch of its *preheader*, ends in a conditional branch on `(< i b)`,
//! `(<= i b)`, `(> i b)` or `(>= i b)`, in either operand order. Its counter
//! `i` is a header parameter that every back edge sets to `(inc i)`,
//! `(dec i)`, `(+ i k)` or `(- i k)` for a fixnum constant `k`, computed in the
//! loop, and its bound `b` is defined outside it. These are the basic
//! induction variables of §10.7.2.
//!
//! The loop is worth versioning when the bound or the counter's start may be
//! a fixnum but the facts do not prove it. These values are the *tested*
//! ones. A tested value that is never a fixnum makes the loop not worth it.
//!
//! The transformation also needs every value of the loop that is used after
//! it to be used only in the blocks that an *exit* dominates. An exit is a
//! block outside the loop whose predecessors are all in the loop, such as
//! the one return block that both tests of an `or` leave by. The versioned
//! exit then receives the value as a parameter from both copies of the loop. A loop that uses its values elsewhere after it is not
//! counted.
//!
//! The same conditions without the counter make a [`LoopFrame`]: any
//! innermost loop that versioning can copy, which
//! [`crate::invariant_version`] versions on the invariants it unboxes or
//! counts (#1529, #514).

use crate::facts::TypeSet;
use crate::sccp::Facts;
use crate::ssa_copy::is_copyable;
use crate::verify::{dominators, predecessors, reachable_blocks};
use crate::ValueId;
use crate::{BinaryOp, Block, BlockId, Constant, Function, InstructionKind, Terminator, UnaryOp};
use std::collections::{BTreeMap, BTreeSet};

/// An innermost loop that versioning can copy: entered once, by a branch of
/// its preheader, with terminators that a copy keeps, and whose values used
/// after it are used only where its exits dominate.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct LoopFrame {
    /// The loop header.
    pub(crate) header: BlockId,
    /// The blocks of the loop, its header included.
    pub(crate) body: BTreeSet<BlockId>,
    /// The block outside the loop whose branch enters the header.
    pub(crate) preheader: BlockId,
    /// The exits that receive values of the loop used after it.
    pub(crate) exits: Vec<Exit>,
    /// The values the loop defines: its parameters and results.
    pub(crate) defined: BTreeSet<ValueId>,
}

/// A counted loop and what versioning it changes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct CountedLoop {
    /// The loop and its exits.
    pub(crate) frame: LoopFrame,
    /// The counter: the header parameter that every back edge steps.
    pub(crate) counter: ValueId,
    /// The values to test for a fixnum, in order: the bound, then the start.
    pub(crate) tested: Vec<ValueId>,
    /// The tested values that the loop uses: the versioned header takes them
    /// as parameters, so that their fact holds in every iteration.
    pub(crate) invariants: Vec<ValueId>,
}

/// An exit of a counted loop whose dominated blocks use values of the loop.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Exit {
    /// The exit block.
    pub(crate) target: BlockId,
    /// The loop blocks whose branches enter the exit.
    pub(crate) from: BTreeSet<BlockId>,
    /// The values of the loop used in `region`, in order.
    pub(crate) values: Vec<ValueId>,
    /// The blocks the exit dominates, itself included.
    pub(crate) region: BTreeSet<BlockId>,
}

/// The counted loops of `function` worth versioning, whose headers are not in
/// `skipped`, by the facts `facts`. O(blocks² × edges) for the dominators and
/// loop bodies.
pub(crate) fn counted_loops(
    function: &Function,
    facts: &Facts,
    skipped: &BTreeSet<BlockId>,
) -> Vec<CountedLoop> {
    let Some(cfg) = Cfg::new(function) else {
        return Vec::new();
    };
    innermost_loops(&cfg, skipped)
        .into_iter()
        .filter_map(|(header, body)| Shape::new(&cfg, header, body).counted(facts))
        .collect()
}

/// The innermost loops of `function` that versioning can copy, whose headers
/// are not in `skipped`. O(blocks² × edges), as [`counted_loops`].
pub(crate) fn loop_frames(function: &Function, skipped: &BTreeSet<BlockId>) -> Vec<LoopFrame> {
    let Some(cfg) = Cfg::new(function) else {
        return Vec::new();
    };
    innermost_loops(&cfg, skipped)
        .into_iter()
        .filter_map(|(header, body)| Shape::new(&cfg, header, body).frame())
        .collect()
}

/// The header and body of each innermost natural loop of `cfg` whose header
/// is not in `skipped`: a loop that contains no other header.
fn innermost_loops(
    cfg: &Cfg<'_>,
    skipped: &BTreeSet<BlockId>,
) -> Vec<(BlockId, BTreeSet<BlockId>)> {
    let headers = cfg.headers();
    headers
        .iter()
        .filter(|header| !skipped.contains(header))
        .map(|header| (*header, cfg.natural_loop(*header)))
        .filter(|(header, body)| {
            !headers
                .iter()
                .any(|other| other != header && body.contains(other))
        })
        .collect()
}

/// The reachable blocks of a function with their predecessors and dominators.
pub(crate) struct Cfg<'f> {
    /// The function.
    pub(crate) function: &'f Function,
    blocks: BTreeMap<BlockId, &'f Block>,
    predecessors: BTreeMap<BlockId, BTreeSet<BlockId>>,
    dominators: BTreeMap<BlockId, BTreeSet<BlockId>>,
}

impl<'f> Cfg<'f> {
    /// The CFG of `function`; `None` when it has an edge to a missing block.
    pub(crate) fn new(function: &'f Function) -> Option<Self> {
        let blocks: BTreeMap<BlockId, &Block> = function
            .blocks
            .iter()
            .map(|block| (block.id, block))
            .collect();
        let reachable = reachable_blocks(function, &blocks).ok()?;
        let mut predecessors = predecessors(function, &blocks).ok()?;
        predecessors.retain(|block, _| reachable.contains(block));
        for incoming in predecessors.values_mut() {
            incoming.retain(|block| reachable.contains(block));
        }
        let dominators = dominators(function.entry, &reachable, &predecessors);
        Some(Self {
            function,
            blocks,
            predecessors,
            dominators,
        })
    }

    /// Whether `by` dominates `block`.
    pub(crate) fn dominates(&self, by: BlockId, block: BlockId) -> bool {
        self.dominators
            .get(&block)
            .is_some_and(|set| set.contains(&by))
    }

    /// The loop headers: blocks with a predecessor they dominate.
    fn headers(&self) -> Vec<BlockId> {
        self.predecessors
            .iter()
            .filter(|(header, incoming)| {
                incoming.iter().any(|pred| self.dominates(**header, *pred))
            })
            .map(|(header, _)| *header)
            .collect()
    }

    /// The natural loop of `header`: the header and every block that reaches
    /// one of its back edges without passing through it.
    fn natural_loop(&self, header: BlockId) -> BTreeSet<BlockId> {
        let mut body = BTreeSet::from([header]);
        let mut pending: Vec<BlockId> = self.predecessors[&header]
            .iter()
            .copied()
            .filter(|pred| self.dominates(header, *pred))
            .collect();
        while let Some(block) = pending.pop() {
            if body.insert(block) {
                pending.extend(self.predecessors[&block].iter().copied());
            }
        }
        body
    }

    /// Whether `block` runs on every iteration of the innermost loop that
    /// holds it: it dominates every back edge of that loop. A block outside
    /// loops does.
    pub(crate) fn runs_every_iteration(&self, block: BlockId) -> bool {
        let innermost = self
            .headers()
            .into_iter()
            .map(|header| (header, self.natural_loop(header)))
            .filter(|(_, body)| body.contains(&block))
            .min_by_key(|(_, body)| body.len());
        innermost.is_none_or(|(header, _)| {
            self.predecessors[&header]
                .iter()
                .filter(|pred| self.dominates(header, **pred))
                .all(|pred| self.dominates(block, *pred))
        })
    }

    /// The blocks `block` dominates, itself included.
    pub(crate) fn region(&self, block: BlockId) -> BTreeSet<BlockId> {
        self.dominators
            .iter()
            .filter(|(_, set)| set.contains(&block))
            .map(|(dominated, _)| *dominated)
            .collect()
    }
}

/// The recognition of one loop as a frame or a counted loop.
struct Shape<'c, 'f> {
    cfg: &'c Cfg<'f>,
    header: BlockId,
    body: BTreeSet<BlockId>,
    /// The values the loop defines: its parameters and results.
    defined: BTreeSet<ValueId>,
    /// The definition of each instruction result of the function.
    definitions: BTreeMap<ValueId, &'f InstructionKind>,
}

impl<'c, 'f> Shape<'c, 'f> {
    /// The recognition of the loop of `header` and `body`.
    fn new(cfg: &'c Cfg<'f>, header: BlockId, body: BTreeSet<BlockId>) -> Self {
        let definitions = cfg
            .function
            .blocks
            .iter()
            .flat_map(|block| &block.instructions)
            .filter_map(|instruction| instruction.result.map(|value| (value, &instruction.kind)))
            .collect();
        let defined = body
            .iter()
            .flat_map(|block| defined_values(cfg.blocks[block]))
            .collect();
        Self {
            cfg,
            header,
            body,
            defined,
            definitions,
        }
    }

    /// The loop as a frame, or `None` when versioning cannot copy it.
    fn frame(&self) -> Option<LoopFrame> {
        Some(LoopFrame {
            header: self.header,
            body: self.body.clone(),
            preheader: self.preheader()?,
            exits: self.exits()?,
            defined: self.defined.clone(),
        })
    }

    /// The loop as a counted loop, or `None` when it is not one or is not
    /// worth versioning by the facts `facts`.
    fn counted(&self, facts: &Facts) -> Option<CountedLoop> {
        let preheader = self.preheader()?;
        let (counter, bound) = self.counter_and_bound()?;
        self.is_induction(counter)?;
        let start = branch_arguments(self.cfg.blocks[&preheader])?
            .get(counter)
            .copied()?;
        let tested = self.tested(facts, preheader, [bound, start])?;
        let invariants = tested
            .iter()
            .copied()
            .filter(|value| self.uses(&self.body).contains(value))
            .collect();
        let frame = self.frame()?;
        let counter = self.cfg.blocks[&self.header].parameters[counter].value;
        Some(CountedLoop {
            frame,
            counter,
            tested,
            invariants,
        })
    }

    /// The single block outside the loop that enters it, by a branch to the
    /// header; `None` when the loop has other entries or terminators that
    /// versioning does not copy.
    fn preheader(&self) -> Option<BlockId> {
        let outside: Vec<BlockId> = self.cfg.predecessors[&self.header]
            .iter()
            .copied()
            .filter(|pred| !self.body.contains(pred))
            .collect();
        let [preheader] = outside[..] else {
            return None;
        };
        let single_entry = self.body.iter().all(|block| {
            *block == self.header
                || self.cfg.predecessors[block]
                    .iter()
                    .all(|pred| self.body.contains(pred))
        });
        let copyable = self
            .body
            .iter()
            .all(|block| is_copyable(&self.cfg.blocks[block].terminator));
        let enters = matches!(
            self.cfg.blocks[&preheader].terminator,
            Terminator::Branch { target, .. } if target == self.header
        );
        (single_entry && copyable && enters).then_some(preheader)
    }

    /// The index of the counter among the header's parameters and the bound
    /// it is compared with.
    fn counter_and_bound(&self) -> Option<(usize, ValueId)> {
        let header = self.cfg.blocks[&self.header];
        let Terminator::CondBranch { condition, .. } = header.terminator else {
            return None;
        };
        let defined_here = header
            .instructions
            .iter()
            .any(|instruction| instruction.result == Some(condition));
        let Some(InstructionKind::Binary { op, left, right }) = self.definitions.get(&condition)
        else {
            return None;
        };
        let comparison = matches!(
            op,
            BinaryOp::LessThan
                | BinaryOp::LessThanOrEqual
                | BinaryOp::GreaterThan
                | BinaryOp::GreaterThanOrEqual
        );
        let parameter = |value: ValueId| {
            header
                .parameters
                .iter()
                .position(|parameter| parameter.value == value)
        };
        let (counter, bound) = match (parameter(*left), parameter(*right)) {
            (Some(counter), None) => (counter, *right),
            (None, Some(counter)) => (counter, *left),
            _ => return None,
        };
        (defined_here && comparison && !self.defined.contains(&bound)).then_some((counter, bound))
    }

    /// `Some` when every back edge sets parameter `counter` of the header to
    /// a constant step of it.
    fn is_induction(&self, counter: usize) -> Option<()> {
        let header = self.cfg.blocks[&self.header];
        let parameter = header.parameters[counter].value;
        let latches = self.cfg.predecessors[&self.header]
            .iter()
            .filter(|pred| self.body.contains(pred));
        for latch in latches {
            for (target, arguments) in self.cfg.blocks[latch].terminator.argument_edges() {
                if target != self.header {
                    continue;
                }
                let next = arguments.get(counter)?;
                if !self.defined.contains(next) || !self.is_step(*next, parameter) {
                    return None;
                }
            }
        }
        Some(())
    }

    /// Whether `value` is `(inc counter)`, `(dec counter)`, or `counter` plus
    /// or minus a fixnum constant.
    fn is_step(&self, value: ValueId, counter: ValueId) -> bool {
        let constant = |value: &ValueId| {
            matches!(
                self.definitions.get(value),
                Some(InstructionKind::Constant(Constant::Fixnum(_)))
            )
        };
        match self.definitions.get(&value) {
            Some(InstructionKind::Unary {
                op: UnaryOp::Inc | UnaryOp::Dec,
                value,
            }) => *value == counter,
            Some(InstructionKind::Binary {
                op: BinaryOp::Add,
                left,
                right,
            }) => (*left == counter && constant(right)) || (*right == counter && constant(left)),
            Some(InstructionKind::Binary {
                op: BinaryOp::Sub,
                left,
                right,
            }) => *left == counter && constant(right),
            _ => false,
        }
    }

    /// The values of `candidates` to test in `preheader`, without repeats;
    /// `None` when one is never a fixnum or none needs a test.
    fn tested(
        &self,
        facts: &Facts,
        preheader: BlockId,
        candidates: [ValueId; 2],
    ) -> Option<Vec<ValueId>> {
        let mut tested = Vec::new();
        for value in candidates {
            let fact = facts.fact_in(preheader, value)?;
            if fact.types.intersection(TypeSet::FIXNUM).is_empty() {
                return None;
            }
            if !fact.is_fixnum() && !tested.contains(&value) {
                tested.push(value);
            }
        }
        (!tested.is_empty()).then_some(tested)
    }

    /// The values that the instructions and terminators of `blocks` use.
    fn uses(&self, blocks: &BTreeSet<BlockId>) -> BTreeSet<ValueId> {
        blocks
            .iter()
            .filter_map(|block| self.cfg.blocks.get(block))
            .flat_map(|block| {
                let instructions = block
                    .instructions
                    .iter()
                    .flat_map(|instruction| instruction.kind.operands());
                instructions.chain(block.terminator.operands())
            })
            .collect()
    }

    /// The exits whose regions use values of the loop; `None` when such a
    /// value is used after the loop outside the region of an exit.
    fn exits(&self) -> Option<Vec<Exit>> {
        let outside: BTreeSet<BlockId> = self
            .cfg
            .predecessors
            .keys()
            .copied()
            .filter(|block| !self.body.contains(block))
            .collect();
        let mut covered = BTreeSet::new();
        let mut exits = Vec::new();
        for (target, from) in self.dedicated_exits() {
            let region = self.cfg.region(target);
            let values: Vec<ValueId> = self
                .uses(&region)
                .intersection(&self.defined)
                .copied()
                .collect();
            covered.extend(region.iter().copied());
            if !values.is_empty() {
                exits.push(Exit {
                    target,
                    from,
                    values,
                    region,
                });
            }
        }
        let uncovered: BTreeSet<BlockId> = outside.difference(&covered).copied().collect();
        self.uses(&uncovered)
            .is_disjoint(&self.defined)
            .then_some(exits)
    }

    /// Each successor of the loop outside it whose predecessors are all in
    /// the loop, with those loop blocks.
    fn dedicated_exits(&self) -> Vec<(BlockId, BTreeSet<BlockId>)> {
        let successors: BTreeSet<BlockId> = self
            .body
            .iter()
            .flat_map(|block| self.cfg.blocks[block].terminator.successors())
            .filter(|target| !self.body.contains(target))
            .collect();
        successors
            .into_iter()
            .map(|target| (target, self.cfg.predecessors[&target].clone()))
            .filter(|(_, from)| from.is_subset(&self.body))
            .collect()
    }
}

/// The parameters and instruction results of `block`.
fn defined_values(block: &Block) -> Vec<ValueId> {
    let parameters = block.parameters.iter().map(|parameter| parameter.value);
    let results = block
        .instructions
        .iter()
        .filter_map(|instruction| instruction.result);
    parameters.chain(results).collect()
}

/// The arguments of `block`'s unconditional branch.
fn branch_arguments(block: &Block) -> Option<&[ValueId]> {
    match &block.terminator {
        Terminator::Branch { arguments, .. } => Some(arguments),
        _ => None,
    }
}
