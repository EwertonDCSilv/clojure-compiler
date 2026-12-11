//! Batch construction of short dynamic vector literals (#654).
//!
//! A literal of at most [`VEC_TAIL_WIDTH`] items fits in the tail node of a
//! persistent vector, so it lowers to one `cljn_vec_of` call over its spilled
//! items instead of `cljn_vec_empty` followed by one persistent `conj` per
//! item. Longer literals keep that `conj` chain in `gen_vec_build`.
//!
//! INVARIANT: items are evaluated left to right and spilled into consecutive
//! shadow-stack slots, so the top `n` slots are the items in order.
//! GC: every item stays rooted in its slot across the call, whose only safepoint
//! precedes reading them; the result is returned unrooted, like the `conj`
//! chain. ABI: `vec_of` of [`crate::runtime_abi::Runtime`].

use crate::{CValue, FnGen};
use clojure_analyzer::Ast;
use clojure_diagnostics::Diagnostic;
use cranelift_codegen::ir::{types, InstBuilder};

/// Items of the tail node of a persistent vector.
///
/// ABI: matches `VWIDTH` in runtime/00_types.c.
pub(crate) const VEC_TAIL_WIDTH: usize = 32;

impl FnGen<'_> {
    /// Builds a vector literal of at most [`VEC_TAIL_WIDTH`] items with one
    /// `cljn_vec_of` call.
    ///
    /// # Errors
    ///
    /// Propagates item lowering failures.
    pub(crate) fn gen_vec_of(&mut self, items: &[Ast]) -> Result<CValue, Diagnostic> {
        debug_assert!(items.len() <= VEC_TAIL_WIDTH);
        for item in items {
            self.spill_arg(item)?;
        }
        let count = self.builder.ins().iconst(types::I64, items.len() as i64);
        let first = self.inline_argv(count);
        let vector = self.call2(self.rt.vec_of, first, count);
        self.gc_popn(items.len());
        Ok(vector)
    }
}
