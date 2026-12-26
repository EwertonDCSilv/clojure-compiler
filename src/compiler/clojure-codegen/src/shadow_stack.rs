//! Inline shadow-stack frame entry, exit and `argv` addressing (#473).
//!
//! Generated functions used to call `cljn_gc_enter`, `cljn_gc_leave` and
//! `cljn_argv` for operations of a few instructions. These helpers emit the
//! same effects inline on the cached `gc_sp` (D1, ADR-0018):
//!
//! - entry checks capacity, clears the new slots to `nil` and advances the
//!   cached `gc_sp`; overflow branches to a cold call of `cljn_gc_enter`, which
//!   reports the same fatal diagnostic;
//! - exit stores the frame base to the global `gc_sp`, as `cljn_gc_leave` did;
//! - `argv` is `&gc_stack[gc_sp - argc]` computed from the cached `gc_sp`.
//!
//! A slot address is `gc_stack + (index << 3)`, which x86-64 folds into a
//! scaled addressing mode, and a constant part of the index, such as the
//! slot of a frame root or the depth of a push, becomes the immediate offset
//! of the access (#509).
//!
//! GC: the shadow-stack layout, the zeroed-slot invariant and the rule that the
//! global `gc_sp` is current before any runtime call or generated callee are
//! unchanged. Every caller of [`FnGen::inline_argv`] flushes `gc_sp` before the
//! call that consumes `argv`. Frames above [`crate::gc_frame::INLINE_FRAME_SLOTS`]
//! still call `cljn_gc_enter`.

use crate::constants::{GC_STACK_CAP, NIL};
use crate::gc_frame::inline_frame_entry;
use crate::{CValue, FnGen};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{
    types, InstBuilder, InstructionData, MemFlagsData as M, Opcode, ValueDef,
};

impl FnGen<'_> {
    /// Address of the runtime global `gc_sp`. ABI: `gc_sp` in runtime/10_gc.c.
    pub(crate) fn addr_gc_sp(&mut self) -> CValue {
        let global = self.data_ref(self.rt.gc_sp_data);
        self.builder.ins().symbol_value(self.ptr, global)
    }

    /// Address of the runtime array `gc_stack`. ABI: `gc_stack` in runtime/10_gc.c.
    fn addr_gc_stack(&mut self) -> CValue {
        let global = self.data_ref(self.rt.gc_stack_data);
        self.builder.ins().symbol_value(self.ptr, global)
    }

    /// Computes the address of `gc_stack[index]`.
    pub(crate) fn slot_addr(&mut self, index: CValue) -> CValue {
        let stack = self.addr_gc_stack();
        let offset = self.builder.ins().ishl_imm_s(index, 3);
        self.builder.ins().iadd(stack, offset)
    }

    /// The address and immediate offset of slot `gc_stack[index + slot]`.
    ///
    /// When `index` is a value plus a constant, the constant moves into the
    /// offset, so the address is shared by the neighbouring slots.
    pub(crate) fn slot_ref(&mut self, index: CValue, slot: i64) -> (CValue, i32) {
        let (variable, constant) = self.constant_offset(index);
        let offset = constant
            .checked_add(slot)
            .and_then(|slots| slots.checked_mul(8))
            .and_then(|bytes| i32::try_from(bytes).ok());
        match offset {
            Some(offset) => (self.slot_addr(variable), offset),
            None => {
                let whole = self.builder.ins().iadd_imm_s(index, slot);
                (self.slot_addr(whole), 0)
            }
        }
    }

    /// Splits `value` into `(variable, constant)` when an `iadd` of an
    /// `iconst` defines it, or returns `(value, 0)`.
    ///
    /// INVARIANT: `variable` is an operand of the instruction that defines
    /// `value`, so it dominates every point that `value` dominates.
    fn constant_offset(&self, value: CValue) -> (CValue, i64) {
        let dfg = &self.builder.func.dfg;
        let ValueDef::Result(inst, _) = dfg.value_def(value) else {
            return (value, 0);
        };
        let InstructionData::Binary {
            opcode: Opcode::Iadd,
            args: [left, right],
        } = dfg.insts[inst]
        else {
            return (value, 0);
        };
        match (self.constant_of(left), self.constant_of(right)) {
            (_, Some(constant)) => (left, constant),
            (Some(constant), _) => (right, constant),
            _ => (value, 0),
        }
    }

    /// Enters a frame of `slots` cleared root slots and returns its base index.
    ///
    /// GC: the cached `gc_sp` must be initialized (entry block) before the call.
    pub(crate) fn inline_gc_enter(&mut self, slots: usize) -> CValue {
        let count = self.builder.ins().iconst(types::I64, slots as i64);
        if !inline_frame_entry(slots) {
            return self.call1(self.rt.gc_enter, count);
        }
        let base = self.read_sp();
        let top = self.builder.ins().iadd(base, count);
        let overflow = self
            .builder
            .ins()
            .icmp_imm_s(IntCC::SignedGreaterThan, top, GC_STACK_CAP);
        let fatal = self.builder.create_block();
        let fits = self.builder.create_block();
        self.builder.set_cold_block(fatal);
        self.builder.ins().brif(overflow, fatal, &[], fits, &[]);

        self.builder.switch_to_block(fatal);
        self.builder.seal_block(fatal);
        // INVARIANT: cljn_gc_enter exits on overflow, so this call never returns.
        self.call1(self.rt.gc_enter, count);
        self.builder.ins().jump(fits, &[]);

        self.builder.switch_to_block(fits);
        self.builder.seal_block(fits);
        self.clear_slots(base, slots);
        self.write_sp(top);
        base
    }

    /// Stores `nil` into the `slots` shadow-stack slots starting at `base`.
    fn clear_slots(&mut self, base: CValue, slots: usize) {
        if slots == 0 {
            return;
        }
        let first = self.slot_addr(base);
        let nil = self.builder.ins().iconst(types::I64, NIL);
        for slot in 0..slots {
            self.builder
                .ins()
                .store(M::trusted(), nil, first, (slot * 8) as i32);
        }
    }

    /// Leaves the current frame by restoring the global `gc_sp` to `base`.
    pub(crate) fn inline_gc_leave(&mut self, base: CValue) {
        let global = self.addr_gc_sp();
        self.builder.ins().store(M::trusted(), base, global, 0);
    }

    /// Returns the address of the top `argc` shadow-stack slots.
    pub(crate) fn inline_argv(&mut self, argc: CValue) -> CValue {
        let sp = self.read_sp();
        let Some(count) = self.constant_of(argc) else {
            let first = self.builder.ins().isub(sp, argc);
            return self.slot_addr(first);
        };
        let (address, offset) = self.slot_ref(sp, -count);
        if offset == 0 {
            return address;
        }
        self.builder.ins().iadd_imm_s(address, i64::from(offset))
    }
}
