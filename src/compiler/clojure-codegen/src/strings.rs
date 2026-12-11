//! Lowering of the internal string operations behind `clojure.string` (issue #230).
//!
//! Each [`StringOp`] is a direct call into `runtime/95_strings.c`; arities were
//! validated by the analyzer. ABI: see the `str_*` fields of
//! [`crate::runtime_abi::Runtime`].

use crate::{CValue, FnGen};
use clojure_analyzer::{Ast, StringOp};
use clojure_diagnostics::Diagnostic;

impl FnGen<'_> {
    /// Lowers one internal string operation to its runtime entry.
    ///
    /// # Errors
    ///
    /// Propagates operand lowering failures.
    pub(crate) fn gen_string_prim(
        &mut self,
        op: StringOp,
        args: &[Ast],
    ) -> Result<CValue, Diagnostic> {
        match op {
            StringOp::IndexOf => self.tern(self.rt.str_index_of, args),
            StringOp::StartsWith => self.bin(self.rt.str_starts_with, args),
            StringOp::EndsWith => self.bin(self.rt.str_ends_with, args),
            StringOp::Replace => self.tern(self.rt.str_replace, args),
            StringOp::Upper => self.una(self.rt.str_upper, args),
            StringOp::Lower => self.una(self.rt.str_lower, args),
            StringOp::Trim => self.bin(self.rt.str_trim, args),
            StringOp::Sub => self.tern(self.rt.str_sub, args),
            StringOp::Capitalize => self.una(self.rt.str_capitalize, args),
            StringOp::FormatFloat => self.tern(self.rt.str_float_text, args),
        }
    }
}
