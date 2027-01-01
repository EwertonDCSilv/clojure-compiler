//! Inlining of small leaf calls (#515).
//!
//! A direct `Call` of a small leaf, a function that calls no Clojure code,
//! gets a copy of the leaf's method body in its place: the calling block
//! branches to the copy of the method block with the call's arguments, and
//! each `return` of the copy branches to a new continuation block, whose
//! parameter is the call's result and which holds the rest of the calling
//! block. The arguments are values, so each is evaluated once, before the
//! body, as the call evaluates them; the copied instructions keep their
//! effects and spans, and root planning, which runs after this pass, roots
//! the caller's values across the copy's safepoints.
//!
//! A leaf is a function that [`add_private_entries`](crate::add_private_entries)
//! could specialize (tagged, not the program entry nor a record factory, no
//! captures or `try` region, one fixed-arity method that does not read
//! `self`) whose method body, the blocks it reaches, has at most
//! [`LEAF_BUDGET`] instructions, none of them a call of Clojure code (`Call`,
//! `CallValue`, `Apply`), a read of captures, a `def`, or an instruction of
//! root planning. A leaf calls no function, so it is in no recursion and its
//! copy adds no call to inline. A call site is skipped when it lies in a
//! `try` region, passes another argument count or an argument of a
//! representation the method block does not accept, or would take the
//! caller past [`CALLER_BUDGET`] added instructions; sites are taken in
//! block order, so the result is deterministic.
//!
//! A leaf with a loop is inlined only at a site that runs on every iteration
//! of the innermost caller loop holding it, or outside loops. A copied loop
//! adds live values to the caller, and on a path that only some iterations
//! take (a match check of Rabin–Karp) that register pressure costs every
//! iteration while the removed call was rare. *Engineering a Compiler*
//! (2nd ed., §8.7.1) names the two sides: register demand near the site and
//! the dynamic call count, which a dominance test estimates here.
//!
//! A copy keeps the JVM's observable behavior across the call. A leaf loads
//! no non-empty collection literal: the backend caches one per emission
//! site, so a copy would build a second object where the JVM returns the same
//! one. And a caller whose copies would turn a division into the IEEE 754 one
//! keeps all its calls: that choice follows the JVM's static types (#1473),
//! which do not cross a call, while the copy lets a proven double reach a
//! division of the leaf or of the caller.
//!
//! A direct call already binds the callee that `defn` defined; a redefinition
//! of a `defn` Var through `with-redefs` or `alter-var-root` is unsupported
//! (#42), so the copy observes the same function as the call.

use crate::double_flow::{in_loop_without, DoubleFlow, DIVIDE};
use crate::loop_shape::Cfg;
use crate::private_entries::{single_method, Method};
use crate::ssa_copy::{block_values, is_copyable, BlockCopier};
use crate::verify::accepts;
use crate::{
    Block, BlockId, BlockParam, Function, FunctionId, HeapConstant, Instruction, InstructionKind,
    Module, Representation, Terminator, ValueId,
};
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

/// The most instructions a leaf's method body may have to be inlined.
pub const LEAF_BUDGET: usize = 32;

/// The most instructions inlining may add to one caller.
pub const CALLER_BUDGET: usize = 256;

/// The method body of a leaf, as a call site copies it.
struct Leaf {
    /// The method of the leaf.
    method: Method,
    /// The representations of the method block's parameters.
    parameters: Vec<Representation>,
    /// The blocks the method block reaches, itself first.
    blocks: Vec<Block>,
    /// The representation of every value the blocks define.
    representations: BTreeMap<ValueId, Representation>,
    /// The values the blocks return.
    returns: Vec<ValueId>,
    /// The number of instructions of the blocks.
    size: usize,
    /// Whether the blocks hold a loop, a cycle that does not pass through
    /// the function's entry block.
    loops: bool,
    /// The divisions of the leaf that follow IEEE 754 on their own (#1473).
    static_divisions: usize,
}

/// A call of a leaf that can get its body.
struct Site {
    /// The index of the calling block in the caller's blocks.
    block: usize,
    /// The index of the call in the block's instructions.
    instruction: usize,
    /// The called leaf.
    callee: FunctionId,
}

/// Replaces each eligible direct call of a small leaf in `module` by a copy
/// of the leaf's body; returns the number of calls replaced. The leaves
/// themselves are kept, for their uses as values and their other calls.
pub fn inline_leaf_calls(module: &mut Module) -> usize {
    let leaves = leaves(module);
    if leaves.is_empty() {
        return 0;
    }
    module
        .functions
        .iter_mut()
        .map(|function| inline_in(function, &leaves, &module.constants))
        .sum()
}

/// The leaf of every function of `module` that is one.
fn leaves(module: &Module) -> BTreeMap<FunctionId, Leaf> {
    let factories = crate::record_factories(module);
    (0u32..)
        .zip(&module.functions)
        .map(|(index, function)| (FunctionId(index), function))
        .filter(|(id, _)| module.main != Some(*id) && !factories.contains_key(id))
        .filter_map(|(id, function)| leaf(function, &module.constants).map(|leaf| (id, leaf)))
        .collect()
}

/// The leaf of `function`, whose `LoadConstant`s index `pool`, or `None`
/// when it is not a small leaf.
fn leaf(function: &Function, pool: &[HeapConstant]) -> Option<Leaf> {
    let method = single_method(function)?;
    let blocks = method_body(function, method.target)?;
    let instructions = || blocks.iter().flat_map(|block| &block.instructions);
    let size = instructions().count();
    if size > LEAF_BUDGET || !instructions().all(|instruction| copyable(&instruction.kind, pool)) {
        return None;
    }
    let parameters: Vec<Representation> = blocks
        .first()?
        .parameters
        .iter()
        .map(|parameter| parameter.representation)
        .collect();
    if parameters.len() != method.fixed {
        return None;
    }
    let representations = blocks
        .iter()
        .flat_map(block_values)
        .map(|value| Some((value, *function.representations.get(&value)?)))
        .collect::<Option<_>>()?;
    let returns = blocks
        .iter()
        .filter_map(|block| match block.terminator {
            Terminator::Return(value) => Some(value),
            _ => None,
        })
        .collect();
    let loops = blocks
        .iter()
        .any(|block| in_loop_without(function, block.id, function.entry));
    Some(Leaf {
        loops,
        static_divisions: static_divisions(function, pool),
        method,
        parameters,
        blocks,
        representations,
        returns,
        size,
    })
}

/// The blocks of `function` that `start` reaches, `start` first and the
/// others in the function's order, or `None` when one of them ends in a
/// terminator a copy cannot redirect or the entry block is among them.
fn method_body(function: &Function, start: BlockId) -> Option<Vec<Block>> {
    let mut reached = BTreeSet::from([start]);
    let mut pending = vec![start];
    while let Some(id) = pending.pop() {
        let block = function.block(id)?;
        if id == function.entry || !is_copyable(&block.terminator) {
            return None;
        }
        for successor in block.terminator.successors() {
            if reached.insert(successor) {
                pending.push(successor);
            }
        }
    }
    let first = function.block(start)?.clone();
    let rest = function
        .blocks
        .iter()
        .filter(|block| block.id != start && reached.contains(&block.id))
        .cloned();
    Some(std::iter::once(first).chain(rest).collect())
}

/// Whether a copy of a leaf may hold an instruction of `kind`: not a call of
/// Clojure code, a capture read, a `def`, an instruction of root planning or
/// of `try`, nor the load of a non-empty collection literal of `pool`. The
/// backend caches such a literal per emission site, so a copy would build a
/// second object where the JVM returns the same one; it shares the keywords
/// and symbols of one text, and builds the other constants at each load.
fn copyable(kind: &InstructionKind, pool: &[HeapConstant]) -> bool {
    if let InstructionKind::LoadConstant(id) = kind {
        let constant = usize::try_from(id.0).ok().and_then(|index| pool.get(index));
        return constant.is_some_and(|constant| !site_cached(constant));
    }
    !matches!(
        kind,
        InstructionKind::Call { .. }
            | InstructionKind::CallValue { .. }
            | InstructionKind::Apply { .. }
            | InstructionKind::Capture { .. }
            | InstructionKind::GlobalDefine { .. }
            | InstructionKind::RootStore { .. }
            | InstructionKind::SlowPathRootStore { .. }
            | InstructionKind::RootClear { .. }
            | InstructionKind::SlowPathRootClear { .. }
            | InstructionKind::ArgvClear { .. }
            | InstructionKind::SaveState(_)
            | InstructionKind::RestoreState { .. }
    )
}

/// Whether the backend may cache `constant` per emission site: a non-empty
/// collection literal.
fn site_cached(constant: &HeapConstant) -> bool {
    match constant {
        HeapConstant::Vector(items) | HeapConstant::Set(items) => !items.is_empty(),
        HeapConstant::Map(entries) => !entries.is_empty(),
        HeapConstant::Float(_)
        | HeapConstant::Str(_)
        | HeapConstant::Keyword(_)
        | HeapConstant::Symbol(_) => false,
    }
}

/// Inlines the eligible leaf calls of `function`, whose `LoadConstant`s
/// index `pool`, in block order, until its growth would pass
/// [`CALLER_BUDGET`]; returns the number inlined. The function is left
/// unchanged when the copies would change a division's IEEE 754 choice.
fn inline_in(
    function: &mut Function,
    leaves: &BTreeMap<FunctionId, Leaf>,
    pool: &[HeapConstant],
) -> usize {
    let Some(mut site) = next_site(function, leaves, CALLER_BUDGET) else {
        return 0;
    };
    let original = function.clone();
    let mut expected = static_divisions(function, pool);
    let mut remaining = CALLER_BUDGET;
    let mut inlined = 0;
    loop {
        let leaf = &leaves[&site.callee];
        remaining -= leaf.size;
        expected += leaf.static_divisions;
        expand(function, &site, leaf);
        inlined += 1;
        let Some(next) = next_site(function, leaves, remaining) else {
            break;
        };
        site = next;
    }
    if static_divisions(function, pool) != expected {
        *function = original;
        return 0;
    }
    inlined
}

/// The divisions of `function`, whose `LoadConstant`s index `pool`, with a
/// proven double operand, which follow IEEE 754 for a zero divisor where
/// others throw (#1473). The proof imitates the JVM's static types, which
/// stop at a call: a copy that lets a double reach a division of the leaf or
/// of the caller adds one. Copies only add proven doubles, so an unchanged
/// count means unchanged choices.
fn static_divisions(function: &Function, pool: &[HeapConstant]) -> usize {
    let flow = DoubleFlow::new(function, pool);
    function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .filter(|instruction| match &instruction.kind {
            InstructionKind::RuntimeCall { symbol, arguments } => {
                symbol == DIVIDE && arguments.iter().any(|value| flow.is_double(*value))
            }
            _ => false,
        })
        .count()
}

/// The first call of `function` that can get the body of its leaf within
/// `remaining` added instructions. A leaf with a loop is taken only at a
/// site that runs on every iteration of the innermost loop holding it.
fn next_site(
    function: &Function,
    leaves: &BTreeMap<FunctionId, Leaf>,
    remaining: usize,
) -> Option<Site> {
    let cfg = OnceCell::new();
    let every_iteration = |block: BlockId| {
        let cfg = cfg.get_or_init(|| Cfg::new(function));
        cfg.as_ref()
            .is_some_and(|cfg| cfg.runs_every_iteration(block))
    };
    let blocks = function.blocks.iter().enumerate();
    blocks
        .filter(|(_, block)| block.region.is_none() && is_copyable(&block.terminator))
        .find_map(|(index, block)| {
            let (instruction, callee) =
                block
                    .instructions
                    .iter()
                    .enumerate()
                    .find_map(|(position, instruction)| {
                        let (callee, leaf) =
                            fitting_leaf(function, instruction, leaves, remaining)?;
                        (!leaf.loops || every_iteration(block.id)).then_some((position, callee))
                    })?;
            Some(Site {
                block: index,
                instruction,
                callee,
            })
        })
}

/// The callee of `instruction` and its leaf when it is a direct call of a
/// leaf whose body fits in `remaining` instructions and accepts the call.
fn fitting_leaf<'l>(
    function: &Function,
    instruction: &Instruction,
    leaves: &'l BTreeMap<FunctionId, Leaf>,
    remaining: usize,
) -> Option<(FunctionId, &'l Leaf)> {
    let InstructionKind::Call { callee, arguments } = &instruction.kind else {
        return None;
    };
    let leaf = leaves.get(callee)?;
    let fits =
        leaf.size <= remaining && accepts_call(function, leaf, arguments, instruction.result?);
    fits.then_some((*callee, leaf))
}

/// Whether the method block of `leaf` accepts `arguments` and the call's
/// `result` accepts every value the leaf returns.
fn accepts_call(function: &Function, leaf: &Leaf, arguments: &[ValueId], result: ValueId) -> bool {
    let representation = |value: &ValueId| function.representations.get(value).copied();
    let arguments_fit = arguments.len() == leaf.parameters.len()
        && arguments
            .iter()
            .zip(&leaf.parameters)
            .all(|(argument, &parameter)| {
                representation(argument).is_some_and(|actual| accepts(parameter, actual))
            });
    let Some(result) = representation(&result) else {
        return false;
    };
    arguments_fit
        && leaf
            .returns
            .iter()
            .all(|value| accepts(result, leaf.representations[value]))
}

/// Replaces the call of `site` by a copy of `leaf`'s body: the calling
/// block ends in a branch to the copy of the method block, and a new
/// continuation block, whose parameter is the call's result, holds the
/// instructions after the call and the block's terminator.
fn expand(function: &mut Function, site: &Site, leaf: &Leaf) {
    let mut copier = BlockCopier::new(function);
    copier.skip_past(&leaf.blocks);
    for block in &leaf.blocks {
        let copy = copier.fresh_block();
        copier.blocks.insert(block.id, copy);
        for value in block_values(block) {
            let copy = copier.fresh_typed(function, leaf.representations[&value]);
            copier.values.insert(value, copy);
        }
    }
    let continuation = copier.fresh_block();
    let block = &mut function.blocks[site.block];
    let mut rest = block.instructions.split_off(site.instruction);
    let call = rest.remove(0);
    let (Some(result), InstructionKind::Call { arguments, .. }) = (call.result, call.kind) else {
        // INVARIANT: next_site only returns a call with a result.
        unreachable!("an inlined site is a call with a result");
    };
    let branch = Terminator::Branch {
        target: copier.blocks[&leaf.method.target],
        arguments,
    };
    let terminator = std::mem::replace(&mut block.terminator, branch);
    let after = Block {
        id: continuation,
        parameters: vec![BlockParam {
            value: result,
            representation: function.representations[&result],
        }],
        instructions: rest,
        terminator,
        region: None,
    };
    let copies = leaf
        .blocks
        .iter()
        .map(|block| copied_block(&copier, block, continuation));
    let inserted: Vec<Block> = copies.chain(std::iter::once(after)).collect();
    let at = site.block + 1;
    function.blocks.splice(at..at, inserted);
}

/// The copy of the leaf block `block` in the caller, whose `return` branches
/// to `continuation`.
fn copied_block(copier: &BlockCopier, block: &Block, continuation: BlockId) -> Block {
    let mut copy = copier.copy(block);
    if let Terminator::Return(value) = copy.terminator {
        copy.terminator = Terminator::Branch {
            target: continuation,
            arguments: vec![value],
        };
    }
    copy
}

#[cfg(test)]
#[path = "../tests/unit/inline/mod.rs"]
mod tests;
