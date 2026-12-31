//! Resolution of the callee of a call of a value (#1180).
//!
//! A call of a value, such as the step function `f` inside `reduce`, used to
//! make two runtime calls before the indirect call: `cljn_as_fn`, which
//! returns a function object for any callable, and `cljn_fn_code`, which reads
//! its entry address. [`FnGen::callable_function`] keeps `cljn_as_fn` only
//! for a callee that is not already a `T_FN` (a keyword, a collection, a var,
//! a reified `IFn`, or a value that throws "não é função"), and
//! [`FnGen::function_code`] reads `Fn.code` inline.
//!
//! INVARIANT: `cljn_as_fn` returns a `T_FN` callee unchanged, and every value
//! it returns is a `Fn`, so the entry address is always at `Fn.code`.
//! GC: the fast path reads two words and allocates nothing. The caller roots
//! the callee and the arguments before the call, as before; `cljn_as_fn`,
//! which may allocate a wrapper, runs only on the slow path.
//! ABI: `FN_CODE` is `offsetof(Fn, code)`, checked in runtime/00_types.c.

use crate::constants::{FN_CODE, T_FN};
use crate::{CValue, FnGen};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::MemFlagsData as M;
use cranelift_codegen::ir::{types, InstBuilder};

impl FnGen<'_> {
    /// The function object to call for the tagged, rooted callee `value`:
    /// `value` itself when it is a `T_FN`, else the result of `cljn_as_fn`,
    /// which wraps any other callable and throws for a value that is not one.
    pub(crate) fn callable_function(&mut self, value: CValue) -> CValue {
        let header = self.builder.create_block();
        let general = self.builder.create_block();
        let merge = self.builder.create_block();
        self.builder.append_block_param(merge, types::I64);
        let pointer = self.is_heap_pointer(value);
        self.builder.ins().brif(pointer, header, &[], general, &[]);

        self.builder.switch_to_block(header);
        self.builder.seal_block(header);
        let ty = self
            .builder
            .ins()
            .uload8(types::I64, M::trusted(), value, 0);
        let is_fn = self.builder.ins().icmp_imm_s(IntCC::Equal, ty, T_FN);
        self.builder
            .ins()
            .brif(is_fn, merge, &[value.into()], general, &[]);

        self.builder.switch_to_block(general);
        self.builder.seal_block(general);
        let function = self.call1(self.rt.as_fn, value);
        self.builder.ins().jump(merge, &[function.into()]);

        self.builder.switch_to_block(merge);
        self.builder.seal_block(merge);
        self.builder.block_params(merge)[0]
    }

    /// The generic entry address of the function object `function`, read
    /// from `Fn.code`; `function` is a result of
    /// [`FnGen::callable_function`].
    pub(crate) fn function_code(&mut self, function: CValue) -> CValue {
        self.builder
            .ins()
            .load(types::I64, M::trusted(), function, FN_CODE)
    }
}

#[cfg(test)]
#[path = "../tests/unit/callables/mod.rs"]
mod tests;
