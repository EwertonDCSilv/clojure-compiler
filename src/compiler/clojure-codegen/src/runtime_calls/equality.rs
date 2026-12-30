//! Lowering of binary `=` (#652).
//!
//! When one operand is a fixnum literal, the immediates equal to it are decided
//! inline: the same fixnum or, inside the Byte range, the Byte of the same value
//! (see [`fixnum_literal_equals`]). Any other immediate is unequal. A heap
//! operand calls `cljn_eq`, because a `clojure.lang.BigInt` of the same value is
//! equal to the literal (ADR-0027 §4). Numeric `zero?` also handles immediate
//! zero inline, with a boxed-number fallback. A literal equality used as an
//! `if` condition branches on its untagged predicate. Other operands compare
//! inline when both are fixnums and otherwise call `cljn_eq`.
//!
//! INVARIANT: two tagged fixnums are equal exactly when their tagged words are
//! equal, and a Byte is never a fixnum (`BYTE_TAG` is even).
//! GC: operands stay rooted by [`FnGen::operand`] until the result is computed;
//! the inline paths do not allocate. Structural equality may realize lazy seqs.
//! Evaluation order is unchanged: the left operand is evaluated first.

use crate::constants::{fixnum_literal_equals, FixnumLiteralEquals, FALSEV, TRUEV};
use crate::{CValue, FnGen};
use clojure_analyzer::{Ast, Callee, Prim};
use clojure_diagnostics::Diagnostic;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{types, InstBuilder};

impl FnGen<'_> {
    /// Lowers a binary `(= a b)` call.
    ///
    /// # Errors
    ///
    /// Propagates operand lowering failures.
    pub(crate) fn gen_equality(&mut self, args: &[Ast]) -> Result<CValue, Diagnostic> {
        if let Some(condition) = self.fixnum_literal_condition(args)? {
            let truev = self.konst(TRUEV);
            let falsev = self.konst(FALSEV);
            return Ok(self.builder.ins().select(condition, truev, falsev));
        }
        self.fix_cmp2(args, IntCC::Equal, self.rt.eq, true)
    }

    /// Emits the untagged condition of a binary equality with a fixnum literal.
    /// Other tests use the ordinary expression lowering.
    /// # Errors
    /// Propagates operand lowering failures.
    pub(crate) fn literal_equality_condition(
        &mut self,
        test: &Ast,
    ) -> Result<Option<CValue>, Diagnostic> {
        match test {
            Ast::Call {
                callee: Callee::Prim(Prim::Eq),
                args,
                ..
            } => self.fixnum_literal_condition(args),
            _ => Ok(None),
        }
    }

    /// Selects the one-literal equality cases; literal evaluation has no effect.
    fn fixnum_literal_condition(&mut self, args: &[Ast]) -> Result<Option<CValue>, Diagnostic> {
        match (literal_equals(&args[0]), literal_equals(&args[1])) {
            (Some(equals), None) => self.equal_to_fixnum_literal(&args[1], equals).map(Some),
            (None, Some(equals)) => self.equal_to_fixnum_literal(&args[0], equals).map(Some),
            _ => Ok(None),
        }
    }

    /// Lowers numeric zero testing inline for immediates; boxed numbers
    /// retain the native predicate for their exact representation.
    ///
    /// # Errors
    /// Propagates operand lowering failures.
    pub(crate) fn gen_zero_predicate(&mut self, args: &[Ast]) -> Result<CValue, Diagnostic> {
        let (value, pushed) = self.operand(&args[0])?;
        let result = self.zero_values(value);
        self.gc_popn(pushed as usize);
        Ok(result)
    }

    /// `zero?` of the evaluated `value`: compared inline for an immediate,
    /// else `cljn_zerop`. Shared by the direct path and the IR backend
    /// (#1456).
    ///
    /// GC: the caller keeps `value` rooted; the slow path stores the pending
    /// slow-path roots of the IR backend first.
    pub(crate) fn zero_values(&mut self, value: CValue) -> CValue {
        // INVARIANT: zero is in the fixnum range, so it has literal equals.
        let zero = fixnum_literal_equals(0).expect("zero is a fixnum");
        let equal = self.equals_literal_immediate(value, zero);
        let pointer = self.is_heap_pointer(value);
        let slow = self.builder.create_block();
        let immediate = self.builder.create_block();
        let merge = self.builder.create_block();
        self.builder.append_block_param(merge, types::I64);
        self.builder.ins().brif(pointer, slow, &[], immediate, &[]);
        self.builder.switch_to_block(immediate);
        self.builder.seal_block(immediate);
        let truev = self.konst(TRUEV);
        let falsev = self.konst(FALSEV);
        let result = self.builder.ins().select(equal, truev, falsev);
        self.builder.ins().jump(merge, &[result.into()]);
        self.builder.switch_to_block(slow);
        self.builder.seal_block(slow);
        self.store_slow_path_roots();
        let result = self.call1(self.rt.zerop, value);
        self.builder.ins().jump(merge, &[result.into()]);
        self.builder.switch_to_block(merge);
        self.builder.seal_block(merge);
        self.builder.block_params(merge)[0]
    }

    /// Compares `other` with a fixnum literal: inline for immediates, through
    /// `cljn_eq` for a heap object, which may be a BigInt of the same value.
    /// The literal itself has no effect, so evaluating only `other` keeps the
    /// observable evaluation order.
    fn equal_to_fixnum_literal(
        &mut self,
        other: &Ast,
        equals: FixnumLiteralEquals,
    ) -> Result<CValue, Diagnostic> {
        let (value, pushed) = self.operand(other)?;
        let pointer = self.is_heap_pointer(value);
        let immediate = self.builder.create_block();
        let slow = self.builder.create_block();
        let merge = self.builder.create_block();
        self.builder.append_block_param(merge, types::I8);
        self.builder.ins().brif(pointer, slow, &[], immediate, &[]);
        self.builder.switch_to_block(immediate);
        self.builder.seal_block(immediate);
        let equal = self.equals_literal_immediate(value, equals);
        self.builder.ins().jump(merge, &[equal.into()]);
        self.builder.switch_to_block(slow);
        self.builder.seal_block(slow);
        let literal = self.konst(equals.fixnum);
        let structural = self.call2(self.rt.eq, value, literal);
        let condition = self
            .builder
            .ins()
            .icmp_imm_s(IntCC::Equal, structural, TRUEV);
        self.builder.ins().jump(merge, &[condition.into()]);
        self.builder.switch_to_block(merge);
        self.builder.seal_block(merge);
        self.gc_popn(pushed as usize);
        Ok(self.builder.block_params(merge)[0])
    }

    /// An `i8` that is nonzero when `value` is the fixnum literal or its Byte.
    fn equals_literal_immediate(&mut self, value: CValue, equals: FixnumLiteralEquals) -> CValue {
        let mut equal = self
            .builder
            .ins()
            .icmp_imm_s(IntCC::Equal, value, equals.fixnum);
        if let Some(byte) = equals.byte {
            let equal_byte = self.builder.ins().icmp_imm_s(IntCC::Equal, value, byte);
            equal = self.builder.ins().bor(equal, equal_byte);
        }
        equal
    }

    /// An `i8` that is nonzero when `value` is an aligned non-null heap pointer.
    /// ABI: `IS_PTR` in runtime/00_types.c (low bits 000).
    pub(crate) fn is_heap_pointer(&mut self, value: CValue) -> CValue {
        let low3 = self.builder.ins().band_imm_s(value, 7);
        let aligned = self.builder.ins().icmp_imm_s(IntCC::Equal, low3, 0);
        let nonzero = self.builder.ins().icmp_imm_s(IntCC::NotEqual, value, 0);
        self.builder.ins().band(aligned, nonzero)
    }
}

/// The immediates equal to `ast` when it is a fixnum literal.
fn literal_equals(ast: &Ast) -> Option<FixnumLiteralEquals> {
    match ast {
        Ast::Int(n) => fixnum_literal_equals(*n),
        _ => None,
    }
}
