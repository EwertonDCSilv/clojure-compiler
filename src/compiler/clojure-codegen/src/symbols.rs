//! Lowering of keyword/symbol constants and the symbol primitives (issue #214).
//!
//! Keyword and symbol literals are built once, on their first evaluation, from
//! their static `ns/name` bytes by `cljn_kw`/`cljn_sym`, and kept in a
//! `cljn_const_cache` slot shared by every literal of the same kind and text
//! (#472). Later evaluations load the slot without allocating; when the cache is
//! full the literal is built at each evaluation. `symbol?`, `symbol`, `name` and
//! `namespace` are direct runtime calls; `symbol` selects the one- or two-argument
//! runtime entry by arity. String literals are built from their static bytes by
//! `cljn_str_from` at each evaluation. ABI: see the symbol fields of
//! [`crate::runtime_abi::Runtime`].

use crate::constants::NamedKind;
use crate::diagnostics::single_d;
use crate::{CValue, FnGen};
use clojure_analyzer::{Ast, Prim};
use clojure_diagnostics::Diagnostic;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{types, InstBuilder, MemFlagsData as M};
use cranelift_module::{FuncId, Module};

impl FnGen<'_> {
    /// Builds the string `text`, one of the texts [`crate::constants::program_strings`]
    /// emitted as object data, with `cljn_str_from`. The result is not rooted:
    /// the caller roots it or passes it straight to a runtime call that does.
    pub(crate) fn str_literal(&mut self, text: &str) -> CValue {
        let (bytes, len_v) = self.str_bytes(text);
        self.call2(self.rt.str_from, bytes, len_v)
    }

    /// The address and byte length of the object data holding `text`, one of
    /// the texts [`crate::constants::program_strings`] emitted. Emits no call.
    pub(crate) fn str_bytes(&mut self, text: &str) -> (CValue, CValue) {
        // INVARIANT: program_strings collected every text a method lowers.
        let (data_id, len) = self.str_data[text];
        let gv = self.module.declare_data_in_func(data_id, self.builder.func);
        let bytes = self.builder.ins().symbol_value(self.ptr, gv);
        let len_v = self.builder.ins().iconst(types::I64, len as i64);
        (bytes, len_v)
    }

    /// Loads the keyword or symbol literal `name`, pushing it as a temporary root
    /// to keep the stack accounting of every other value-producing form.
    pub(crate) fn gen_named_constant(&mut self, name: &str, kind: NamedKind) -> CValue {
        let value = self.named_value(name, kind);
        self.gc_push_val(value);
        value
    }

    /// Loads the cached keyword or symbol `name`, building and registering it on
    /// the first evaluation (#472). Does not push the result.
    ///
    /// GC: a registered value is a permanent root of `cljn_const_cache`; only
    /// the first evaluation allocates.
    pub(crate) fn named_value(&mut self, name: &str, kind: NamedKind) -> CValue {
        let Some(id) = self.next_const.named(kind, name) else {
            return self.build_named(name, kind);
        };
        self.cached_constant(id, |gen| gen.build_named(name, kind))
    }

    /// Loads constant-cache slot `id`, or builds its value with `build`,
    /// registers it in the slot and returns it when the slot is still empty.
    /// Does not push the result.
    ///
    /// GC: `cljn_const_register` makes the built value a permanent root, so it
    /// needs no temporary root after the merge.
    pub(crate) fn cached_constant(
        &mut self,
        id: u32,
        build: impl FnOnce(&mut Self) -> CValue,
    ) -> CValue {
        let cache = self
            .module
            .declare_data_in_func(self.rt.const_cache_data, self.builder.func);
        let base = self.builder.ins().symbol_value(self.ptr, cache);
        let slot = self.builder.ins().iadd_imm_s(base, i64::from(id) * 8);
        let cached = self.builder.ins().load(types::I64, M::trusted(), slot, 0);
        let build_block = self.builder.create_block();
        let merge = self.builder.create_block();
        self.builder.append_block_param(merge, types::I64);
        let present = self.builder.ins().icmp_imm_s(IntCC::NotEqual, cached, 0);
        self.builder
            .ins()
            .brif(present, merge, &[cached.into()], build_block, &[]);
        self.builder.switch_to_block(build_block);
        self.builder.seal_block(build_block);
        let built = build(self);
        let id_value = self.builder.ins().iconst(types::I64, i64::from(id));
        self.call_void(self.rt.const_register, &[id_value, built]);
        self.builder.ins().jump(merge, &[built.into()]);
        self.builder.switch_to_block(merge);
        self.builder.seal_block(merge);
        self.builder.block_params(merge)[0]
    }

    /// Builds a new keyword or symbol from the static bytes registered for `name`.
    fn build_named(&mut self, name: &str, kind: NamedKind) -> CValue {
        let constructor: FuncId = match kind {
            NamedKind::Keyword => self.rt.kw,
            NamedKind::Symbol => self.rt.sym,
        };
        let (data_id, len) = self.str_data[name];
        let global = self.module.declare_data_in_func(data_id, self.builder.func);
        let bytes = self.builder.ins().symbol_value(self.ptr, global);
        let len = self.builder.ins().iconst(types::I64, len as i64);
        self.call2(constructor, bytes, len)
    }

    /// Lowers `symbol?`, `symbol`, `keyword`, `name` and `namespace` to their runtime
    /// entries.
    ///
    /// # Errors
    ///
    /// Propagates operand lowering failures. Arity was validated by the analyzer;
    /// a non-symbol primitive is an internal error (E0120).
    pub(crate) fn gen_symbol_prim(
        &mut self,
        prim: Prim,
        args: &[Ast],
    ) -> Result<CValue, Diagnostic> {
        match prim {
            Prim::SymbolP => self.una(self.rt.symbolp, args),
            Prim::Symbol if args.len() == 2 => self.bin(self.rt.symbol2, args),
            Prim::Symbol => self.una(self.rt.symbol, args),
            Prim::Keyword if args.len() == 2 => self.bin(self.rt.keyword2, args),
            Prim::Keyword => self.una(self.rt.keyword, args),
            Prim::Name => self.una(self.rt.name, args),
            Prim::Namespace => self.una(self.rt.namespace, args),
            other => Err(single_d(format!(
                "primitiva {other:?} não é de símbolo (bug do compilador)"
            ))),
        }
    }
}
