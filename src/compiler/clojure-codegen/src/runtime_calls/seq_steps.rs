//! Inline step of `next` over cons cells (#1476).
//!
//! `(next coll)` is the compiled-core `clojure_core__next`, which calls
//! `cljn_rest` and then `cljn_seq`: three calls for every step down a list.
//! [`FnGen::next_values`] reads the tail inline when `coll` is a cons cell
//! whose tail is the end of the list or another cons cell, the whole of a
//! list built by `cons`, `list` or a list literal. Any other tail of a cons
//! cell, such as the lazy rest of a realized lazy seq, goes to `cljn_seq`
//! directly. Any receiver that is not a cons cell (`nil`, `()`, a vector, a
//! string, a map, an unrealized lazy seq) keeps the core call, so its
//! realization, materialization and errors are unchanged.
//!
//! INVARIANT: `cljn_seq` returns a cons cell unchanged and maps `nil` and
//! `()` to `nil`, and `cljn_rest` of a cons cell `c` is its tail, so
//! `(seq (rest c))` is `(seq tail)`: the tail itself when it is a cons cell,
//! and `nil` when it is `nil` or `()`. A cons cell with metadata is a
//! `T_CONS` with the same `tail` offset.
//! GC: the fast path reads two words and allocates nothing. The caller keeps
//! `coll` rooted, so its tail is reachable during `cljn_seq`, which roots its
//! argument itself. Both calls store the pending slow-path roots of the IR
//! backend first; the core call roots its argument in the `argv` slot.

use crate::constants::{CONS_TAIL, EMPTY, NIL, T_CONS};
use crate::{CValue, FnGen};
use clojure_analyzer::Ast;
use clojure_diagnostics::Diagnostic;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::MemFlagsData as M;
use cranelift_codegen::ir::{types, Block, InstBuilder};
use cranelift_module::FuncId;

/// The linkage name of the compiled-core `next`.
const NEXT: &str = "clojure_core__next";

impl FnGen<'_> {
    /// Lowers `(next coll)`, a direct call of the compiled-core `next`, with
    /// the inline cons step and the call as its slow path; `Ok(None)`,
    /// emitting nothing, for any other function or arity. Net-zero
    /// shadow-stack effect.
    ///
    /// # Errors
    ///
    /// Propagates operand lowering failures.
    pub(super) fn gen_core_next(
        &mut self,
        name: &str,
        args: &[Ast],
    ) -> Result<Option<CValue>, Diagnostic> {
        let [coll] = args else {
            return Ok(None);
        };
        if name != NEXT {
            return Ok(None);
        }
        self.stats.borrow_mut().inline_core_calls += 1;
        let (value, pushed) = self.operand(coll)?;
        // INVARIANT: the caller lowers calls to declared top-level functions,
        // each with an entry in `fn_ids`.
        let (callee, _) = self.fn_ids[name];
        let next = self.next_values(value, callee);
        self.gc_popn(usize::from(pushed));
        Ok(Some(next))
    }

    /// `(next coll)` of the tagged `coll`: the tail of a cons cell read
    /// inline when it is a cons cell, `nil` when it is `nil` or `()`, the
    /// `cljn_seq` of any other tail, and for any other `coll` the result of
    /// the generic call of `callee`, the compiled-core `next`. Shared by the
    /// direct path and the IR backend.
    ///
    /// GC: the caller keeps `coll` rooted; both calls store the pending
    /// slow-path roots of the IR backend first.
    pub(crate) fn next_values(&mut self, coll: CValue, callee: FuncId) -> CValue {
        let slow = self.builder.create_block();
        let tail_seq = self.builder.create_block();
        let more = self.builder.create_block();
        let merge = self.builder.create_block();
        self.builder.append_block_param(merge, types::I64);
        self.continue_if_cons(coll, slow);
        let tail = self
            .builder
            .ins()
            .load(types::I64, M::trusted(), coll, CONS_TAIL);
        let empty = self.builder.ins().icmp_imm_s(IntCC::Equal, tail, EMPTY);
        let nil = self.builder.ins().icmp_imm_s(IntCC::Equal, tail, NIL);
        let end = self.builder.ins().bor(empty, nil);
        let nil_value = self.builder.ins().iconst(types::I64, NIL);
        self.builder
            .ins()
            .brif(end, merge, &[nil_value.into()], more, &[]);

        self.builder.switch_to_block(more);
        self.builder.seal_block(more);
        self.continue_if_cons(tail, tail_seq);
        self.builder.ins().jump(merge, &[tail.into()]);

        self.builder.switch_to_block(tail_seq);
        self.builder.seal_block(tail_seq);
        self.store_slow_path_roots_kept();
        let seq = self.call1(self.rt.seq, tail);
        self.builder.ins().jump(merge, &[seq.into()]);

        self.builder.switch_to_block(slow);
        self.builder.seal_block(slow);
        self.store_slow_path_roots();
        let general = self.core_slow_call_to(callee, &[coll]);
        self.builder.ins().jump(merge, &[general.into()]);

        self.builder.switch_to_block(merge);
        self.builder.seal_block(merge);
        self.builder.block_params(merge)[0]
    }

    /// Continues in a new block when the tagged `value` is a cons cell, and
    /// branches to `slow` otherwise.
    ///
    /// INVARIANT: the type byte is read only from an aligned non-null heap
    /// pointer, whose header every heap object has.
    fn continue_if_cons(&mut self, value: CValue, slow: Block) {
        let header = self.builder.create_block();
        let cell = self.builder.create_block();
        let pointer = self.is_heap_pointer(value);
        self.builder.ins().brif(pointer, header, &[], slow, &[]);
        self.builder.switch_to_block(header);
        self.builder.seal_block(header);
        let ty = self
            .builder
            .ins()
            .uload8(types::I64, M::trusted(), value, 0);
        let is_cons = self.builder.ins().icmp_imm_s(IntCC::Equal, ty, T_CONS);
        self.builder.ins().brif(is_cons, cell, &[], slow, &[]);
        self.builder.switch_to_block(cell);
        self.builder.seal_block(cell);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/runtime_calls/seq_steps/mod.rs"]
mod tests;
