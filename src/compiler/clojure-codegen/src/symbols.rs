//! Lowering of keyword/symbol constants and the symbol primitives (issue #214).
//!
//! Keyword and symbol literals are built at each evaluation from their static
//! `ns/name` bytes by `cljn_kw`/`cljn_sym`. `symbol?`, `symbol`, `name` and
//! `namespace` are direct runtime calls; `symbol` selects the one- or two-argument
//! runtime entry by arity. ABI: see the symbol fields of [`crate::runtime_abi::Runtime`].

use crate::diagnostics::single_d;
use crate::{CValue, FnGen};
use clojure_analyzer::{Ast, Prim};
use clojure_diagnostics::Diagnostic;
use cranelift_codegen::ir::{types, InstBuilder};
use cranelift_module::{FuncId, Module};

impl FnGen<'_> {
    /// Builds a keyword or symbol from the static bytes registered for `name`.
    ///
    /// GC: the new object is pushed as a temporary root before it is returned.
    pub(crate) fn gen_named_constant(&mut self, name: &str, constructor: FuncId) -> CValue {
        let (data_id, len) = self.str_data[name];
        let global = self.module.declare_data_in_func(data_id, self.builder.func);
        let bytes = self.builder.ins().symbol_value(self.ptr, global);
        let len = self.builder.ins().iconst(types::I64, len as i64);
        let value = self.call2(constructor, bytes, len);
        self.gc_push_val(value);
        value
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
