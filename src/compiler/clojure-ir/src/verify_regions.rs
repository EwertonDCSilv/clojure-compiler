//! Verification of `try` regions and invokes (D38 of #497): the region table,
//! each landing's restore of the saved state, explicit unwind edges for every
//! operation that may throw inside a region, and edges that enter a region only
//! from its parent.

use crate::verify::accepts;
use crate::{
    Block, BlockId, Effects, Function, InstructionKind, Invoke, Region, RegionId, Representation,
    Terminator, VerifyError,
};
use std::collections::BTreeMap;

/// Checks the regions of `function` and the blocks placed in them.
pub(crate) fn verify_regions(
    function: &Function,
    blocks: &BTreeMap<BlockId, &Block>,
) -> Result<(), VerifyError> {
    for (index, region) in function.regions.iter().enumerate() {
        verify_region(function, RegionId(index as u32), region, blocks)?;
    }
    for block in &function.blocks {
        if let Some(region) = block.region {
            if region.0 as usize >= function.regions.len() {
                return Err(VerifyError::new(format!(
                    "b{} está na região inexistente r{}",
                    block.id.0, region.0
                )));
            }
        }
    }
    for block in &function.blocks {
        verify_block_in_region(function, block)?;
        verify_region_edges(function, block, blocks)?;
    }
    Ok(())
}

/// Checks one region: an earlier parent, a state made by its `SaveState`, and a
/// landing in the parent region that takes the thrown value and restores the
/// state first.
fn verify_region(
    function: &Function,
    id: RegionId,
    region: &Region,
    blocks: &BTreeMap<BlockId, &Block>,
) -> Result<(), VerifyError> {
    if let Some(parent) = region.parent.filter(|parent| parent.0 >= id.0) {
        return Err(VerifyError::new(format!(
            "região r{} tem pai r{}, que não a precede",
            id.0, parent.0
        )));
    }
    let saved = function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .find(|instruction| instruction.result == Some(region.state));
    if !saved.is_some_and(|instruction| instruction.kind == InstructionKind::SaveState(id)) {
        return Err(VerifyError::new(format!(
            "estado v{} de r{} não vem de state.save r{}",
            region.state.0, id.0, id.0
        )));
    }
    let Some(landing) = blocks.get(&region.landing) else {
        return Err(VerifyError::new(format!(
            "landing b{} de r{} inexistente",
            region.landing.0, id.0
        )));
    };
    verify_landing(id, region, landing)
}

/// Checks that `landing` lies in the parent of region `id`, takes the thrown
/// value as a tagged first parameter, and starts by restoring the region state.
fn verify_landing(id: RegionId, region: &Region, landing: &Block) -> Result<(), VerifyError> {
    let name = format!("landing b{} de r{}", landing.id.0, id.0);
    if landing.region != region.parent {
        return Err(VerifyError::new(format!(
            "{name} precisa estar fora da região, na região pai"
        )));
    }
    if landing.parameters.first().map(|param| param.representation)
        != Some(Representation::UnknownTagged)
    {
        return Err(VerifyError::new(format!(
            "{name} precisa receber o valor lançado"
        )));
    }
    match landing
        .instructions
        .first()
        .map(|instruction| &instruction.kind)
    {
        Some(InstructionKind::RestoreState {
            region: restored,
            state,
        }) if *restored == id => {
            if *state == region.state {
                Ok(())
            } else {
                Err(VerifyError::new(format!(
                    "state.restore r{} usa v{}, não o estado v{} da região",
                    id.0, state.0, region.state.0
                )))
            }
        }
        _ => Err(VerifyError::new(format!(
            "{name} não começa com state.restore r{}",
            id.0
        ))),
    }
}

/// Checks that inside region R every operation that may throw is an invoke
/// unwinding to R's landing, and that a block outside every region has no
/// invoke.
fn verify_block_in_region(function: &Function, block: &Block) -> Result<(), VerifyError> {
    let Some(region) = block.region else {
        if matches!(block.terminator, Terminator::Invoke(_)) {
            return Err(VerifyError::new(format!(
                "invoke em b{} fora de região de try",
                block.id.0
            )));
        }
        return Ok(());
    };
    // INVARIANT: `verify_regions` checked every block's region index first.
    let landing = function.regions[region.0 as usize].landing;
    if let Some(index) = block
        .instructions
        .iter()
        .position(|instruction| instruction.effects.contains(Effects::MAY_THROW))
    {
        return Err(VerifyError::new(format!(
            "b{} i{index} pode lançar dentro de r{} sem aresta de unwind",
            block.id.0, region.0
        )));
    }
    match &block.terminator {
        Terminator::Throw(_) => Err(VerifyError::new(format!(
            "throw em b{} dentro de r{}: desvie para o landing b{}",
            block.id.0, region.0, landing.0
        ))),
        Terminator::Invoke(invoke) => verify_invoke(block.id, region, landing, invoke),
        _ => Ok(()),
    }
}

/// Checks that an invoke wraps an operation with a result that declares
/// `MAY_THROW`, and unwinds to the landing of its block's region.
fn verify_invoke(
    source: BlockId,
    region: RegionId,
    landing: BlockId,
    invoke: &Invoke,
) -> Result<(), VerifyError> {
    if matches!(
        invoke.call,
        InstructionKind::RootStore { .. }
            | InstructionKind::SlowPathRootStore { .. }
            | InstructionKind::RootClear { .. }
            | InstructionKind::SlowPathRootClear { .. }
            | InstructionKind::ArgvClear { .. }
            | InstructionKind::GlobalDefine { .. }
            | InstructionKind::RestoreState { .. }
    ) {
        return Err(VerifyError::new(format!(
            "invoke em b{} envolve uma operação sem resultado",
            source.0
        )));
    }
    if !invoke.effects.contains(Effects::MAY_THROW) {
        return Err(VerifyError::new(format!(
            "invoke em b{} não declara MayThrow",
            source.0
        )));
    }
    if invoke.unwind != landing {
        return Err(VerifyError::new(format!(
            "invoke em b{} desvia para b{}, que não é o landing b{} de r{}",
            source.0, invoke.unwind.0, landing.0, region.0
        )));
    }
    Ok(())
}

/// Checks that each edge stays in its region, leaves it for an enclosing one,
/// or enters a region nested directly in the source's region.
fn verify_region_edges(
    function: &Function,
    block: &Block,
    blocks: &BTreeMap<BlockId, &Block>,
) -> Result<(), VerifyError> {
    for successor in block.terminator.successors() {
        let Some(target) = blocks.get(&successor).and_then(|target| target.region) else {
            continue;
        };
        let source = block.region;
        // INVARIANT: `verify_regions` checked every block's region index first.
        let enters_child = function.regions[target.0 as usize].parent == source;
        if !enters_child && !encloses(function, Some(target), source) {
            return Err(VerifyError::new(format!(
                "aresta b{} -> b{} entra em r{} sem vir da região pai",
                block.id.0, successor.0, target.0
            )));
        }
    }
    Ok(())
}

/// Whether `outer` is `inner` or one of its enclosing regions.
fn encloses(function: &Function, outer: Option<RegionId>, inner: Option<RegionId>) -> bool {
    let mut current = inner;
    loop {
        if current == outer {
            return true;
        }
        // INVARIANT: `verify_regions` checked every region index and that each
        // parent precedes its region, so the walk terminates.
        match current {
            Some(region) => current = function.regions[region.0 as usize].parent,
            None => return false,
        }
    }
}

/// Checks the two edges of an invoke: the normal successor takes the result
/// and then the normal arguments; the unwind successor takes the thrown value
/// and then the unwind arguments.
pub(crate) fn verify_invoke_edges(
    function: &Function,
    source: BlockId,
    invoke: &Invoke,
    blocks: &BTreeMap<BlockId, &Block>,
) -> Result<(), VerifyError> {
    let edges = [
        (
            "normal",
            invoke.normal,
            invoke.representation,
            &invoke.normal_arguments,
        ),
        (
            "de unwind",
            invoke.unwind,
            Representation::UnknownTagged,
            &invoke.unwind_arguments,
        ),
    ];
    for (kind, target, first, arguments) in edges {
        let Some(block) = blocks.get(&target) else {
            return Err(VerifyError::new(format!(
                "b{} salta para bloco inexistente b{}",
                source.0, target.0
            )));
        };
        if block.parameters.len() != arguments.len() + 1 {
            return Err(VerifyError::new(format!(
                "aresta {kind} b{} -> b{} passa {} valores para {} parâmetros",
                source.0,
                target.0,
                arguments.len() + 1,
                block.parameters.len()
            )));
        }
        // INVARIANT: `verify_function` checked that every terminator operand is
        // defined before this check, so each has a representation.
        let actual = std::iter::once(first).chain(
            arguments
                .iter()
                .map(|value| function.representations[value]),
        );
        for (actual, parameter) in actual.zip(&block.parameters) {
            if !accepts(parameter.representation, actual) {
                return Err(VerifyError::new(format!(
                    "aresta {kind} b{} -> b{} entrega {actual:?} a {:?}",
                    source.0, target.0, parameter.representation
                )));
            }
        }
    }
    Ok(())
}
