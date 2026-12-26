//! Inline fixnum fast paths of direct calls to compiled-core functions (#1160).
//!
//! The analyzer lowers `(bit-and x y)` to a direct call of the compiled-core
//! function `clojure_core__bit-and`, which validates its operands and calls the
//! runtime: about 287 instructions for two fixnums. [`FnGen::gen_core_fast_call`]
//! keeps that call as the slow path and, when every operand is a fixnum,
//! computes the result inline instead. The fixed arities covered are those of
//! `bit-and`, `bit-or`, `bit-xor`, `bit-and-not`, `bit-not`, the three shifts,
//! `pos?`, `neg?` and `==`.
//!
//! The slow path is the original call, made with the operand values already
//! evaluated, so a boxed Long, a Byte, a BigInt, a double or a non-number keeps
//! the core's exact result or exception.
//!
//! INVARIANT: a fixnum is tagged as `(n << 1) | 1` with `n` in the 63-bit
//! range. AND and OR of two tagged fixnums are tagged fixnums of the AND and
//! OR of their values; XOR, AND-NOT and NOT clear the tag bit, which is set
//! again. A right shift of a fixnum is a fixnum. A left shift and an unsigned
//! right shift can leave the fixnum range: such a result takes the slow path,
//! which boxes it. A shift distance keeps its low six bits, as Cranelift's
//! 64-bit shifts and Java's long shifts both do.
//! GC: the operands stay rooted by [`FnGen::operand`] until the result is
//! chosen. The fast path does not allocate. The slow path roots its arguments
//! in the contiguous `argv` slots of the generic call.

use crate::constants::{FALSEV, NIL, TRUEV};
use crate::{CValue, FnGen};
use clojure_analyzer::Ast;
use clojure_diagnostics::Diagnostic;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{types, InstBuilder};
use cranelift_module::Module;

/// A compiled-core function arity with an inline fixnum fast path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CoreFastOp {
    /// `(bit-and x y)`.
    BitAnd,
    /// `(bit-or x y)`.
    BitOr,
    /// `(bit-xor x y)`.
    BitXor,
    /// `(bit-and-not x y)`.
    BitAndNot,
    /// `(bit-not x)`.
    BitNot,
    /// `(bit-shift-left x n)`.
    ShiftLeft,
    /// `(bit-shift-right x n)`.
    ShiftRight,
    /// `(unsigned-bit-shift-right x n)`.
    UnsignedShiftRight,
    /// `(pos? x)`.
    Pos,
    /// `(neg? x)`.
    Neg,
    /// `(== x y)`.
    NumEq,
}

/// The fast operation of a direct call to the function with linkage name
/// `name` and `argc` arguments; `None` for any other function or arity.
pub(crate) fn core_fast_op(name: &str, argc: usize) -> Option<CoreFastOp> {
    use CoreFastOp::*;
    let (op, arity) = match name.strip_prefix("clojure_core__")? {
        "bit-and" => (BitAnd, 2),
        "bit-or" => (BitOr, 2),
        "bit-xor" => (BitXor, 2),
        "bit-and-not" => (BitAndNot, 2),
        "bit-not" => (BitNot, 1),
        "bit-shift-left" => (ShiftLeft, 2),
        "bit-shift-right" => (ShiftRight, 2),
        "unsigned-bit-shift-right" => (UnsignedShiftRight, 2),
        "pos?" => (Pos, 1),
        "neg?" => (Neg, 1),
        "==" => (NumEq, 2),
        _ => return None,
    };
    (arity == argc).then_some(op)
}

impl FnGen<'_> {
    /// Lowers a direct call to compiled-core `name` with an inline fast path
    /// for fixnum operands and the call itself as the slow path; `Ok(None)`,
    /// emitting nothing, when `name` with `args.len()` arguments has none.
    /// Net-zero shadow-stack effect, as [`FnGen::gen_call`].
    ///
    /// # Errors
    ///
    /// Propagates operand lowering failures.
    pub(crate) fn gen_core_fast_call(
        &mut self,
        name: &str,
        args: &[Ast],
    ) -> Result<Option<CValue>, Diagnostic> {
        let Some(op) = core_fast_op(name, args.len()) else {
            return Ok(None);
        };
        self.stats.borrow_mut().inline_core_calls += 1;
        let mut values = Vec::with_capacity(args.len());
        let mut roots = 0;
        for argument in args {
            let (value, pushed) = self.operand(argument)?;
            roots += usize::from(pushed);
            values.push(value);
        }
        let fixnums = match values[..] {
            [x] => self.fix_guard(x),
            [x, y] => self.fix_both_guard(x, y),
            _ => unreachable!("core fast operations take one or two operands"),
        };
        let fast = self.builder.create_block();
        let slow = self.builder.create_block();
        let merge = self.builder.create_block();
        self.builder.append_block_param(merge, types::I64);
        self.builder.ins().brif(fixnums, fast, &[], slow, &[]);

        self.builder.switch_to_block(fast);
        self.builder.seal_block(fast);
        let (result, fits) = self.core_fast_value(op, &values);
        match fits {
            Some(fits) => self
                .builder
                .ins()
                .brif(fits, merge, &[result.into()], slow, &[]),
            None => self.builder.ins().jump(merge, &[result.into()]),
        };

        self.builder.switch_to_block(slow);
        self.builder.seal_block(slow);
        let general = self.core_slow_call(name, &values);
        self.builder.ins().jump(merge, &[general.into()]);

        self.builder.switch_to_block(merge);
        self.builder.seal_block(merge);
        self.gc_popn(roots);
        Ok(Some(self.builder.block_params(merge)[0]))
    }

    /// The tagged result of `op` on fixnum `values`, and for the left and the
    /// unsigned right shift the condition that it is in the fixnum range.
    fn core_fast_value(&mut self, op: CoreFastOp, values: &[CValue]) -> (CValue, Option<CValue>) {
        let x = values[0];
        let value = match op {
            CoreFastOp::BitAnd => self.builder.ins().band(x, values[1]),
            CoreFastOp::BitOr => self.builder.ins().bor(x, values[1]),
            CoreFastOp::BitXor => {
                let bits = self.builder.ins().bxor(x, values[1]);
                self.builder.ins().bor_imm_s(bits, 1)
            }
            CoreFastOp::BitAndNot => {
                let bits = self.builder.ins().band_not(x, values[1]);
                self.builder.ins().bor_imm_s(bits, 1)
            }
            // Flips every value bit and keeps the tag bit.
            CoreFastOp::BitNot => self.builder.ins().bxor_imm_s(x, -2),
            CoreFastOp::Pos => self.fixnum_test(IntCC::SignedGreaterThan, x, 1),
            CoreFastOp::Neg => self.fixnum_test(IntCC::SignedLessThan, x, 0),
            CoreFastOp::NumEq => {
                let equal = self.builder.ins().icmp(IntCC::Equal, x, values[1]);
                self.boolean(equal)
            }
            CoreFastOp::ShiftLeft | CoreFastOp::ShiftRight | CoreFastOp::UnsignedShiftRight => {
                return self.fixnum_shift(op, x, values[1]);
            }
        };
        (value, None)
    }

    /// Shifts fixnum `x` by the low six bits of fixnum `distance`, with the
    /// range condition of a shift whose result can leave the fixnum range.
    fn fixnum_shift(
        &mut self,
        op: CoreFastOp,
        x: CValue,
        distance: CValue,
    ) -> (CValue, Option<CValue>) {
        let raw = self.builder.ins().sshr_imm_s(x, 1);
        let distance = self.builder.ins().sshr_imm_s(distance, 1);
        let shifted = match op {
            CoreFastOp::ShiftLeft => self.builder.ins().ishl(raw, distance),
            CoreFastOp::UnsignedShiftRight => self.builder.ins().ushr(raw, distance),
            _ => self.builder.ins().sshr(raw, distance),
        };
        let fits = (op != CoreFastOp::ShiftRight).then(|| self.fix_in_range(shifted));
        (self.fix_retag(shifted), fits)
    }

    /// `true` or `false` as the signed comparison `cc` of tagged `x` with the
    /// immediate `bound` holds.
    fn fixnum_test(&mut self, cc: IntCC, x: CValue, bound: i64) -> CValue {
        let holds = self.builder.ins().icmp_imm_s(cc, x, bound);
        self.boolean(holds)
    }

    /// `true` or `false` as the condition `holds` is set.
    fn boolean(&mut self, holds: CValue) -> CValue {
        let truev = self.konst(TRUEV);
        let falsev = self.konst(FALSEV);
        self.builder.ins().select(holds, truev, falsev)
    }

    /// The generic direct call of `name` with the evaluated `values`, rooted
    /// in contiguous `argv` slots for the duration of the call.
    pub(super) fn core_slow_call(&mut self, name: &str, values: &[CValue]) -> CValue {
        // INVARIANT: the caller lowers calls to declared top-level functions,
        // each with an entry in `fn_ids`.
        let (id, _) = self.fn_ids[name];
        for value in values {
            self.gc_push_val(*value);
        }
        let argc = self.builder.ins().iconst(types::I64, values.len() as i64);
        let argv = self.inline_argv(argc);
        let nil = self.konst(NIL);
        let function = self.module.declare_func_in_func(id, self.builder.func);
        self.flush_sp();
        let call = self.builder.ins().call(function, &[nil, argc, argv]);
        self.sync_sp();
        let result = self.builder.inst_results(call)[0];
        self.gc_popn(values.len());
        result
    }
}

#[cfg(test)]
#[path = "../../tests/unit/runtime_calls/core_fast_calls/mod.rs"]
mod tests;
