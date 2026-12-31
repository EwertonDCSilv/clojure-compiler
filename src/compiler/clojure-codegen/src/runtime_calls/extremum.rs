//! Lowering of binary `max`/`min` calls (#471).
//!
//! The analyzer turns `(max a b)`/`(min a b)` in call position into
//! [`Prim::Max`]/[`Prim::Min`]. Two fixnums are compared inline and the chosen
//! tagged operand is selected without a call; any other operand pair calls
//! `cljn_max2`/`cljn_min2`, which follow JVM `Numbers.max/min(Object, Object)`
//! (NaN wins, the chosen operand is returned unconverted).
//!
//! INVARIANT: a fixnum is tagged as `(n << 1) | 1`, so the signed order of two
//! tagged fixnums is the order of their values and no untagging is needed.
//! GC: both operands stay rooted by [`FnGen::operand`] until the result is
//! chosen; the slow path does not allocate.

use crate::{CValue, FnGen};
use clojure_analyzer::{Ast, Prim};
use clojure_diagnostics::Diagnostic;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{types, InstBuilder};

impl FnGen<'_> {
    /// Lowers a binary [`Prim::Max`] or [`Prim::Min`] call.
    ///
    /// # Errors
    ///
    /// Propagates operand lowering failures.
    pub(crate) fn gen_extremum(&mut self, prim: Prim, args: &[Ast]) -> Result<CValue, Diagnostic> {
        let (left, left_roots) = self.operand(&args[0])?;
        let (right, right_roots) = self.operand(&args[1])?;
        let result = self.extremum_values(left, right, prim == Prim::Max);
        self.gc_popn(left_roots as usize + right_roots as usize);
        Ok(result)
    }

    /// `max` (`max`) or `min` of the evaluated `left` and `right`: a select
    /// of two fixnums, else the runtime call. Shared by the direct path and
    /// the IR backend (#1456).
    ///
    /// GC: the caller keeps both values rooted; the slow path stores the
    /// pending slow-path roots of the IR backend first.
    pub(crate) fn extremum_values(&mut self, left: CValue, right: CValue, max: bool) -> CValue {
        let (keep_left, slow) = if max {
            (IntCC::SignedGreaterThan, self.rt.max2)
        } else {
            (IntCC::SignedLessThan, self.rt.min2)
        };
        let both = self.fix_both_guard(left, right);
        let fast = self.builder.create_block();
        let slow_block = self.builder.create_block();
        let merge = self.builder.create_block();
        self.builder.append_block_param(merge, types::I64);
        self.builder.ins().brif(both, fast, &[], slow_block, &[]);

        self.builder.switch_to_block(fast);
        self.builder.seal_block(fast);
        let keep = self.builder.ins().icmp(keep_left, left, right);
        let chosen = self.builder.ins().select(keep, left, right);
        self.builder.ins().jump(merge, &[chosen.into()]);

        self.builder.switch_to_block(slow_block);
        self.builder.seal_block(slow_block);
        self.store_slow_path_roots();
        let general = self.call2(slow, left, right);
        self.builder.ins().jump(merge, &[general.into()]);

        self.builder.switch_to_block(merge);
        self.builder.seal_block(merge);
        self.builder.block_params(merge)[0]
    }
}
