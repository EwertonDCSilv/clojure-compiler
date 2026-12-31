//! Structural, dominance, representation, and GC-root verification.

use crate::analysis::{safepoints, Site};
use crate::{
    compute_liveness, BlockId, Function, FunctionAbi, Instruction, InstructionKind, Representation,
    Terminator, ValueId,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;

/// Controls stage-specific verification requirements.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct VerifyOptions {
    /// Require a complete root plan for every safepoint.
    pub require_root_plan: bool,
}

/// Stable verifier failure returned as a compiler diagnostic by callers.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VerifyError {
    message: String,
}

impl VerifyError {
    /// A verification error with `message`.
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for VerifyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for VerifyError {}

/// Verifies one function without panicking on malformed user-produced IR.
pub fn verify_function(function: &Function, options: VerifyOptions) -> Result<(), VerifyError> {
    let blocks: BTreeMap<BlockId, _> = function
        .blocks
        .iter()
        .map(|block| (block.id, block))
        .collect();
    if blocks.len() != function.blocks.len() {
        return Err(VerifyError::new("bloco definido mais de uma vez"));
    }
    if !blocks.contains_key(&function.entry) {
        return Err(VerifyError::new("bloco de entrada inexistente"));
    }

    if function.abi == FunctionAbi::Tagged {
        // INVARIANT: the entry block was found in `blocks` above.
        let entry = &blocks[&function.entry].parameters;
        entry
            .iter()
            .try_for_each(|param| require_tagged(function, param.value))?;
    }
    let definitions = collect_definitions(function)?;
    crate::verify_regions::verify_regions(function, &blocks)?;

    let reachable = reachable_blocks(function, &blocks)?;
    let predecessors = predecessors(function, &blocks)?;
    let dominators = dominators(function.entry, &reachable, &predecessors);
    for block in &function.blocks {
        for (index, instruction) in block.instructions.iter().enumerate() {
            for operand in instruction.kind.operands() {
                verify_use(operand, block.id, Some(index), &definitions, &dominators)?;
            }
        }
        for operand in block.terminator.operands() {
            verify_use(operand, block.id, None, &definitions, &dominators)?;
        }
        verify_edges(function, block.id, &block.terminator, &blocks)?;
        verify_terminator(function, block, &blocks)?;
    }

    if options.require_root_plan {
        verify_roots(function)?;
    }
    Ok(())
}

/// Where each value is defined: its block and instruction index, or `None`
/// for a block parameter.
type Definitions = BTreeMap<ValueId, (BlockId, Option<usize>)>;

/// The definition site of every value of `function`, after checking that
/// each value is defined once with the representation the table records and
/// that every instruction passes [`verify_instruction`].
fn collect_definitions(function: &Function) -> Result<Definitions, VerifyError> {
    let mut definitions = Definitions::new();
    let mut define = |value: ValueId, site| {
        if definitions.insert(value, site).is_some() {
            return Err(VerifyError::new(format!(
                "valor v{} definido mais de uma vez",
                value.0
            )));
        }
        Ok(())
    };
    for block in &function.blocks {
        for param in &block.parameters {
            define(param.value, (block.id, None))?;
            require_representation(function, param.value, param.representation)?;
        }
        for (index, instruction) in block.instructions.iter().enumerate() {
            match (instruction.result, instruction.representation) {
                (Some(result), Some(representation)) => {
                    define(result, (block.id, Some(index)))?;
                    require_representation(function, result, representation)?;
                }
                (None, None) => {}
                _ => {
                    return Err(VerifyError::new(format!(
                        "resultado e representação divergentes em b{} i{}",
                        block.id.0, index
                    )))
                }
            }
            verify_instruction(function, instruction)?;
        }
    }
    if definitions.len() != function.representations.len() {
        return Err(VerifyError::new(
            "tabela de representações contém valor sem definição",
        ));
    }
    Ok(definitions)
}

/// Checks the shape of one instruction: a named runtime symbol, a capture index
/// below the function's captures, an immediate boolean result of a type test,
/// and tagged operands at a type test or a tagged call or definition boundary.
fn verify_instruction(function: &Function, instruction: &Instruction) -> Result<(), VerifyError> {
    crate::verify_double::verify_double_instruction(function, instruction)?;
    let tagged = match &instruction.kind {
        InstructionKind::RuntimeCall { symbol, .. } if symbol.is_empty() => {
            return Err(VerifyError::new("runtime call sem símbolo"));
        }
        InstructionKind::Capture { index, .. } if *index >= function.captures => {
            return Err(VerifyError::new(format!(
                "captura {index} fora das {} capturas da função",
                function.captures
            )));
        }
        InstructionKind::TypeTest { .. }
            if instruction.representation != Some(Representation::BooleanImmediate) =>
        {
            let result = instruction
                .result
                .map_or(String::new(), |value| format!("v{}", value.0));
            return Err(VerifyError::new(format!(
                "teste de tipo {result} precisa de resultado BooleanImmediate"
            )));
        }
        InstructionKind::InlineCall { op, arguments } if arguments.len() != op.arity() => {
            return Err(VerifyError::new(format!(
                "inline {} recebe {} argumentos, exige {}",
                op.mnemonic(),
                arguments.len(),
                op.arity()
            )));
        }
        InstructionKind::VectorOf { items }
            if items.is_empty() || items.len() > crate::VECTOR_OF_MAX =>
        {
            return Err(VerifyError::new(format!(
                "vector.of com {} itens, exige de 1 a {}",
                items.len(),
                crate::VECTOR_OF_MAX
            )));
        }
        InstructionKind::CallValue { .. }
        | InstructionKind::InlineCall { .. }
        | InstructionKind::VectorOf { .. }
        | InstructionKind::TypeTest { .. }
        | InstructionKind::Apply { .. }
        | InstructionKind::MakeClosure { .. }
        | InstructionKind::GlobalDefine { .. } => instruction.kind.operands(),
        _ => Vec::new(),
    };
    tagged
        .into_iter()
        .try_for_each(|value| require_tagged(function, value))
}

/// Error when `value` is an unboxed fixnum or double, which may not cross a
/// tagged ABI boundary, or a region state.
pub(crate) fn require_tagged(function: &Function, value: ValueId) -> Result<(), VerifyError> {
    match function.representations.get(&value) {
        Some(Representation::FixnumUnboxed | Representation::DoubleUnboxed) => Err(
            VerifyError::new(format!("v{} cruza ABI tagged ainda unboxed", value.0)),
        ),
        Some(Representation::State) => Err(VerifyError::new(format!(
            "v{} é um estado de região, não um valor",
            value.0
        ))),
        _ => Ok(()),
    }
}

/// Whether a block parameter of `parameter` representation accepts an argument
/// of `actual`: the same one, or any Clojure value for an unknown-tagged
/// parameter except an unboxed fixnum.
pub(crate) fn accepts(parameter: Representation, actual: Representation) -> bool {
    actual == parameter
        || (parameter == Representation::UnknownTagged
            && !matches!(
                actual,
                Representation::FixnumUnboxed
                    | Representation::DoubleUnboxed
                    | Representation::State
            ))
}

/// Checks the ABI rules of a terminator: a tagged function returns, and every
/// function throws, a tagged value; dispatch terminators follow
/// [`crate::verify_dispatch::verify_dispatch`].
fn verify_terminator(
    function: &Function,
    block: &crate::Block,
    blocks: &BTreeMap<BlockId, &crate::Block>,
) -> Result<(), VerifyError> {
    match &block.terminator {
        Terminator::Throw(value) => require_tagged(function, *value),
        Terminator::Return(value) if function.abi == FunctionAbi::Tagged => {
            require_tagged(function, *value)
        }
        Terminator::CondBranch {
            condition: value, ..
        }
        | Terminator::Return(value) => crate::verify_double::reject_double(function, *value),
        Terminator::ArityDispatch(_) | Terminator::ForwardDispatch(_) => {
            crate::verify_dispatch::verify_dispatch(function, block, blocks)
        }
        Terminator::Invoke(invoke) => {
            crate::verify_regions::verify_invoke_edges(function, block.id, invoke, blocks)
        }
        _ => Ok(()),
    }
}

/// Error unless `value` has the `expected` representation.
fn require_representation(
    function: &Function,
    value: ValueId,
    expected: Representation,
) -> Result<(), VerifyError> {
    match function.representations.get(&value) {
        Some(actual) if *actual == expected => Ok(()),
        Some(actual) => Err(VerifyError::new(format!(
            "representação de v{} diverge: {:?} != {:?}",
            value.0, actual, expected
        ))),
        None => Err(VerifyError::new(format!(
            "v{} não possui representação",
            value.0
        ))),
    }
}

/// Blocks reachable from the entry; an edge to a missing block is an error.
pub(crate) fn reachable_blocks(
    function: &Function,
    blocks: &BTreeMap<BlockId, &crate::Block>,
) -> Result<BTreeSet<BlockId>, VerifyError> {
    let mut reachable = BTreeSet::new();
    let mut pending = vec![function.entry];
    while let Some(block) = pending.pop() {
        if !reachable.insert(block) {
            continue;
        }
        let Some(body) = blocks.get(&block) else {
            return Err(VerifyError::new(format!("referência a bloco b{}", block.0)));
        };
        pending.extend(body.terminator.successors());
    }
    Ok(reachable)
}

/// Predecessors of every block; an edge to a missing block is an error.
pub(crate) fn predecessors(
    function: &Function,
    blocks: &BTreeMap<BlockId, &crate::Block>,
) -> Result<BTreeMap<BlockId, BTreeSet<BlockId>>, VerifyError> {
    let mut predecessors: BTreeMap<_, _> = blocks
        .keys()
        .map(|block| (*block, BTreeSet::new()))
        .collect();
    for block in &function.blocks {
        for successor in block.terminator.successors() {
            let Some(entries) = predecessors.get_mut(&successor) else {
                return Err(VerifyError::new(format!(
                    "b{} salta para bloco inexistente b{}",
                    block.id.0, successor.0
                )));
            };
            entries.insert(block.id);
        }
    }
    Ok(predecessors)
}

/// Dominator sets of the reachable blocks, by iterative data flow.
pub(crate) fn dominators(
    entry: BlockId,
    reachable: &BTreeSet<BlockId>,
    predecessors: &BTreeMap<BlockId, BTreeSet<BlockId>>,
) -> BTreeMap<BlockId, BTreeSet<BlockId>> {
    let mut result = BTreeMap::new();
    for block in reachable {
        result.insert(
            *block,
            if *block == entry {
                BTreeSet::from([entry])
            } else {
                reachable.clone()
            },
        );
    }
    loop {
        let mut changed = false;
        for block in reachable.iter().copied().filter(|block| *block != entry) {
            let incoming: Vec<_> = predecessors[&block]
                .iter()
                .filter(|pred| reachable.contains(pred))
                .collect();
            let mut next = if let Some(first) = incoming.first() {
                result[first].clone()
            } else {
                BTreeSet::new()
            };
            for predecessor in incoming.iter().skip(1) {
                next = next.intersection(&result[predecessor]).copied().collect();
            }
            next.insert(block);
            if result[&block] != next {
                result.insert(block, next);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    result
}

/// Checks that the definition of `value` precedes its use in the same block or
/// dominates the using block.
fn verify_use(
    value: ValueId,
    use_block: BlockId,
    use_index: Option<usize>,
    definitions: &Definitions,
    dominators: &BTreeMap<BlockId, BTreeSet<BlockId>>,
) -> Result<(), VerifyError> {
    let Some((def_block, def_index)) = definitions.get(&value).copied() else {
        return Err(VerifyError::new(format!(
            "uso de v{} sem definição",
            value.0
        )));
    };
    if def_block == use_block {
        if let (Some(def), Some(used)) = (def_index, use_index) {
            if def >= used {
                return Err(VerifyError::new(format!(
                    "uso de v{} antes da definição",
                    value.0
                )));
            }
        }
        return Ok(());
    }
    if !dominators
        .get(&use_block)
        .is_some_and(|set| set.contains(&def_block))
    {
        return Err(VerifyError::new(format!(
            "definição de v{} não domina uso em b{}",
            value.0, use_block.0
        )));
    }
    Ok(())
}

/// Checks that each edge of `terminator` targets an existing block and passes
/// one compatible value per parameter; an unknown-tagged parameter accepts any
/// value except an unboxed fixnum.
fn verify_edges(
    function: &Function,
    source: BlockId,
    terminator: &Terminator,
    blocks: &BTreeMap<BlockId, &crate::Block>,
) -> Result<(), VerifyError> {
    let edges: Vec<(BlockId, &[ValueId])> = match terminator {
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
        Terminator::Return(_)
        | Terminator::Throw(_)
        | Terminator::Unreachable
        | Terminator::ArityDispatch(_)
        | Terminator::ForwardDispatch(_)
        | Terminator::Invoke(_) => Vec::new(),
    };
    for (target, arguments) in edges {
        let Some(block) = blocks.get(&target) else {
            return Err(VerifyError::new(format!(
                "b{} salta para bloco inexistente b{}",
                source.0, target.0
            )));
        };
        if arguments.len() != block.parameters.len() {
            return Err(VerifyError::new(format!(
                "aresta b{} -> b{} passa {} valores para {} parâmetros",
                source.0,
                target.0,
                arguments.len(),
                block.parameters.len()
            )));
        }
        for (argument, parameter) in arguments.iter().zip(&block.parameters) {
            let actual = function.representations[argument];
            if !accepts(parameter.representation, actual) {
                return Err(VerifyError::new(format!(
                    "aresta b{} -> b{} mistura {:?} com {:?}",
                    source.0, target.0, actual, parameter.representation
                )));
            }
        }
    }
    Ok(())
}

/// Checks the root plan: slots hold heap-capable values, no two values of one
/// slot are live at the same safepoint (#1465), every heap-capable value live
/// across a possible safepoint has a slot, and the root stores put it there
/// on every path (D40), except an argument rooted by `argv` whose word no
/// path has cleared (#1514).
fn verify_roots(function: &Function) -> Result<(), VerifyError> {
    let liveness = compute_liveness(function);
    for value in function.root_slots.keys() {
        if !function
            .representations
            .get(value)
            .is_some_and(|representation| representation.is_heap_capable())
        {
            return Err(VerifyError::new(format!(
                "root slot atribuído a v{} imediato",
                value.0
            )));
        }
    }
    let sites = safepoints(function, &liveness);
    let exempt = crate::root_placement::argv_rooted(function);
    let mut holders = HashMap::new();
    for (site, live) in &sites {
        check_shared_slots(function, *site, live, &mut holders)?;
        for value in live.iter().filter(|value| !exempt.contains(value)) {
            if function.representations[value].is_heap_capable()
                && !function.root_slots.contains_key(value)
            {
                return Err(VerifyError::new(format!(
                    "v{} vivo no safepoint {} sem root",
                    value.0,
                    site.name()
                )));
            }
        }
    }
    crate::root_stores::prove_root_stores(function, &sites)?;
    crate::root_stores::prove_no_retained_roots(function, &sites)?;
    crate::argv_clears::prove_argv_clears(function, &sites)
}

/// Checks that no two values of `live`, the live set of safepoint `site`,
/// share a root slot: one slot holds one root at a time. `holders` is a
/// scratch map that the caller reuses across sites.
fn check_shared_slots(
    function: &Function,
    site: Site,
    live: &BTreeSet<ValueId>,
    holders: &mut HashMap<u32, ValueId>,
) -> Result<(), VerifyError> {
    holders.clear();
    for value in live {
        let Some(&slot) = function.root_slots.get(value) else {
            continue;
        };
        if let Some(previous) = holders.insert(slot, *value) {
            return Err(VerifyError::new(format!(
                "root slot r{slot} compartilhado por v{} e v{}, vivos no safepoint {}",
                previous.0,
                value.0,
                site.name()
            )));
        }
    }
    Ok(())
}
