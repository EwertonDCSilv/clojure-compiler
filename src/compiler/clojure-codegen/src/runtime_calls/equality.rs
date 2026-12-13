//! Lowering of binary `=` (#652).
//!
//! When one operand is a fixnum literal, the result is decided inline without a
//! runtime call: only the same fixnum or, inside the Byte range, the Byte of the
//! same value is equal to it (see [`fixnum_literal_equals`]). This covers the
//! body of `zero?`, `(= n 0)`. Two other operands compare inline when both are
//! fixnums and otherwise call `cljn_eq`, the complete structural equality.
//!
//! INVARIANT: two tagged fixnums are equal exactly when their tagged words are
//! equal, and a Byte is never a fixnum (`BYTE_TAG` is even).
//! GC: operands stay rooted by [`FnGen::operand`] until the result is computed;
//! the inline paths do not allocate. Structural equality may realize lazy seqs.
//! Evaluation order is unchanged: the left operand is evaluated first.

use crate::constants::{fixnum_literal_equals, FixnumLiteralEquals, FALSEV, TRUEV};
use crate::{CValue, FnGen};
use clojure_analyzer::Ast;
use clojure_diagnostics::Diagnostic;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::InstBuilder;

impl FnGen<'_> {
    /// Lowers a binary `(= a b)` call.
    ///
    /// # Errors
    ///
    /// Propagates operand lowering failures.
    pub(crate) fn gen_equality(&mut self, args: &[Ast]) -> Result<CValue, Diagnostic> {
        match (literal_equals(&args[0]), literal_equals(&args[1])) {
            (Some(_), Some(_)) | (None, None) => {
                self.fix_cmp2(args, IntCC::Equal, self.rt.eq, true)
            }
            (Some(equals), None) => self.equal_to_fixnum_literal(&args[1], equals),
            (None, Some(equals)) => self.equal_to_fixnum_literal(&args[0], equals),
        }
    }

    /// Compares `other` with the immediates equal to a fixnum literal. The
    /// literal itself has no effect, so evaluating only `other` keeps the
    /// observable evaluation order.
    fn equal_to_fixnum_literal(
        &mut self,
        other: &Ast,
        equals: FixnumLiteralEquals,
    ) -> Result<CValue, Diagnostic> {
        let (value, pushed) = self.operand(other)?;
        let mut equal = self
            .builder
            .ins()
            .icmp_imm_s(IntCC::Equal, value, equals.fixnum);
        if let Some(byte) = equals.byte {
            let equal_byte = self.builder.ins().icmp_imm_s(IntCC::Equal, value, byte);
            equal = self.builder.ins().bor(equal, equal_byte);
        }
        let truev = self.konst(TRUEV);
        let falsev = self.konst(FALSEV);
        let result = self.builder.ins().select(equal, truev, falsev);
        self.gc_popn(pushed as usize);
        Ok(result)
    }
}

/// The immediates equal to `ast` when it is a fixnum literal.
fn literal_equals(ast: &Ast) -> Option<FixnumLiteralEquals> {
    match ast {
        Ast::Int(n) => fixnum_literal_equals(*n),
        _ => None,
    }
}
