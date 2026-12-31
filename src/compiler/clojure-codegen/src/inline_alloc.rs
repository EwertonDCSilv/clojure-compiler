//! Inline allocation of cons cells and boxed doubles in generated code (#1172).
//!
//! `cljn_cons` allocated every cell through a runtime call that read the
//! collector switches, checked the budget, popped the free list, set the
//! allocation bit, and wrote the header. The fast path here does the same
//! work inline on the allocator state that the runtime exports,
//! `cljn_alloc_state`:
//!
//! 1. it checks both budgets;
//! 2. it pops the free list of the cell's size class;
//! 3. it sets the cell's allocation bit in its slab;
//! 4. it writes the header and both fields, and charges the counters.
//!
//! A boxed double, which a float literal builds at every evaluation, takes
//! the same path with `cljn_float_from_bits` as its slow path.
//!
//! The runtime call stays as the slow path, in a cold block. It runs for a
//! cons tail that the runtime first turns into a seq (anything but an
//! immediate or a cons), for a spent budget, and for an empty free list,
//! where the runtime bumps a slab. Under `CLJN_GC_STRESS` the budget is zero,
//! so every allocation takes the slow path and collects there.
//!
//! GC: the fast path is no safepoint. It allocates without collecting, so it
//! needs no root beyond those the caller keeps for the call it replaces. The
//! new object is young and unmarked, so its fields are stored without the
//! write barrier, as `GC_INIT` does in `cljn_cons`.
//!
//! ABI: the layouts of `CljnAllocState`, `Obj`, `Cons` and `Float` in
//! runtime/00_types.c, and of `HeapSlab` and `HeapBitBlock` in
//! runtime/11_gc_heap.c, which assert the offsets these constants mirror.

use crate::{CValue, FnGen};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{types, Block, InstBuilder, MemFlagsData as M};

/// Byte offsets in `CljnAllocState`: the counters, the budget, the free lists.
const ALLOC_OBJECTS: i32 = 0;
const ALLOC_BYTES: i32 = 8;
const BUDGET_OBJECTS: i32 = 16;
const BUDGET_BYTES: i32 = 24;
const FREELIST: i32 = 32;
/// Byte offset of `Obj.next_all`, the free-list link of a free slot.
const OBJ_NEXT: i32 = 8;
/// Byte offset of the first field after the 16-byte `Obj` header.
const FIELD_0: i32 = 16;
/// `HEAP_SLAB_BYTES`: a slab's size and alignment.
const SLAB_BYTES: i64 = 1 << 20;

/// The size class and type tag of an object that generated code allocates
/// inline. ABI: `T_*` tags in runtime/00_types.c; the class is the object's
/// size rounded up to the 16-byte granule, divided by 16.
#[derive(Clone, Copy)]
struct Shape {
    class: i64,
    ty: i64,
}

impl Shape {
    /// The header word of a new object: its type, mark 0, its size class and
    /// hash 0 (`Obj` is `type`, `mark`, `szc`, `hash`).
    fn header(self) -> i64 {
        self.ty | (self.class << 16)
    }
    /// The byte offset of its class's free list in `CljnAllocState`.
    fn freelist(self) -> i32 {
        FREELIST + 8 * self.class as i32
    }
}

/// `Cons` (32 bytes, `T_CONS` = 2): head at 16, tail at 24.
const CONS: Shape = Shape { class: 2, ty: 2 };
/// `Float` (24 bytes, `T_FLOAT` = 23): the double's bits at 16.
const FLOAT: Shape = Shape { class: 2, ty: 23 };

impl FnGen<'_> {
    /// The cons cell of the tagged `head` and `tail`, allocated inline, with
    /// the call of `cljn_cons` as the slow path, which a tail that the
    /// runtime turns into a seq takes. Counts one inline allocation.
    ///
    /// GC: the caller keeps `head` and `tail` rooted as for the call of
    /// `cljn_cons`; only the slow path can collect.
    pub(crate) fn cons_values(&mut self, head: CValue, tail: CValue) -> CValue {
        let (slow, merge) = self.inline_alloc_blocks();
        let tail_cons = self.builder.create_block();
        let allocate = self.builder.create_block();
        let immediate = self.immediate_or_null(tail);
        self.builder
            .ins()
            .brif(immediate, allocate, &[], tail_cons, &[]);
        self.builder.switch_to_block(tail_cons);
        self.builder.seal_block(tail_cons);
        let ty = self.builder.ins().uload8(types::I64, M::trusted(), tail, 0);
        let is_cons = self.builder.ins().icmp_imm_s(IntCC::Equal, ty, CONS.ty);
        self.builder.ins().brif(is_cons, allocate, &[], slow, &[]);
        self.builder.switch_to_block(allocate);
        self.builder.seal_block(allocate);
        self.allocate_small(CONS, &[head, tail], slow, merge);
        self.builder.switch_to_block(slow);
        self.builder.seal_block(slow);
        let general = self.call2(self.rt.cons, head, tail);
        self.finish_inline_alloc(general, merge)
    }

    /// The boxed double of the raw IEEE-754 `bits`, allocated inline, with
    /// the call of `cljn_float_from_bits` as the slow path. Counts one inline
    /// allocation. GC: only the slow path can collect.
    pub(crate) fn float_box_values(&mut self, bits: CValue) -> CValue {
        let (slow, merge) = self.inline_alloc_blocks();
        self.allocate_small(FLOAT, &[bits], slow, merge);
        self.builder.switch_to_block(slow);
        self.builder.seal_block(slow);
        // GC: the IR backend's pending slow-path roots, which a double
        // operation's result box must keep (#1181); none on the direct path.
        self.store_slow_path_roots_kept();
        let general = self.call1(self.rt.float_from_bits, bits);
        self.finish_inline_alloc(general, merge)
    }

    /// The cold slow-path block and the merge block, with the object as its
    /// parameter, of one inline allocation, which it counts.
    fn inline_alloc_blocks(&mut self) -> (Block, Block) {
        self.stats.borrow_mut().inline_allocations += 1;
        let slow = self.builder.create_block();
        let merge = self.builder.create_block();
        self.builder.append_block_param(merge, types::I64);
        self.builder.set_cold_block(slow);
        (slow, merge)
    }

    /// Ends the slow path with its object `general`, then continues in
    /// `merge`; returns the allocated object.
    fn finish_inline_alloc(&mut self, general: CValue, merge: Block) -> CValue {
        self.builder.ins().jump(merge, &[general.into()]);
        self.builder.switch_to_block(merge);
        self.builder.seal_block(merge);
        self.builder.block_params(merge)[0]
    }

    /// From the current block: checks the budget and pops a free slot of
    /// `shape`'s class, branching to `slow` when either fails, then claims
    /// the slot, stores the words `fields` from offset 16 and jumps to
    /// `merge` with it. The current block must be sealed by the caller.
    fn allocate_small(&mut self, shape: Shape, fields: &[CValue], slow: Block, merge: Block) {
        let pop = self.builder.create_block();
        let fill = self.builder.create_block();
        let (state, objects, bytes) = self.budget_left(pop, slow);
        self.builder.switch_to_block(pop);
        self.builder.seal_block(pop);
        let cell = self.load_at(state, shape.freelist());
        self.builder.ins().brif(cell, fill, &[], slow, &[]);
        self.builder.switch_to_block(fill);
        self.builder.seal_block(fill);
        self.claim_cell(shape, state, cell, (objects, bytes));
        for (index, field) in fields.iter().enumerate() {
            let offset = FIELD_0 + 8 * index as i32;
            self.builder.ins().store(M::trusted(), *field, cell, offset);
        }
        self.builder.ins().jump(merge, &[cell.into()]);
    }

    /// An `i8` that is nonzero when `value` is an immediate or the null
    /// Value, neither of which `cljn_cons` turns into a seq. ABI: `IS_PTR`.
    fn immediate_or_null(&mut self, value: CValue) -> CValue {
        let low3 = self.builder.ins().band_imm_s(value, 7);
        let immediate = self.builder.ins().icmp_imm_s(IntCC::NotEqual, low3, 0);
        let null = self.builder.ins().icmp_imm_s(IntCC::Equal, value, 0);
        self.builder.ins().bor(immediate, null)
    }

    /// Loads both counters and budgets of `cljn_alloc_state` and branches to
    /// `slow` when either budget is spent, else to `left`. Returns the state's
    /// address and the two counters, which the fill charges.
    fn budget_left(&mut self, left: Block, slow: Block) -> (CValue, CValue, CValue) {
        let global = self.data_ref(self.rt.alloc_state_data);
        let state = self.builder.ins().symbol_value(self.ptr, global);
        let objects = self.load_at(state, ALLOC_OBJECTS);
        let bytes = self.load_at(state, ALLOC_BYTES);
        let objects_budget = self.load_at(state, BUDGET_OBJECTS);
        let bytes_budget = self.load_at(state, BUDGET_BYTES);
        let cmp = IntCC::UnsignedGreaterThanOrEqual;
        let objects_spent = self.builder.ins().icmp(cmp, objects, objects_budget);
        let bytes_spent = self.builder.ins().icmp(cmp, bytes, bytes_budget);
        let spent = self.builder.ins().bor(objects_spent, bytes_spent);
        self.builder.ins().brif(spent, slow, &[], left, &[]);
        (state, objects, bytes)
    }

    /// Takes free slot `cell` of `shape`'s class: unlinks it from the free
    /// list, sets its allocation bit, writes its header, and charges one
    /// object and its class's bytes to `counters` (objects, bytes) of `state`.
    fn claim_cell(
        &mut self,
        shape: Shape,
        state: CValue,
        cell: CValue,
        counters: (CValue, CValue),
    ) {
        let next = self.load_at(cell, OBJ_NEXT);
        self.builder
            .ins()
            .store(M::trusted(), next, state, shape.freelist());
        self.set_allocation_bit(cell);
        let header = self.builder.ins().iconst(types::I64, shape.header());
        self.builder.ins().store(M::trusted(), header, cell, 0);
        let objects = self.builder.ins().iadd_imm_s(counters.0, 1);
        let bytes = self.builder.ins().iadd_imm_s(counters.1, 16 * shape.class);
        self.builder
            .ins()
            .store(M::trusted(), objects, state, ALLOC_OBJECTS);
        self.builder
            .ins()
            .store(M::trusted(), bytes, state, ALLOC_BYTES);
    }

    /// Sets the allocation bit of small object `cell` in its slab: granule
    /// `g = offset / 16` has bit `g % 64` of allocation word `w = g / 64`,
    /// which lies in bit block `w / 256` (4096 bytes each, at the slab's
    /// start) at word `w % 256`. ABI: `heap_alloc_word` in 11_gc_heap.c.
    fn set_allocation_bit(&mut self, cell: CValue) {
        let offset = self.builder.ins().band_imm_s(cell, SLAB_BYTES - 1);
        let slab = self.builder.ins().isub(cell, offset);
        let block = self.builder.ins().ushr_imm_s(offset, 18);
        let block_bytes = self.builder.ins().ishl_imm_s(block, 12);
        let word = self.builder.ins().ushr_imm_s(offset, 7);
        let word_bytes = self.builder.ins().band_imm_s(word, 0x7f8);
        let base = self.builder.ins().iadd(slab, block_bytes);
        let address = self.builder.ins().iadd(base, word_bytes);
        let granule = self.builder.ins().ushr_imm_s(offset, 4);
        let one = self.builder.ins().iconst(types::I64, 1);
        // INVARIANT: `ishl` takes its amount modulo 64, the granule's bit.
        let bit = self.builder.ins().ishl(one, granule);
        let bits = self.load_at(address, 0);
        let set = self.builder.ins().bor(bits, bit);
        self.builder.ins().store(M::trusted(), set, address, 0);
    }

    /// The 64-bit word at `base + offset`.
    fn load_at(&mut self, base: CValue, offset: i32) -> CValue {
        self.builder
            .ins()
            .load(types::I64, M::trusted(), base, offset)
    }
}
