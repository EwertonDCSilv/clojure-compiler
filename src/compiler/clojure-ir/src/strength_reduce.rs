//! Strength reduction of the products of a loop counter (#1528).
//!
//! A *derived index* is `(* k i)` or `(* i k)` inside a loop, with `k` a
//! fixnum constant and `i` a counter: a header parameter that every back edge
//! steps by the same fixnum constant `s` (*Engineering a Compiler*, 2nd ed.,
//! §10.7.2, operator strength reduction). [`reduce_derived_indices`] gives
//! the header a new parameter `j`, which starts at `k` times the counter's
//! start and grows by the constant `k·s` on every back edge. Each product of
//! the counter by `k` in the loop becomes a copy of `j`, so the loop has no
//! multiplication left for it, and the sum on the back edge replaces it.
//!
//! The SCCP keeps `j = k·i` as a derived induction of
//! [`crate::sccp_induction`]: where the loop test narrows the interval of `i`,
//! it narrows `j`. The pass keeps a reduction only when the facts then prove
//! `j` and each replaced product fixnums. A reduction that they do not prove,
//! as in a loop below a parameter, whose product may leave the fixnum range,
//! is undone: its sum would keep the overflow check that the product had.
//!
//! Both computations give the same value in every iteration, since checked
//! arithmetic is exact or throws, and the start's product runs before the
//! loop only when the facts prove it in the fixnum range, so the pass changes
//! no behavior. Functions with `try` regions are left unchanged.

use crate::loop_shape::{loop_frames, LoopFrame};
use crate::sccp::analyze;
use crate::sccp_induction::{constant, step_of, Definitions};
use crate::ssa_copy::{extend_edges, BlockCopier};
use crate::{
    BinaryOp, BlockId, BlockParam, Constant, Effects, Function, Instruction, InstructionKind,
    Terminator, ValueId,
};
use std::collections::BTreeSet;

/// Reduces the derived indices of every loop of `function` that the facts
/// then prove, as the module documentation describes; returns how many
/// counter and scale pairs it reduced. O(candidates × analysis).
pub fn reduce_derived_indices(function: &mut Function) -> usize {
    if !function.regions.is_empty() {
        return 0;
    }
    let mut tried = BTreeSet::new();
    let mut count = 0;
    while let Some(candidate) = next_candidate(function, &tried) {
        tried.insert((candidate.header, candidate.counter, candidate.scale));
        if reduce_if_proven(function, &candidate) {
            count += 1;
        }
    }
    count
}

/// The products of one counter by one scale in one loop.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Candidate {
    header: BlockId,
    preheader: BlockId,
    /// The loop blocks whose edges enter the header.
    latches: Vec<BlockId>,
    /// The index of the counter among the header's parameters.
    index: usize,
    counter: ValueId,
    /// The constant step of the counter on every back edge.
    step: i64,
    /// The constant `k` of the products.
    scale: i64,
    /// The results of the products.
    products: Vec<ValueId>,
}

/// The first candidate of `function` not in `tried`.
fn next_candidate(
    function: &Function,
    tried: &BTreeSet<(BlockId, ValueId, i64)>,
) -> Option<Candidate> {
    let definitions = definitions(function);
    loop_frames(function, &BTreeSet::new())
        .into_iter()
        .flat_map(|frame| candidates(function, &definitions, &frame))
        .find(|candidate| !tried.contains(&(candidate.header, candidate.counter, candidate.scale)))
}

/// The definition of each instruction result of `function`.
fn definitions(function: &Function) -> Definitions<'_> {
    function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .filter_map(|instruction| instruction.result.map(|value| (value, &instruction.kind)))
        .collect()
}

/// The candidates of the loop `frame`: one per counter and scale of its
/// products.
fn candidates(
    function: &Function,
    definitions: &Definitions<'_>,
    frame: &LoopFrame,
) -> Vec<Candidate> {
    let Some(header) = function.block(frame.header) else {
        return Vec::new();
    };
    let latches: Vec<BlockId> = frame
        .body
        .iter()
        .copied()
        .filter(|block| {
            function
                .block(*block)
                .is_some_and(|b| enters(&b.terminator, frame.header))
        })
        .collect();
    let mut found = Vec::new();
    for (index, parameter) in header.parameters.iter().enumerate() {
        let counter = parameter.value;
        let Some(step) = counter_step(function, definitions, frame.header, &latches, index) else {
            continue;
        };
        let mut scales: Vec<(i64, Vec<ValueId>)> = Vec::new();
        for (product, scale) in products(function, definitions, frame, counter) {
            match scales.iter_mut().find(|(known, _)| *known == scale) {
                Some((_, values)) => values.push(product),
                None => scales.push((scale, vec![product])),
            }
        }
        found.extend(scales.into_iter().map(|(scale, products)| Candidate {
            header: frame.header,
            preheader: frame.preheader,
            latches: latches.clone(),
            index,
            counter,
            step,
            scale,
            products,
        }));
    }
    found
}

/// Whether `terminator` has an edge to `target`.
fn enters(terminator: &Terminator, target: BlockId) -> bool {
    terminator.successors().contains(&target)
}

/// The constant step that every edge of `latches` to `header` gives its
/// parameter `index`; `None` when one does not, or the step is 0.
fn counter_step(
    function: &Function,
    definitions: &Definitions<'_>,
    header: BlockId,
    latches: &[BlockId],
    index: usize,
) -> Option<i64> {
    let counter = function.block(header)?.parameters[index].value;
    let mut step = None;
    for latch in latches {
        for (target, arguments) in function.block(*latch)?.terminator.argument_edges() {
            if target != header {
                continue;
            }
            let next = step_of(definitions, *arguments.get(index)?, counter)?;
            if *step.get_or_insert(next) != next {
                return None;
            }
        }
    }
    step.filter(|step| *step != 0)
}

/// Each product of `counter` by a fixnum constant other than 0 and 1 in the
/// loop `frame`, with its constant.
fn products(
    function: &Function,
    definitions: &Definitions<'_>,
    frame: &LoopFrame,
    counter: ValueId,
) -> Vec<(ValueId, i64)> {
    frame
        .body
        .iter()
        .filter_map(|block| function.block(*block))
        .flat_map(|block| &block.instructions)
        .filter_map(|instruction| {
            let result = instruction.result?;
            let scale = crate::sccp_induction::product_of(definitions, result, counter)?;
            (scale != 0 && scale != 1).then_some((result, scale))
        })
        .collect()
}

/// Reduces `candidate` in `function` when the facts then prove the new
/// parameter and every replaced product fixnums; otherwise leaves `function`
/// unchanged. Whether it reduced.
fn reduce_if_proven(function: &mut Function, candidate: &Candidate) -> bool {
    let original = function.clone();
    let Some(derived) = reduce(function, candidate) else {
        *function = original;
        return false;
    };
    let facts = analyze(function);
    let fixnum = |value: ValueId| facts.fact(value).is_some_and(|fact| fact.is_fixnum());
    let proven =
        facts.converged() && fixnum(derived) && candidate.products.iter().all(|p| fixnum(*p));
    if !proven {
        *function = original;
    }
    proven
}

/// Gives the header of `candidate` the derived parameter, passed by the
/// preheader and every back edge, and makes each product a copy of it;
/// returns the parameter, or `None` when a constant would leave the fixnum
/// range.
fn reduce(function: &mut Function, candidate: &Candidate) -> Option<ValueId> {
    let template = product_instruction(function, candidate.products[0])?;
    let increment = Constant::Fixnum(candidate.scale.checked_mul(candidate.step)?);
    let mut fresh = BlockCopier::new(function);
    let representation = function.representations[&candidate.counter];
    let derived = fresh.fresh_typed(function, representation);
    let start = start_product(function, &mut fresh, candidate, &template)?;
    for latch in &candidate.latches {
        let constant = append_constant(function, &mut fresh, *latch, increment.clone());
        let sum = fresh.fresh_typed(function, representation);
        let next = Instruction {
            result: Some(sum),
            kind: InstructionKind::Binary {
                op: BinaryOp::Add,
                left: derived,
                right: constant,
            },
            ..template.clone()
        };
        let block = function.block_mut(*latch)?;
        block.instructions.push(next);
        extend_edges(&mut block.terminator, candidate.header, &[sum]);
    }
    let preheader = function.block_mut(candidate.preheader)?;
    extend_edges(&mut preheader.terminator, candidate.header, &[start]);
    function
        .block_mut(candidate.header)?
        .parameters
        .push(BlockParam {
            value: derived,
            representation,
        });
    replace_products(function, &candidate.products, derived);
    Some(derived)
}

/// The instruction that defines `product`.
fn product_instruction(function: &Function, product: ValueId) -> Option<Instruction> {
    function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .find(|instruction| instruction.result == Some(product))
        .cloned()
}

/// The value the preheader passes to the derived parameter: the constant
/// `k·c` for a constant start `c`, or the product of the start by `k`,
/// appended to the preheader like `template`; `None` when the constant leaves
/// the fixnum range.
fn start_product(
    function: &mut Function,
    fresh: &mut BlockCopier,
    candidate: &Candidate,
    template: &Instruction,
) -> Option<ValueId> {
    let definitions = definitions(function);
    let Terminator::Branch { arguments, .. } = &function.block(candidate.preheader)?.terminator
    else {
        return None;
    };
    let start = *arguments.get(candidate.index)?;
    if let Some(start) = constant(&definitions, start) {
        let product = Constant::Fixnum(start.checked_mul(candidate.scale)?);
        return Some(append_constant(
            function,
            fresh,
            candidate.preheader,
            product,
        ));
    }
    let scale = append_constant(
        function,
        fresh,
        candidate.preheader,
        Constant::Fixnum(candidate.scale),
    );
    let product = fresh.fresh_typed(function, function.representations[&candidate.counter]);
    function
        .block_mut(candidate.preheader)?
        .instructions
        .push(Instruction {
            result: Some(product),
            kind: InstructionKind::Binary {
                op: BinaryOp::Mul,
                left: start,
                right: scale,
            },
            ..template.clone()
        });
    Some(product)
}

/// Appends the constant `constant` to `block`; returns its value.
fn append_constant(
    function: &mut Function,
    fresh: &mut BlockCopier,
    block: BlockId,
    constant: Constant,
) -> ValueId {
    let representation = constant.representation();
    let value = fresh.fresh_typed(function, representation);
    if let Some(block) = function.block_mut(block) {
        block.instructions.push(Instruction {
            result: Some(value),
            kind: InstructionKind::Constant(constant),
            representation: Some(representation),
            effects: Effects::none(),
            span: None,
        });
    }
    value
}

/// Makes each instruction defining one of `products` a copy of `derived`.
fn replace_products(function: &mut Function, products: &[ValueId], derived: ValueId) {
    for instruction in function
        .blocks
        .iter_mut()
        .flat_map(|block| &mut block.instructions)
    {
        if instruction
            .result
            .is_some_and(|result| products.contains(&result))
        {
            instruction.kind = InstructionKind::Copy(derived);
            instruction.effects = Effects::none();
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/strength_reduce/mod.rs"]
mod tests;
