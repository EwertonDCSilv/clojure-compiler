//! Per-function references to module symbols (#509).
//!
//! A Cranelift function names an external function through a `FuncRef` and a
//! data object through a symbol `GlobalValue`, both declared in its preamble.
//! `cranelift_module` declares a new one on every `declare_*_in_func`, so a
//! function that called `cljn_add` three times carried three declarations of
//! it, and one `gc_sp` global per root push or call. [`SymbolRefs`] keeps the
//! reference of each symbol the first time a function uses it and returns it
//! afterwards.
//!
//! INVARIANT: a `SymbolRefs` belongs to one [`FnGen`], so it is empty at the
//! start of every function and a reference never crosses functions. It caches
//! declarations only: the address of a data object is materialized with
//! `symbol_value` at each use, so no SSA value is reused outside the block
//! that defines it, and the contents of a mutable global such as `gc_sp` are
//! loaded at each use.
//!
//! The runtime functions are declared with `Linkage::Import`, which
//! `cranelift_module` makes non-colocated: under `is_pic` a call loads the
//! address from the GOT, which the linker relaxes to `lea`, and calls through
//! a register. [`FnGen::func_ref`] marks them colocated (#482), so a call is a
//! direct `call rel32` with an `R_X86_64_PLT32` relocation.
//!
//! ABI: this requires every called import to be linked into the executable,
//! as the C runtime is: [`crate::runtime_modules`] links its objects
//! statically into the program, and there is no shared-library output. A
//! branch relocation would still reach a function of a shared library
//! through a PLT entry; addressing such a function with `func_addr` would not.

use crate::FnGen;
use cranelift_codegen::ir::{FuncRef, GlobalValue};
use cranelift_module::{DataId, FuncId, Linkage, Module};
use std::collections::HashMap;

/// The references of one generated function to the module's symbols.
#[derive(Debug, Default)]
pub(crate) struct SymbolRefs {
    /// The `FuncRef` of each called or addressed function.
    functions: HashMap<FuncId, FuncRef>,
    /// The symbol `GlobalValue` of each addressed data object.
    data: HashMap<DataId, GlobalValue>,
}

impl FnGen<'_> {
    /// The reference of this function to function `id`, declared on first use.
    /// An imported (runtime) function is colocated, so calls to it are direct.
    pub(crate) fn func_ref(&mut self, id: FuncId) -> FuncRef {
        if let Some(reference) = self.refs.functions.get(&id) {
            return *reference;
        }
        let reference = self.module.declare_func_in_func(id, self.builder.func);
        if self.module.declarations().get_function_decl(id).linkage == Linkage::Import {
            self.builder.func.dfg.ext_funcs[reference].colocated = true;
        }
        self.refs.functions.insert(id, reference);
        reference
    }

    /// The symbol global value of data object `id` in this function, declared
    /// on first use.
    pub(crate) fn data_ref(&mut self, id: DataId) -> GlobalValue {
        if let Some(global) = self.refs.data.get(&id) {
            return *global;
        }
        let global = self.module.declare_data_in_func(id, self.builder.func);
        self.refs.data.insert(id, global);
        global
    }
}

#[cfg(test)]
#[path = "../tests/unit/symbol_refs/mod.rs"]
mod tests;
