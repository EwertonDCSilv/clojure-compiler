//! Native stack check in the prologue of generated function entries (#1100).
//!
//! Every generic and raw-fixnum entry compares the machine stack pointer with
//! the runtime limit `cljn_stack_limit` before it opens its shadow-stack
//! frame. Below the limit, a cold block calls `cljn_throw_stack_overflow`,
//! which throws a catchable `java.lang.StackOverflowError` through the normal
//! `cljn_throw` path. A limit of 0 disables the check, since no stack pointer
//! is below it.
//!
//! ABI: `cljn_stack_limit` and `cljn_throw_stack_overflow` are defined in
//! runtime/102_stack_guard.c and declared in [`crate::runtime_abi`].
//! GC: the check runs before the cached `gc_sp` is loaded and before any root
//! is pushed, so the throw needs no flush and leaves no partial frame.

use crate::{CValue, FnGen};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{types, InstBuilder, MemFlagsData as M};
use cranelift_module::Module;

impl FnGen<'_> {
    /// Opens the entry block of a generated function entry, followed by the
    /// stack check, and returns the function parameters.
    ///
    /// The builder is left in the block after the check, where the entry
    /// continues.
    pub(crate) fn begin_checked_entry(&mut self) -> Vec<CValue> {
        let entry = self.builder.create_block();
        self.builder.append_block_params_for_function_params(entry);
        self.builder.switch_to_block(entry);
        self.builder.seal_block(entry);
        let parameters = self.builder.block_params(entry).to_vec();
        self.emit_stack_check();
        parameters
    }

    /// Emits the stack-limit check at the current position of the entry block.
    ///
    /// INVARIANT: called before the first use of the cached `gc_sp`, so the
    /// fall-through block, which the rest of the entry continues in, dominates
    /// every later definition and flush of it.
    fn emit_stack_check(&mut self) {
        let sp = self.builder.ins().get_stack_pointer(self.ptr);
        let data = self
            .module
            .declare_data_in_func(self.rt.stack_limit_data, self.builder.func);
        let address = self.builder.ins().symbol_value(self.ptr, data);
        let limit = self
            .builder
            .ins()
            .load(types::I64, M::trusted(), address, 0);
        let overflow = self.builder.ins().icmp(IntCC::UnsignedLessThan, sp, limit);
        let cold = self.builder.create_block();
        let fits = self.builder.create_block();
        self.builder.set_cold_block(cold);
        self.builder.ins().brif(overflow, cold, &[], fits, &[]);

        self.builder.switch_to_block(cold);
        self.builder.seal_block(cold);
        // INVARIANT: cljn_throw_stack_overflow throws or exits; it never returns.
        let throw = self
            .module
            .declare_func_in_func(self.rt.throw_stack_overflow, self.builder.func);
        self.builder.ins().call(throw, &[]);
        self.builder.ins().jump(fits, &[]);

        self.builder.switch_to_block(fits);
        self.builder.seal_block(fits);
    }
}
