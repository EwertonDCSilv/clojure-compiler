//! Keeps the region table consistent after unreachable blocks are removed: a
//! region whose landing is gone has no reachable invoke left, so it is dropped,
//! its blocks move to the nearest surviving enclosing region, its state
//! instructions disappear, and the remaining regions are renumbered in order.

use crate::{Function, InstructionKind, RegionId};

/// Drops every region of `function` whose landing block no longer exists, and
/// returns how many were dropped.
pub(crate) fn prune_regions(function: &mut Function) -> usize {
    let kept: Vec<bool> = function
        .regions
        .iter()
        .map(|region| function.block(region.landing).is_some())
        .collect();
    let dropped = kept.iter().filter(|keep| !**keep).count();
    if dropped == 0 {
        return 0;
    }
    let renumbered = renumbering(function, &kept);
    let old_regions = std::mem::take(&mut function.regions);
    for (index, mut region) in old_regions.into_iter().enumerate() {
        if kept[index] {
            region.parent = region
                .parent
                .and_then(|parent| renumbered[parent.0 as usize]);
            function.regions.push(region);
        }
    }
    for block in &mut function.blocks {
        block.region = block
            .region
            .and_then(|region| renumbered[region.0 as usize]);
        let representations = &mut function.representations;
        block.instructions.retain_mut(|instruction| {
            let region = match &mut instruction.kind {
                InstructionKind::SaveState(region)
                | InstructionKind::RestoreState { region, .. } => region,
                _ => return true,
            };
            let survives = kept[region.0 as usize];
            if survives {
                // INVARIANT: a kept region maps to itself, renumbered.
                *region = renumbered[region.0 as usize].unwrap_or(*region);
            } else if let Some(result) = instruction.result {
                representations.remove(&result);
            }
            survives
        });
    }
    dropped
}

/// For each old region, the new identifier of the nearest kept region that is
/// it or encloses it; `None` when no enclosing region survives.
fn renumbering(function: &Function, kept: &[bool]) -> Vec<Option<RegionId>> {
    let mut next = 0;
    let mut map: Vec<Option<RegionId>> = Vec::with_capacity(kept.len());
    for (index, region) in function.regions.iter().enumerate() {
        if kept[index] {
            map.push(Some(RegionId(next)));
            next += 1;
        } else {
            // INVARIANT: the verified input lists each parent before its
            // regions, so the parent's entry exists.
            map.push(region.parent.and_then(|parent| map[parent.0 as usize]));
        }
    }
    map
}
