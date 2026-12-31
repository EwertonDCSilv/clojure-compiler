//! Which safepoints of a function are likely to run (#1465).
//!
//! A checked operation's only safepoint is its slow path. For fixnum operands
//! that path is cold, so a root store or clear placed on it costs nothing on
//! the path that runs. For a boxed number, such as a double, the operation
//! takes its slow path every time, and a slow-path store costs as much as a
//! full one. The root placement asks this module which safepoints are *hot*,
//! so that it promotes a repeated slow-path store or clear to one full store
//! or clear only when the later safepoints run anyway.
//!
//! A safepoint is hot unless it is a checked operation whose operands are not
//! known to be boxed numbers. A value *may be a boxed number* when it is a
//! heap reference, such as a loaded double constant, the result of a scalar
//! operation with such an operand, a copy of one, or a block parameter that
//! receives one on some edge. The core calls with a fast path and the inline
//! primitives are never hot: their fast paths cover heap operands such as
//! vectors.
//!
//! The answer is a cost hint only. GC: the strict verifier proves every
//! placement, whatever this module returns.

use crate::analysis::Site;
use crate::{Function, InstructionKind, Representation, Terminator, ValueId};
use std::collections::BTreeSet;

/// The hot safepoints of one function, as the module documentation defines
/// them.
pub(crate) struct HotSites {
    boxed: BTreeSet<ValueId>,
}

impl HotSites {
    /// Computes the values of `function` that may be boxed numbers: a fixed
    /// point that only grows its set. O(iterations × instructions).
    pub(crate) fn new(function: &Function) -> Self {
        let mut boxed = BTreeSet::new();
        loop {
            let before = boxed.len();
            for block in &function.blocks {
                for instruction in &block.instructions {
                    if let Some(result) = instruction.result {
                        if derives_boxed(&instruction.kind, instruction.representation, &boxed) {
                            boxed.insert(result);
                        }
                    }
                }
                flow_to_parameters(function, &block.terminator, &mut boxed);
            }
            if boxed.len() == before {
                return Self { boxed };
            }
        }
    }

    /// Whether safepoint `site` of `function` is hot. A site that does not
    /// name an instruction of `function` is hot.
    pub(crate) fn is_hot(&self, function: &Function, site: Site) -> bool {
        let Site::Instruction(block, index) = site else {
            return true;
        };
        let Some(instruction) = function
            .block(block)
            .and_then(|block| block.instructions.get(index))
        else {
            return true;
        };
        match instruction.kind {
            InstructionKind::Unary { value, .. } => self.boxed.contains(&value),
            InstructionKind::Binary { left, right, .. } => {
                self.boxed.contains(&left) || self.boxed.contains(&right)
            }
            ref kind => !kind.has_slow_path(),
        }
    }
}

/// The values of `function` that may be boxed numbers, as the module
/// documentation defines them. The backend lowers a checked operation with
/// an inline double path only when an operand is one of them (#1181).
pub fn may_be_boxed_numbers(function: &Function) -> BTreeSet<ValueId> {
    HotSites::new(function).boxed
}

/// Whether the result of an instruction of `kind` and `representation` may be
/// a boxed number, given the values `boxed` already known to be.
fn derives_boxed(
    kind: &InstructionKind,
    representation: Option<Representation>,
    boxed: &BTreeSet<ValueId>,
) -> bool {
    match kind {
        InstructionKind::Copy(value) | InstructionKind::Unary { value, .. } => {
            boxed.contains(value)
        }
        InstructionKind::Binary { left, right, .. } => {
            boxed.contains(left) || boxed.contains(right)
        }
        _ => representation == Some(Representation::HeapReference),
    }
}

/// Adds to `boxed` each parameter of a successor of `terminator` that
/// receives a value of `boxed` from it.
fn flow_to_parameters(function: &Function, terminator: &Terminator, boxed: &mut BTreeSet<ValueId>) {
    for (target, arguments) in terminator.argument_edges() {
        let Some(target) = function.block(target) else {
            continue;
        };
        for (parameter, argument) in target.parameters.iter().zip(arguments) {
            if boxed.contains(argument) {
                boxed.insert(parameter.value);
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/slow_paths/mod.rs"]
mod tests;
