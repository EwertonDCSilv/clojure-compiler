//! Inline fixnum fast paths of direct calls to compiled-core functions (#1160).
//!
//! The analyzer lowers `(bit-and x y)` to a direct call of the compiled-core
//! function `clojure_core__bit-and`, which validates its operands and calls the
//! runtime: about 287 instructions for two fixnums. [`FnGen::gen_core_fast_call`]
//! keeps that call as the slow path and, when every operand is a fixnum,
//! computes the result inline instead. The fixed arities covered are those of
//! `bit-and`, `bit-or`, `bit-xor`, `bit-and-not`, `bit-not`, the three shifts,
//! `pos?`, `neg?` and `==`, and of the predicates `zero?`, `even?`, `odd?`,
//! `integer?` and `reduced?` (#1380). `reduced?` is false inline for any
//! operand that is not a host object, the class of a `Reduced`, such as the
//! list or vector accumulator of a fold (#1180). `some?`, `true?` and
//! `false?` compare their operand with one word for any value, so they need
//! no call at all.
//!
//! The slow path is the original call, made with the operand values already
//! evaluated, so a boxed Long, a Byte, a BigInt, a double or a non-number keeps
//! the core's exact result or exception.
//!
//! The table of arities is `clojure_ir::CoreFastOp`, which the IR shares: the
//! IR backend emits its `CoreFast` instruction through
//! [`FnGen::core_fast_values`], the same fast and slow paths on evaluated
//! values (#1455).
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

use super::branch_conditions::core_constant_test;
use crate::constants::{FALSEV, NIL, TRUEV, T_HOST};
use crate::{CValue, FnGen};
use clojure_analyzer::Ast;
use clojure_diagnostics::Diagnostic;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::MemFlagsData as M;
use cranelift_codegen::ir::{types, InstBuilder};
use cranelift_module::FuncId;

pub(crate) use clojure_ir::CoreFastOp;

/// The fixnum fast operation of a direct call to the function with linkage
/// name `name` and `argc` arguments; `None` for any other function or arity,
/// and for the constant tests, `.charAt` and `next`, which have their own
/// lowering.
/// The table is [`CoreFastOp::of`], shared with the IR (#1455).
pub(crate) fn core_fast_op(name: &str, argc: usize) -> Option<CoreFastOp> {
    CoreFastOp::of(name, argc)
        .filter(|op| !op.is_pure() && !matches!(op, CoreFastOp::CharAt | CoreFastOp::Next))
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
        if let Some((cc, word)) = core_constant_test(name, args.len()) {
            return self.gen_core_constant_test(cc, &args[0], word).map(Some);
        }
        if let Some(char) = self.gen_char_at(name, args)? {
            return Ok(Some(char));
        }
        if let Some(next) = self.gen_core_next(name, args)? {
            return Ok(Some(next));
        }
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
        // INVARIANT: the caller lowers calls to declared top-level functions,
        // each with an entry in `fn_ids`.
        let (callee, _) = self.fn_ids[name];
        let result = self.core_fast_values(op, &values, callee);
        self.gc_popn(roots);
        Ok(Some(result))
    }

    /// The result of the fast operation `op` on the evaluated `values`:
    /// computed inline when [`Self::core_fast_guard`] holds (and a shift
    /// result stays in range), else by the generic call of `callee`, the
    /// compiled-core function, in a cold block that Cranelift emits after the
    /// hot code, so a loop's fast path falls through it (#1468). Shared by the
    /// direct path and the IR backend (#1455).
    ///
    /// GC: the caller keeps `values` rooted; the slow path stores the pending
    /// slow-path roots of the IR backend first, and roots its arguments in the
    /// contiguous `argv` slots of the call.
    pub(crate) fn core_fast_values(
        &mut self,
        op: CoreFastOp,
        values: &[CValue],
        callee: FuncId,
    ) -> CValue {
        let fixnums = self.core_fast_guard(op, values);
        let fast = self.builder.create_block();
        let slow = self.slow_path_block();
        let merge = self.builder.create_block();
        self.builder.append_block_param(merge, types::I64);
        self.builder.ins().brif(fixnums, fast, &[], slow, &[]);

        self.builder.switch_to_block(fast);
        self.builder.seal_block(fast);
        let (result, fits) = self.core_fast_value(op, values);
        match fits {
            Some(fits) => self
                .builder
                .ins()
                .brif(fits, merge, &[result.into()], slow, &[]),
            None => self.builder.ins().jump(merge, &[result.into()]),
        };

        self.builder.switch_to_block(slow);
        self.builder.seal_block(slow);
        self.store_slow_path_roots();
        let general = self.core_slow_call_to(callee, values);
        self.builder.ins().jump(merge, &[general.into()]);

        self.builder.switch_to_block(merge);
        self.builder.seal_block(merge);
        self.builder.block_params(merge)[0]
    }

    /// The condition under which `op` on `values` takes its inline path:
    /// for `reduced?`, that its operand is not a host object, the class of a
    /// `Reduced` (#1180); for the others, that every value is a fixnum.
    pub(super) fn core_fast_guard(&mut self, op: CoreFastOp, values: &[CValue]) -> CValue {
        match (op, values) {
            (CoreFastOp::IsReduced, [x]) => self.not_host_object(*x),
            (_, [x]) => self.fix_guard(*x),
            (_, [x, y]) => self.fix_both_guard(*x, *y),
            // INVARIANT: every `CoreFastOp` arity is one or two, and every
            // caller passes exactly that many values.
            _ => unreachable!("core fast operations take one or two operands"),
        }
    }

    /// An `i8` that is nonzero unless the tagged `value` is a host object
    /// (`T_HOST`): an immediate, a fixnum or any other heap object.
    ///
    /// INVARIANT: the type byte is read only from an aligned non-null heap
    /// pointer, whose header every heap object has.
    fn not_host_object(&mut self, value: CValue) -> CValue {
        let header = self.builder.create_block();
        let done = self.builder.create_block();
        self.builder.append_block_param(done, types::I8);
        let pointer = self.is_heap_pointer(value);
        let yes = self.builder.ins().iconst(types::I8, 1);
        self.builder
            .ins()
            .brif(pointer, header, &[], done, &[yes.into()]);
        self.builder.switch_to_block(header);
        self.builder.seal_block(header);
        let ty = self
            .builder
            .ins()
            .uload8(types::I64, M::trusted(), value, 0);
        let other = self.builder.ins().icmp_imm_s(IntCC::NotEqual, ty, T_HOST);
        self.builder.ins().jump(done, &[other.into()]);
        self.builder.switch_to_block(done);
        self.builder.seal_block(done);
        self.builder.block_params(done)[0]
    }

    /// `true` or `false` as `argument` compares with `word` by `cc`: the
    /// whole of `some?`, `true?` and `false?`, which call nothing (#1380).
    ///
    /// # Errors
    ///
    /// Propagates operand lowering failures.
    fn gen_core_constant_test(
        &mut self,
        cc: IntCC,
        argument: &Ast,
        word: i64,
    ) -> Result<CValue, Diagnostic> {
        self.stats.borrow_mut().inline_core_calls += 1;
        let (value, pushed) = self.operand(argument)?;
        let holds = self.builder.ins().icmp_imm_s(cc, value, word);
        self.gc_popn(usize::from(pushed));
        Ok(self.boolean(holds))
    }

    /// The condition that predicate `op` holds for fixnum `values`, or `None`
    /// when `op` is not a predicate. Shared by the value and the branch
    /// lowering.
    ///
    /// INVARIANT: a tagged fixnum `(n << 1) | 1` is 1 for zero, and its bit 1
    /// is the parity of `n`, also for a negative `n`.
    pub(super) fn fixnum_predicate(&mut self, op: CoreFastOp, values: &[CValue]) -> Option<CValue> {
        let x = values[0];
        let ins = self.builder.ins();
        Some(match op {
            CoreFastOp::Pos => ins.icmp_imm_s(IntCC::SignedGreaterThan, x, 1),
            CoreFastOp::Neg => ins.icmp_imm_s(IntCC::SignedLessThan, x, 0),
            CoreFastOp::NumEq => ins.icmp(IntCC::Equal, x, values[1]),
            CoreFastOp::Zero => ins.icmp_imm_s(IntCC::Equal, x, 1),
            CoreFastOp::Even | CoreFastOp::Odd => {
                let parity = ins.band_imm_s(x, 2);
                let cc = if op == CoreFastOp::Odd {
                    IntCC::NotEqual
                } else {
                    IntCC::Equal
                };
                self.builder.ins().icmp_imm_s(cc, parity, 0)
            }
            CoreFastOp::IsInteger => ins.iconst(types::I8, 1),
            CoreFastOp::IsReduced => ins.iconst(types::I8, 0),
            _ => return None,
        })
    }

    /// The tagged result of `op` on fixnum `values`, and for the left and the
    /// unsigned right shift the condition that it is in the fixnum range.
    fn core_fast_value(&mut self, op: CoreFastOp, values: &[CValue]) -> (CValue, Option<CValue>) {
        if let Some(holds) = self.fixnum_predicate(op, values) {
            return (self.boolean(holds), None);
        }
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
            _ => return self.fixnum_shift(op, x, values[1]),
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

    /// `true` or `false` as the condition `holds` is set.
    pub(crate) fn boolean(&mut self, holds: CValue) -> CValue {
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
        self.core_slow_call_to(id, values)
    }

    /// The generic call of the function `id` with the evaluated `values`,
    /// rooted in contiguous `argv` slots for the duration of the call.
    pub(crate) fn core_slow_call_to(&mut self, id: FuncId, values: &[CValue]) -> CValue {
        for value in values {
            self.gc_push_val(*value);
        }
        let argc = self.builder.ins().iconst(types::I64, values.len() as i64);
        let argv = self.inline_argv(argc);
        let nil = self.konst(NIL);
        let function = self.func_ref(id);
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
