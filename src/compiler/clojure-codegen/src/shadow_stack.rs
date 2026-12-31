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
//! The global `gc_sp` is written by a flush before each call and reloaded
//! after it (#483). `FnGen::sp_global` records the value the global holds,
//! valid only in the block where it was loaded or flushed, and a flush of
//! that same value in that block is elided: two calls with no push or pop
//! between them store `gc_sp` once. A push and its pop fold back into the
//! same SSA value. The reload is kept: skipping it after a call that leaves
//! `gc_sp` unchanged keeps the pre-call value live across the call, which
//! costs a callee-saved register and measured more instructions than the
//! reload on lisp-bench `fib` and `loop`.
//!
//! A root store that writes the value a slot already holds is elided as
//! well (#483): [`SlotStores`] keeps the values the frame and push stores of
//! the current block wrote since its last call. A call forgets them, since a
//! callee writes the slots above `gc_sp`, which include popped push slots.
//!
//! INVARIANT: the record is per block, so control flow from another block,
//! a loop header or an exception handler never inherits it, and the next
//! call there flushes. The one exception is the IR backend (#511): a block
//! whose incoming edges were all emitted carrying the same synchronized
//! value inherits it through [`FnGen::inherit_synchronized_sp`], which seals
//! the block and checks that the cached `gc_sp` resolves to that value.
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
use cranelift_codegen::ir::Block;
use cranelift_codegen::ir::{
    types, InstBuilder, InstructionData, MemFlagsData as M, Opcode, ValueDef,
};

/// Which shadow-stack slots a root store writes.
#[derive(Debug, Clone, Copy)]
pub(crate) enum SlotKind {
    /// A root slot of the function's frame, indexed from the frame base.
    Frame,
    /// A temporary pushed above the frame, indexed from the cached `gc_sp`.
    Push,
}

/// The values one kind of slot store wrote, by slot offset from one base.
#[derive(Debug, Default)]
struct SlotTable {
    /// The index value the offsets are relative to.
    base: Option<CValue>,
    /// The value last stored at each offset.
    values: Vec<(i64, CValue)>,
}

impl SlotTable {
    /// Whether the slot at `offset` from `base` holds `value`.
    fn holds(&self, base: CValue, offset: i64, value: CValue) -> bool {
        self.base == Some(base) && self.values.contains(&(offset, value))
    }

    /// Records that `value` was stored at `offset` from `base`. A store from
    /// another base may alias any recorded slot, so it forgets them.
    fn record(&mut self, base: CValue, offset: i64, value: CValue) {
        if self.base != Some(base) {
            self.base = Some(base);
            self.values.clear();
        }
        self.values.retain(|(recorded, _)| *recorded != offset);
        self.values.push((offset, value));
    }
}

/// The root slot stores of the current block since its last call (#483).
///
/// INVARIANT: frame slots lie below the first push slot, so the two tables
/// never describe the same slot.
#[derive(Debug, Default)]
pub(crate) struct SlotStores {
    /// The block the tables describe.
    block: Option<Block>,
    frame: SlotTable,
    pushes: SlotTable,
}

impl SlotStores {
    /// The table of `kind` for `block`, emptied when `block` changed.
    fn table(&mut self, block: Option<Block>, kind: SlotKind) -> &mut SlotTable {
        if self.block != block {
            self.forget();
            self.block = block;
        }
        match kind {
            SlotKind::Frame => &mut self.frame,
            SlotKind::Push => &mut self.pushes,
        }
    }

    /// Forgets every recorded store, at a call.
    pub(crate) fn forget(&mut self) {
        self.frame = SlotTable::default();
        self.pushes = SlotTable::default();
    }
}

impl FnGen<'_> {
    /// Stores `value` at `gc_stack[index + slot]` unless this block already
    /// stored it there since its last call, and returns whether it stored.
    pub(crate) fn store_slot(
        &mut self,
        kind: SlotKind,
        (index, slot): (CValue, i64),
        value: CValue,
    ) -> bool {
        let (base, constant) = self.constant_offset(index);
        let offset = constant.saturating_add(slot);
        let block = self.builder.current_block();
        if self
            .slot_stores
            .table(block, kind)
            .holds(base, offset, value)
        {
            return false;
        }
        let (address, immediate) = self.slot_ref(index, slot);
        self.builder
            .ins()
            .store(M::trusted(), value, address, immediate);
        self.slot_stores
            .table(block, kind)
            .record(base, offset, value);
        true
    }

    /// Stores the IR backend's slow-path roots (D60 of #510) at the start of
    /// a checked operation's slow path, before its runtime call. The direct
    /// path never sets any, so this emits nothing there.
    ///
    /// GC: the slow path is the operation's only safepoint, so the roots are
    /// visible whenever the collector can run; the fast path writes nothing.
    pub(crate) fn store_slow_path_roots(&mut self) {
        for (slot, value) in std::mem::take(&mut self.slow_path_roots) {
            self.set_frame_slot(slot, value);
        }
    }

    /// Stores the IR backend's slow-path roots as
    /// [`FnGen::store_slow_path_roots`] does, but keeps them pending for the
    /// operation's own runtime call: an inline double operation boxes its
    /// result on a slow path of its own (#1181).
    pub(crate) fn store_slow_path_roots_kept(&mut self) {
        for (slot, value) in self.slow_path_roots.clone() {
            self.set_frame_slot(slot, value);
        }
    }

    /// Stores the cached `gc_sp` to the global so that GC or callee functions
    /// see the current root depth. Called before every call; elided when the
    /// global already holds the cached value in this block (#483).
    pub(crate) fn flush_sp(&mut self) {
        let Some(variable) = self.gc_sp_var else {
            return;
        };
        self.slot_stores.forget();
        let sp = self.builder.use_var(variable);
        if self.global_sp_is(sp) {
            return;
        }
        let address = self.addr_gc_sp();
        self.builder.ins().store(M::trusted(), sp, address, 0);
        self.stats.borrow_mut().gc_sp_global_stores += 1;
        self.record_global_sp(sp);
    }

    /// Reloads `gc_sp` from the global into the cache after a call.
    pub(crate) fn sync_sp(&mut self) {
        let Some(variable) = self.gc_sp_var else {
            return;
        };
        self.slot_stores.forget();
        let address = self.addr_gc_sp();
        let sp = self
            .builder
            .ins()
            .load(types::I64, M::trusted(), address, 0);
        self.builder.def_var(variable, sp);
        self.record_global_sp(sp);
    }

    /// Records that the global `gc_sp` holds `sp` in the current block.
    pub(crate) fn record_global_sp(&mut self, sp: CValue) {
        self.sp_global = self.builder.current_block().map(|block| (block, sp));
    }

    /// The cached `gc_sp`, when the global is known to hold it in the
    /// current block (#511): the state an IR edge carries to its target.
    pub(crate) fn synchronized_sp(&mut self) -> Option<CValue> {
        let variable = self.gc_sp_var?;
        let (block, _) = self.sp_global?;
        if self.builder.current_block() != Some(block) {
            return None;
        }
        let sp = self.builder.use_var(variable);
        self.global_sp_is(sp).then_some(sp)
    }

    /// At the entry of the current block, whose incoming edges are all
    /// emitted and carried `sp`, seals the block and records that the global
    /// holds `sp` if the cached `gc_sp` resolves to it there (#511).
    ///
    /// GC: a reload after a call on the way defines another value, so the
    /// check rejects it and the next call flushes as before.
    pub(crate) fn inherit_synchronized_sp(&mut self, sp: CValue) {
        let (Some(variable), Some(block)) = (self.gc_sp_var, self.builder.current_block()) else {
            return;
        };
        self.builder.seal_block(block);
        self.record_global_sp(sp);
        let current = self.builder.use_var(variable);
        if !self.global_sp_is(current) {
            self.sp_global = None;
        }
    }

    /// Whether the global `gc_sp` is known to hold `sp` in the current block.
    /// Values are compared through their aliases: sealing a join whose
    /// incoming edges carry one value aliases its block parameter to it.
    fn global_sp_is(&self, sp: CValue) -> bool {
        let Some((block, held)) = self.sp_global else {
            return false;
        };
        let dfg = &self.builder.func.dfg;
        self.builder.current_block() == Some(block)
            && dfg.resolve_aliases(held) == dfg.resolve_aliases(sp)
    }

    /// `sp + delta`, folded into the constant of `sp` when an `iadd` of an
    /// `iconst` defines it, so a push followed by its pop yields `sp` itself.
    pub(crate) fn offset_sp(&mut self, sp: CValue, delta: i64) -> CValue {
        let (variable, constant) = self.constant_offset(sp);
        match constant.checked_add(delta) {
            Some(0) => variable,
            Some(total) => self.builder.ins().iadd_imm_s(variable, total),
            None => self.builder.ins().iadd_imm_s(sp, delta),
        }
    }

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
