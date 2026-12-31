//! Fixnum division by positive power-of-two literals.
//!
//! A floored modulus is a bit mask. A truncating quotient biases a negative
//! dividend before shifting. Other numeric representations use the regular
//! runtime operation, preserving boxed Long and BigInt results.

use crate::{CValue, FnGen};
use clojure_analyzer::{Ast, Prim};
use clojure_diagnostics::Diagnostic;
use cranelift_codegen::ir::{types, InstBuilder};

impl FnGen<'_> {
    /// Lowers integer division with a literal fast path or the general guard.
    /// GC: operands remain rooted until the result is available.
    ///
    /// # Errors
    /// Propagates operand lowering failures.
    pub(crate) fn gen_division(&mut self, prim: Prim, args: &[Ast]) -> Result<CValue, Diagnostic> {
        let (a, pa) = self.operand(&args[0])?;
        let (b, pb) = self.operand(&args[1])?;
        let power_of_two = match &args[1] {
            Ast::Int(divisor) if *divisor > 0 && (*divisor as u64).is_power_of_two() => {
                Some(*divisor)
            }
            _ => None,
        };
        let result = self.division_values(a, b, prim == Prim::Quot, power_of_two);
        self.gc_popn(pa as usize + pb as usize);
        Ok(result)
    }

    /// `quot` (`is_quot`) or `mod` of the evaluated `a` and `b`: by a shift or
    /// a mask when `power_of_two` is the positive power-of-two literal
    /// divisor, else by the guarded fixnum division, with the runtime call as
    /// the slow path. Shared by the direct path and the IR backend (#1456).
    ///
    /// GC: the caller keeps `a` and `b` rooted; the slow path stores the
    /// pending slow-path roots of the IR backend first.
    pub(crate) fn division_values(
        &mut self,
        a: CValue,
        b: CValue,
        is_quot: bool,
        power_of_two: Option<i64>,
    ) -> CValue {
        let slow = if is_quot { self.rt.quot } else { self.rt.mod_ };
        match power_of_two {
            Some(divisor) => self.gen_power_two_div(a, b, divisor, is_quot),
            None => self.gen_fix_div(a, b, is_quot, slow, true),
        }
    }

    /// Guards the dividend and lowers an exact positive power-of-two divisor.
    /// INVARIANT: the literal is a positive fixnum, so an immediate result fits.
    fn gen_power_two_div(&mut self, a: CValue, b: CValue, divisor: i64, is_quot: bool) -> CValue {
        let fast = self.builder.create_block();
        let slow = self.builder.create_block();
        let merge = self.builder.create_block();
        self.builder.append_block_param(merge, types::I64);
        let guard = self.fix_guard(a);
        self.builder.ins().brif(guard, fast, &[], slow, &[]);
        self.builder.switch_to_block(fast);
        self.builder.seal_block(fast);
        let result = if is_quot {
            self.power_two_quotient(a, divisor)
        } else {
            // The low tag bit stays set; the remaining low bits are the modulus.
            self.builder.ins().band_imm_s(a, divisor * 2 - 1)
        };
        self.builder.ins().jump(merge, &[result.into()]);
        self.builder.switch_to_block(slow);
        self.builder.seal_block(slow);
        self.store_slow_path_roots();
        let operation = if is_quot { self.rt.quot } else { self.rt.mod_ };
        let result = self.call2(operation, a, b);
        self.builder.ins().jump(merge, &[result.into()]);
        self.builder.switch_to_block(merge);
        self.builder.seal_block(merge);
        self.builder.block_params(merge)[0]
    }

    /// Truncates a signed fixnum quotient toward zero using a sign-dependent bias.
    /// The bias is at most `divisor - 1` and cannot overflow the raw fixnum.
    fn power_two_quotient(&mut self, tagged: CValue, divisor: i64) -> CValue {
        let raw = self.builder.ins().sshr_imm_s(tagged, 1);
        let sign = self.builder.ins().sshr_imm_s(raw, 63);
        let bias = self.builder.ins().band_imm_s(sign, divisor - 1);
        let adjusted = self.builder.ins().iadd(raw, bias);
        let quotient = self
            .builder
            .ins()
            .sshr_imm_s(adjusted, divisor.trailing_zeros() as i64);
        self.fix_retag(quotient)
    }
}
