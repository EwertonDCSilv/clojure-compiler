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
//!
//! A leaf entry drops its check (#1117): [`FnGen::finalize_entry`] removes it
//! when every call the entry makes goes to a runtime function that
//! [`crate::runtime_abi::Runtime::cannot_recurse`] names. Such a frame is
//! bounded and calls no generated code that could call it back, so it is in
//! no cycle of unchecked frames: every unbounded recursion still passes a
//! checked entry in each round, and the leaf's own frame and the runtime's C
//! frames fit in the reserve kept below the limit.

use crate::{CValue, FnGen};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{
    types, Block, ExternalName, Function, Inst, InstBuilder, InstructionData, MemFlagsData as M,
};
use cranelift_module::{FuncId, Module};

/// The namespace of function names in `ExternalName::User`, as
/// `cranelift_module` assigns it.
const FUNCTION_NAMESPACE: u32 = 0;

/// The instructions of an emitted stack check, removed from a leaf entry.
pub(crate) struct StackCheck {
    /// The stack pointer, limit address, limit load and comparison.
    computations: [Inst; 4],
    /// The branch to the cold block that throws.
    branch: Inst,
    /// The block the entry continues in.
    fits: Block,
}

/// The function a direct call of `func` calls, or `None` for an indirect
/// call or a callee that is not a module function.
fn direct_callee(func: &Function, inst: Inst) -> Option<FuncId> {
    let InstructionData::Call { func_ref, .. } = func.dfg.insts[inst] else {
        return None;
    };
    let ExternalName::User(reference) = func.dfg.ext_funcs[func_ref].name else {
        return None;
    };
    let name = &func.params.user_named_funcs()[reference];
    (name.namespace == FUNCTION_NAMESPACE).then(|| FuncId::from_u32(name.index))
}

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
        let data = self.data_ref(self.rt.stack_limit_data);
        let address = self.builder.ins().symbol_value(self.ptr, data);
        let limit = self
            .builder
            .ins()
            .load(types::I64, M::trusted(), address, 0);
        let overflow = self.builder.ins().icmp(IntCC::UnsignedLessThan, sp, limit);
        let cold = self.builder.create_block();
        let fits = self.builder.create_block();
        self.builder.set_cold_block(cold);
        let branch = self.builder.ins().brif(overflow, cold, &[], fits, &[]);
        let dfg = &self.builder.func.dfg;
        let computations = [sp, address, limit, overflow].map(|value| {
            dfg.value_def(value)
                .inst()
                .expect("a stack check value is an instruction result")
        });
        self.stack_check = Some(StackCheck {
            computations,
            branch,
            fits,
        });

        self.builder.switch_to_block(cold);
        self.builder.seal_block(cold);
        // INVARIANT: cljn_throw_stack_overflow throws or exits; it never returns.
        let throw = self.func_ref(self.rt.throw_stack_overflow);
        self.builder.ins().call(throw, &[]);
        self.builder.ins().jump(fits, &[]);

        self.builder.switch_to_block(fits);
        self.builder.seal_block(fits);
    }

    /// Finishes a generated entry: drops its stack check when it is a leaf
    /// (#1117), then finalizes the function.
    pub(crate) fn finalize_entry(mut self) {
        if let Some(check) = self.stack_check.take() {
            if self.is_leaf() {
                let func = &mut *self.builder.func;
                func.replace(check.branch).jump(check.fits, &[]);
                for inst in check.computations {
                    func.layout.remove_inst(inst);
                }
            }
        }
        self.builder.finalize(self.module.target_config());
    }

    /// Whether every call of the function goes to a runtime function that
    /// cannot call generated code back. The cold block of the check itself
    /// calls `cljn_throw_stack_overflow`, which qualifies.
    fn is_leaf(&self) -> bool {
        let func = &*self.builder.func;
        func.layout.blocks().all(|block| {
            func.layout.block_insts(block).all(|inst| {
                !func.dfg.insts[inst].opcode().is_call()
                    || direct_callee(func, inst).is_some_and(|id| self.rt.cannot_recurse(id))
            })
        })
    }
}

#[cfg(test)]
#[path = "../tests/unit/stack_guard/mod.rs"]
mod tests;
