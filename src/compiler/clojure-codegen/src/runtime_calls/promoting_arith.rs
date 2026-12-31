//! Inline fixnum fast path of the promoting arithmetic primitive (#1162).
//!
//! Compiled core defines `+'`, `-'`, `*'`, `inc'` and `dec'` as calls of
//! `(__cljn-promoting-arith op x y)`, with `op` the literal 0 (add), 1
//! (subtract) or 2 (multiply). [`FnGen::gen_promoting_arith`] computes a sum,
//! difference or product of two fixnums inline, with the overflow flag of the
//! one tagged operation, and calls `cljn_promoting_arith` for every other
//! case: an overflow, which it promotes to a BigInt, and a boxed Long, Byte,
//! BigInt, double or non-number operand, with the result or diagnostic of
//! `+ - *`.
//!
//! INVARIANT: a fixnum result of the fast path is the value
//! `cljn_promoting_arith` returns for it, since the runtime returns an exact
//! result in the fixnum range as a fixnum.
//! GC: the operands stay rooted by [`FnGen::operand`] until the slow call
//! returns; the fast path does not allocate. ABI: `promoting_arith` in
//! [`crate::runtime_abi::Runtime`].

use crate::{CValue, FnGen};
use clojure_analyzer::Ast;
use clojure_diagnostics::Diagnostic;
use cranelift_codegen::ir::{types, InstBuilder};

/// The operation codes of `cljn_promoting_arith` (runtime/27_bigint_conversion.c).
const PROMOTE_ADD: i64 = 0;
const PROMOTE_SUB: i64 = 1;
const PROMOTE_MUL: i64 = 2;

impl FnGen<'_> {
    /// Lowers `(__cljn-promoting-arith op x y)`: inline for fixnum `x` and `y`
    /// whose result does not overflow when `op` is a literal operation code,
    /// otherwise the runtime call alone. Net-zero shadow-stack effect.
    ///
    /// # Errors
    ///
    /// Propagates operand lowering failures.
    pub(crate) fn gen_promoting_arith(&mut self, args: &[Ast]) -> Result<CValue, Diagnostic> {
        let op = match args[0] {
            Ast::Int(op @ (PROMOTE_ADD | PROMOTE_SUB | PROMOTE_MUL)) => op,
            _ => return self.tern(self.rt.promoting_arith, args),
        };
        let (x, x_pushed) = self.operand(&args[1])?;
        let (y, y_pushed) = self.operand(&args[2])?;
        let fast = self.builder.create_block();
        let slow = self.builder.create_block();
        let merge = self.builder.create_block();
        self.builder.append_block_param(merge, types::I64);
        let fixnums = self.fix_both_guard(x, y);
        self.builder.ins().brif(fixnums, fast, &[], slow, &[]);

        self.builder.switch_to_block(fast);
        self.builder.seal_block(fast);
        if op == PROMOTE_MUL {
            let (product, overflow) = self.fix_mul_overflow(x, y);
            self.branch_on_mul_overflow(product, overflow, slow, merge);
        } else {
            let (result, overflow) = self.fix_add_overflow(x, y, op == PROMOTE_ADD);
            self.builder
                .ins()
                .brif(overflow, slow, &[], merge, &[result.into()]);
        }

        self.builder.switch_to_block(slow);
        self.builder.seal_block(slow);
        let code = self.konst((op << 1) | 1);
        let general = self.call3(self.rt.promoting_arith, code, x, y);
        self.builder.ins().jump(merge, &[general.into()]);

        self.builder.switch_to_block(merge);
        self.builder.seal_block(merge);
        self.gc_popn(usize::from(x_pushed) + usize::from(y_pushed));
        Ok(self.builder.block_params(merge)[0])
    }
}
