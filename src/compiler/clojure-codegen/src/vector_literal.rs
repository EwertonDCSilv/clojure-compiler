//! Batch construction of dynamic vector literals (#654).
//!
//! A literal of at most [`VEC_TAIL_WIDTH`] items fits in the tail node of a
//! persistent vector, so it lowers to one `cljn_vec_of` call over its spilled
//! items. A longer literal fills one transient vector with `conj!` and freezes
//! it with `persistent!`, allocating trie nodes only; a persistent `conj` per
//! item would copy the tail and allocate a vector for every item.
//!
//! INVARIANT: items are evaluated left to right and spilled into consecutive
//! shadow-stack slots, so the top `n` slots are the items in order.
//! GC: every item stays rooted in its slot across each runtime call; results
//! are returned unrooted. ABI: `vec_of`, `vec_empty`, `transient`, `conj_bang`
//! and `persistent_bang` of [`crate::runtime_abi::Runtime`].

use crate::{CValue, FnGen};
use clojure_analyzer::Ast;
use clojure_diagnostics::Diagnostic;
use cranelift_codegen::ir::{types, InstBuilder};

/// Items of the tail node of a persistent vector.
///
/// ABI: matches `VWIDTH` in runtime/00_types.c.
pub(crate) const VEC_TAIL_WIDTH: usize = 32;

impl FnGen<'_> {
    /// Builds a vector literal with dynamic items, choosing the batch call for
    /// a literal that fits the tail node and a transient otherwise.
    ///
    /// # Errors
    ///
    /// Propagates item lowering failures.
    pub(crate) fn gen_vec_build(&mut self, items: &[Ast]) -> Result<CValue, Diagnostic> {
        if items.len() <= VEC_TAIL_WIDTH {
            return self.gen_vec_of(items);
        }
        self.gen_vec_transient(items)
    }

    /// Builds a vector literal longer than the tail node through one transient.
    ///
    /// GC: the empty vector is rooted while `cljn_transient` may collect, and
    /// the transient is rooted across every `conj!`, which returns its receiver,
    /// and across `persistent!`.
    fn gen_vec_transient(&mut self, items: &[Ast]) -> Result<CValue, Diagnostic> {
        let mut values = Vec::with_capacity(items.len());
        for item in items {
            values.push(self.spill_arg(item)?);
        }
        let empty = self.call0(self.rt.vec_empty);
        self.gc_push_val(empty);
        let transient = self.call1(self.rt.transient, empty);
        self.gc_popn(1);
        self.gc_push_val(transient);
        for value in values {
            self.call2(self.rt.conj_bang, transient, value);
        }
        let vector = self.call1(self.rt.persistent_bang, transient);
        self.gc_popn(items.len() + 1);
        Ok(vector)
    }

    /// Builds a vector literal of at most [`VEC_TAIL_WIDTH`] items with one
    /// `cljn_vec_of` call.
    ///
    /// # Errors
    ///
    /// Propagates item lowering failures.
    fn gen_vec_of(&mut self, items: &[Ast]) -> Result<CValue, Diagnostic> {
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
