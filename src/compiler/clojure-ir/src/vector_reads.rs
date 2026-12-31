//! The proofs of the index reads of proven vectors (#1532).
//!
//! [`crate::invariant_version`] turns the `nth` of a versioned loop's copy on
//! a value its header proves a persistent vector into an
//! [`InlineOp::VectorNth`], which tests neither the pointer nor the type of
//! that value. Once the SCCP has run, [`prove_indices`] marks each such read
//! whose index the facts prove a fixnum, so the backend drops the index's tag
//! test too. [`verify_vector_reads`] rejects a read whose vector or marked
//! index no fact justifies, as the verifier of a narrowed representation
//! does.

use crate::facts::{Fact, TypeSet};
use crate::sccp::Facts;
use crate::{Block, Function, InlineOp, InstructionKind, VerifyError};

/// Marks the index reads of proven vectors in `function` whose index the
/// facts `facts` prove a fixnum; returns how many.
pub(crate) fn prove_indices(function: &mut Function, facts: &Facts) -> usize {
    let mut proven = 0;
    for block in &mut function.blocks {
        let id = block.id;
        for instruction in &mut block.instructions {
            let InstructionKind::InlineCall { op, arguments } = &mut instruction.kind else {
                continue;
            };
            let fixnum = arguments
                .get(1)
                .and_then(|index| facts.fact_in(id, *index))
                .is_some_and(Fact::is_fixnum);
            if *op
                == (InlineOp::VectorNth {
                    proven_index: false,
                })
                && fixnum
            {
                *op = InlineOp::VectorNth { proven_index: true };
                proven += 1;
            }
        }
    }
    proven
}

/// Error unless every index read of a proven vector in the executable `block`
/// of `function` reads a value that the facts `facts` prove a persistent
/// vector, at an index they prove a fixnum when the read is marked so.
///
/// # Errors
///
/// A [`VerifyError`] naming the first read without a justifying fact.
pub(crate) fn verify_vector_reads(
    function: &Function,
    block: &Block,
    facts: &Facts,
) -> Result<(), VerifyError> {
    for instruction in &block.instructions {
        let InstructionKind::InlineCall {
            op: InlineOp::VectorNth { proven_index },
            arguments,
        } = &instruction.kind
        else {
            continue;
        };
        let fact = |position: usize| {
            arguments
                .get(position)
                .and_then(|value| facts.fact_in(block.id, *value))
        };
        let vector = fact(0)
            .is_some_and(|fact| !fact.types.is_empty() && fact.types.is_subset(TypeSet::VECTOR));
        let index = !*proven_index || fact(1).is_some_and(Fact::is_fixnum);
        if !(vector && index) {
            return Err(VerifyError::new(format!(
                "{}: {:?} lê vetor sem fato que o justifique",
                function.name, instruction.result
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../tests/unit/vector_reads/mod.rs"]
mod tests;
