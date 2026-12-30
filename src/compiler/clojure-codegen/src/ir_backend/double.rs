//! Emission of the unboxed-double instructions of the IR backend (#1488).
//!
//! A value of [`Representation::DoubleUnboxed`] is a Cranelift `f64`. The
//! conversion of a tagged operand reuses the inline double read of #1181
//! ([`FnGen::double_of`]): a fixnum converted, a boxed double loaded, and
//! the runtime's `cljn_number_double_bits` on a cold path for any other
//! value, which converts a BigInt, a Ratio, a BigDecimal or a Byte, or
//! throws as the operator does. A box reuses the inline allocation of a
//! double result ([`FnGen::float_box_values`]).
//!
//! INVARIANT: the operations compute what `cljn_add` and its siblings
//! compute on a double operand, in IEEE-754 double precision; the ordered
//! comparisons are false on NaN, as C's are. A division by zero calls
//! `cljn_double_div_bits`, which ends the program as `cljn_div` does.
//!
//! GC: the slow paths of the conversion, the box and the division by zero
//! are the only safepoints of these instructions: each stores the pending
//! slow-path roots first. Unboxed doubles are never roots.
//!
//! ABI: the runtime functions take and return the IEEE-754 bits as `i64`.

use super::scalar::Operand;
use crate::constants::{FALSEV, TRUEV};
use crate::{CValue, FnGen};
use clojure_ir::{DoubleCmp, DoubleOp, NumberOperator, Representation};
use cranelift_codegen::ir::condcodes::FloatCC;
use cranelift_codegen::ir::{types, InstBuilder, MemFlagsData as M};

/// The `f64` constant of the IEEE-754 `bits`.
pub(super) fn constant(generator: &mut FnGen<'_>, bits: u64) -> CValue {
    generator.builder.ins().f64const(f64::from_bits(bits))
}

/// The `f64` of the tagged number `operand`, converted for `operator`: a
/// known fixnum without a test, otherwise the inline read with the
/// runtime's conversion as the cold slow path.
pub(super) fn unbox(
    generator: &mut FnGen<'_>,
    operator: NumberOperator,
    operand: Operand,
) -> CValue {
    if operand.is_fixnum() {
        let raw = match operand.representation {
            Representation::FixnumUnboxed => operand.value,
            _ => generator.builder.ins().sshr_imm_s(operand.value, 1),
        };
        return generator.builder.ins().fcvt_from_sint(types::F64, raw);
    }
    let call = generator.builder.create_block();
    generator.builder.set_cold_block(call);
    let done = generator.builder.create_block();
    generator.builder.append_block_param(done, types::F64);
    let fast = generator.double_of(operand.value, call);
    generator.builder.ins().jump(done, &[fast.into()]);
    generator.builder.switch_to_block(call);
    generator.builder.seal_block(call);
    generator.store_slow_path_roots();
    let code = generator.konst(operator.abi_code());
    let bits = generator.call2(generator.rt.number_double_bits, operand.value, code);
    let converted = generator.builder.ins().bitcast(types::F64, M::new(), bits);
    generator.builder.ins().jump(done, &[converted.into()]);
    generator.builder.switch_to_block(done);
    generator.builder.seal_block(done);
    generator.builder.block_params(done)[0]
}

/// A new boxed double of the `f64` `value`.
pub(super) fn box_value(generator: &mut FnGen<'_>, value: CValue) -> CValue {
    let bits = generator.builder.ins().bitcast(types::I64, M::new(), value);
    generator.float_box_values(bits)
}

/// The `f64` result of `op` on the `f64` values `x` and `y`. Counts one
/// unboxed double operation.
pub(super) fn arith(generator: &mut FnGen<'_>, op: DoubleOp, (x, y): (CValue, CValue)) -> CValue {
    generator.stats.borrow_mut().unboxed_double_operations += 1;
    let ins = generator.builder.ins();
    match op {
        DoubleOp::Add => ins.fadd(x, y),
        DoubleOp::Sub => ins.fsub(x, y),
        DoubleOp::Mul => ins.fmul(x, y),
        DoubleOp::Div => divide(generator, x, y),
    }
}

/// `x / y`, with the runtime's division as the cold path of a zero `y`.
fn divide(generator: &mut FnGen<'_>, x: CValue, y: CValue) -> CValue {
    let (quotient, zero, done) = (
        generator.builder.create_block(),
        generator.builder.create_block(),
        generator.builder.create_block(),
    );
    generator.builder.set_cold_block(zero);
    generator.builder.append_block_param(done, types::F64);
    let nought = generator.builder.ins().f64const(0.0);
    let is_zero = generator.builder.ins().fcmp(FloatCC::Equal, y, nought);
    generator
        .builder
        .ins()
        .brif(is_zero, zero, &[], quotient, &[]);
    generator.builder.switch_to_block(quotient);
    generator.builder.seal_block(quotient);
    let result = generator.builder.ins().fdiv(x, y);
    generator.builder.ins().jump(done, &[result.into()]);
    generator.builder.switch_to_block(zero);
    generator.builder.seal_block(zero);
    generator.store_slow_path_roots();
    let x_bits = generator.builder.ins().bitcast(types::I64, M::new(), x);
    let y_bits = generator.builder.ins().bitcast(types::I64, M::new(), y);
    let bits = generator.call2(generator.rt.double_div_bits, x_bits, y_bits);
    let general = generator.builder.ins().bitcast(types::F64, M::new(), bits);
    generator.builder.ins().jump(done, &[general.into()]);
    generator.builder.switch_to_block(done);
    generator.builder.seal_block(done);
    generator.builder.block_params(done)[0]
}

/// The tagged boolean of the ordered comparison `op` of the `f64` values
/// `x` and `y`. Counts one unboxed double operation.
pub(super) fn compare(
    generator: &mut FnGen<'_>,
    op: DoubleCmp,
    (x, y): (CValue, CValue),
) -> CValue {
    generator.stats.borrow_mut().unboxed_double_operations += 1;
    let condition = match op {
        DoubleCmp::LessThan => FloatCC::LessThan,
        DoubleCmp::LessThanOrEqual => FloatCC::LessThanOrEqual,
        DoubleCmp::GreaterThan => FloatCC::GreaterThan,
        DoubleCmp::GreaterThanOrEqual => FloatCC::GreaterThanOrEqual,
    };
    let holds = generator.builder.ins().fcmp(condition, x, y);
    let (truth, falsehood) = (generator.konst(TRUEV), generator.konst(FALSEV));
    generator.builder.ins().select(holds, truth, falsehood)
}
