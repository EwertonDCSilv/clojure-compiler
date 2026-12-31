//! Inline fast path of two-argument `(nth coll index)` (ADR-0006, ADR-0008,
//! #1386; shared with the IR backend since #1456).
//!
//! A persistent or transient vector with an in-range fixnum index reads its
//! shared tail/trie layout directly, and an ASCII string its byte. Every other
//! case calls `cljn_nth`, which owns nil, capabilities, sequences, and the
//! out-of-bounds error; that fallback can allocate. The IR backend also reads
//! a proven vector without the pointer and type tests (#1532).
//!
//! INVARIANT: the type byte is read only after the pointer guard, and the
//! count, tail, root, and shift fields only once the type is a vector layout.
//! A negative index is out of bounds in unsigned order.

use crate::constants::{PV_COUNT, PV_ROOT, PV_SHIFT, PV_TAIL, PV_TAILLEN, VNODE_SLOTS};
use crate::{CValue, FnGen};
use clojure_analyzer::Ast;
use clojure_diagnostics::Diagnostic;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::MemFlagsData as M;
use cranelift_codegen::ir::{types, Block, InstBuilder};

impl FnGen<'_> {
    /// Lowers two-argument `(nth coll index)` with the inline fast path and
    /// `cljn_nth` as its slow path. Net-zero shadow-stack effect.
    ///
    /// # Errors
    ///
    /// Propagates operand lowering failures.
    pub(crate) fn gen_nth_fast(&mut self, args: &[Ast]) -> Result<CValue, Diagnostic> {
        let (coll, coll_pushed) = self.operand(&args[0])?;
        let (idx, idx_pushed) = self.operand(&args[1])?;
        let result = self.nth_values(coll, idx);
        self.gc_popn(coll_pushed as usize + idx_pushed as usize);
        Ok(result)
    }

    /// `(nth coll idx)` of the evaluated `coll` and `idx`: the vector or
    /// ASCII string read inline, else `cljn_nth`. Shared by the direct path
    /// and the IR backend (#1456).
    ///
    /// GC: the caller keeps both values rooted; the slow path stores the
    /// pending slow-path roots of the IR backend first.
    pub(crate) fn nth_values(&mut self, coll: CValue, idx: CValue) -> CValue {
        let type_b = self.builder.create_block();
        let vec_b = self.builder.create_block();
        let slow_b = self.builder.create_block();
        let merge = self.builder.create_block();
        self.builder.append_block_param(merge, types::I64);

        let pre = self.heap_and_fixnum_guard(coll, idx);
        self.builder.ins().brif(pre, type_b, &[], slow_b, &[]);

        // Reading the type byte is safe only after the pointer guard.
        self.builder.switch_to_block(type_b);
        self.builder.seal_block(type_b);
        let ty = self.builder.ins().load(types::I8, M::trusted(), coll, 0);
        let is_vec = self.vector_layout_guard(ty);
        let str_b = self.builder.create_block(); // ASCII strings (#1386)
        self.builder.ins().brif(is_vec, vec_b, &[], str_b, &[]);
        self.string_index_block(str_b, (coll, idx), slow_b, merge);
        self.vector_read(vec_b, (coll, idx), slow_b, merge);

        // Slow path owns complete type/bounds semantics and diagnostics.
        self.builder.switch_to_block(slow_b);
        self.builder.seal_block(slow_b);
        self.store_slow_path_roots();
        let sres = self.call2(self.rt.p_nth, coll, idx);
        self.builder.ins().jump(merge, &[sres.into()]);

        self.builder.switch_to_block(merge);
        self.builder.seal_block(merge);
        self.builder.block_params(merge)[0]
    }

    /// `(nth coll idx)` of a `coll` that the IR proves a persistent vector
    /// (#1532): the vector read inline without the pointer and type tests,
    /// else `cljn_nth`, which owns the out-of-bounds error. With
    /// `proven_index`, the IR also proves `idx` a fixnum, and its tag is not
    /// tested.
    ///
    /// GC: the caller keeps both values rooted; the slow path stores the
    /// pending slow-path roots of the IR backend first.
    pub(crate) fn proven_vector_nth_values(
        &mut self,
        coll: CValue,
        idx: CValue,
        proven_index: bool,
    ) -> CValue {
        let vec_b = self.builder.create_block();
        let slow_b = self.builder.create_block();
        let merge = self.builder.create_block();
        self.builder.append_block_param(merge, types::I64);
        if proven_index {
            self.builder.ins().jump(vec_b, &[]);
        } else {
            let tag = self.builder.ins().band_imm_s(idx, 1);
            self.builder.ins().brif(tag, vec_b, &[], slow_b, &[]);
        }
        self.vector_read(vec_b, (coll, idx), slow_b, merge);
        self.builder.switch_to_block(slow_b);
        self.builder.seal_block(slow_b);
        self.store_slow_path_roots();
        let sres = self.call2(self.rt.p_nth, coll, idx);
        self.builder.ins().jump(merge, &[sres.into()]);
        self.builder.switch_to_block(merge);
        self.builder.seal_block(merge);
        self.builder.block_params(merge)[0]
    }

    /// Emits from `block` the read of a vector `coll` at the tagged fixnum
    /// `idx`: jumps to `merge` with the element when `idx` is in bounds, and
    /// to `slow` otherwise. Calls nothing.
    fn vector_read(
        &mut self,
        block: Block,
        (coll, idx): (CValue, CValue),
        slow: Block,
        merge: Block,
    ) {
        let inb_b = self.builder.create_block();
        let tail_b = self.builder.create_block();
        let trie_b = self.builder.create_block();

        // Unbox and bounds-check; the slow arity-2 path throws out of bounds.
        self.builder.switch_to_block(block);
        self.builder.seal_block(block);
        let i = self.builder.ins().sshr_imm_s(idx, 1);
        let count = self
            .builder
            .ins()
            .load(types::I64, M::trusted(), coll, PV_COUNT);
        let oob = self
            .builder
            .ins()
            .icmp(IntCC::UnsignedGreaterThanOrEqual, i, count);
        self.builder.ins().brif(oob, slow, &[], inb_b, &[]);

        // In-bounds path selects tail or trie storage.
        self.builder.switch_to_block(inb_b);
        self.builder.seal_block(inb_b);
        let tail_len = self
            .builder
            .ins()
            .load(types::I64, M::trusted(), coll, PV_TAILLEN);
        let tailoff = self.builder.ins().isub(count, tail_len);
        let in_tail = self
            .builder
            .ins()
            .icmp(IntCC::SignedGreaterThanOrEqual, i, tailoff);
        self.builder.ins().brif(in_tail, tail_b, &[], trie_b, &[]);

        // Tail fast path: tail->slots[i - tailoff].
        self.builder.switch_to_block(tail_b);
        self.builder.seal_block(tail_b);
        let tail = self
            .builder
            .ins()
            .load(types::I64, M::trusted(), coll, PV_TAIL);
        let ti = self.builder.ins().isub(i, tailoff);
        let toff = self.builder.ins().ishl_imm_s(ti, 3);
        let taddr = self.builder.ins().iadd(tail, toff);
        let tres = self
            .builder
            .ins()
            .load(types::I64, M::trusted(), taddr, VNODE_SLOTS);
        self.builder.ins().jump(merge, &[tres.into()]);

        self.trie_read(trie_b, coll, i, merge);
    }

    /// Emits from `block` the walk of the trie of vector `coll` down to the
    /// leaf of the raw in-bounds index `i`, and jumps to `merge` with its
    /// element. Calls nothing.
    fn trie_read(&mut self, block: Block, coll: CValue, i: CValue, merge: Block) {
        let loop_b = self.builder.create_block();
        self.builder.append_block_param(loop_b, types::I64); // node
        self.builder.append_block_param(loop_b, types::I64); // level
        let descend_b = self.builder.create_block();
        let leaf_b = self.builder.create_block();

        // Trie path begins at root and shift.
        self.builder.switch_to_block(block);
        self.builder.seal_block(block);
        let root = self
            .builder
            .ins()
            .load(types::I64, M::trusted(), coll, PV_ROOT);
        let shift = self
            .builder
            .ins()
            .load(types::I64, M::trusted(), coll, PV_SHIFT);
        self.builder
            .ins()
            .jump(loop_b, &[root.into(), shift.into()]);

        // Walk internal nodes until the leaf level.
        self.builder.switch_to_block(loop_b);
        let node = self.builder.block_params(loop_b)[0];
        let level = self.builder.block_params(loop_b)[1];
        let more = self
            .builder
            .ins()
            .icmp_imm_s(IntCC::SignedGreaterThan, level, 0);
        self.builder.ins().brif(more, descend_b, &[], leaf_b, &[]);

        // Select five index bits per trie level.
        self.builder.switch_to_block(descend_b);
        self.builder.seal_block(descend_b);
        let sh = self.builder.ins().sshr(i, level);
        let sub = self.builder.ins().band_imm_s(sh, 31);
        let child = self.slot_at(node, sub);
        let level2 = self.builder.ins().iadd_imm_s(level, -5);
        self.builder
            .ins()
            .jump(loop_b, &[child.into(), level2.into()]);
        self.builder.seal_block(loop_b); // preds: block, descend_b

        // Read the leaf slot.
        self.builder.switch_to_block(leaf_b);
        self.builder.seal_block(leaf_b);
        let slot = self.builder.ins().band_imm_s(i, 31);
        let lres = self.slot_at(node, slot);
        self.builder.ins().jump(merge, &[lres.into()]);
    }

    /// The word at slot `index` of the vector node `node`.
    fn slot_at(&mut self, node: CValue, index: CValue) -> CValue {
        let offset = self.builder.ins().ishl_imm_s(index, 3);
        let address = self.builder.ins().iadd(node, offset);
        self.builder
            .ins()
            .load(types::I64, M::trusted(), address, VNODE_SLOTS)
    }
}
