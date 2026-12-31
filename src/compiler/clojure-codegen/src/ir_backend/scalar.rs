//! Emission of the scalar instructions of the IR backend (#505): constants,
//! representation changes, checked fixnum arithmetic and comparison, Clojure
//! truthiness, and inline type tests (#1441).
//!
//! Every checked operation reuses the direct path's helper
//! ([`FnGen::gen_fix_arith`] and its siblings): the fixnum fast path, then
//! the runtime symbol of the primitive catalog on a non-fixnum operand or an
//! overflow (D53). The type guard is dropped only when both operands are
//! known fixnums. Additive arithmetic that the SCCP facts prove free of
//! overflow ([`exact`]) is a plain tagged add or subtract, with no slow path
//! (#1164).

use crate::constants::{ir_type_test_tags, FALSEV, NIL, TRUEV};
use crate::inline_double::NumericGuard;
use crate::{CValue, FnGen};
use clojure_ir::{BinaryOp, Constant, Instruction, Representation, TypeTestKind, UnaryOp};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{types, InstBuilder};
use cranelift_module::FuncId;

/// An emitted value with the representation the IR declares for it.
#[derive(Clone, Copy)]
pub(super) struct Operand {
    /// The Cranelift value: a raw payload when `representation` is
    /// [`Representation::FixnumUnboxed`], a tagged word otherwise.
    pub(super) value: CValue,
    /// The IR representation of the value.
    pub(super) representation: Representation,
    /// Whether the value may be a boxed number
    /// ([`clojure_ir::may_be_boxed_numbers`]), which gives a checked
    /// operation on it the inline double path (#1181).
    pub(super) may_be_boxed: bool,
}

impl Operand {
    /// Whether the value is a fixnum, tagged or not, without a run-time test.
    pub(super) fn is_fixnum(self) -> bool {
        matches!(
            self.representation,
            Representation::FixnumTagged | Representation::FixnumUnboxed
        )
    }
}

/// The value of `constant` in `representation`.
pub(super) fn constant(
    generator: &mut FnGen<'_>,
    constant: &Constant,
    representation: Representation,
) -> CValue {
    let word = match constant {
        Constant::Double(bits) => return super::double::constant(generator, *bits),
        Constant::Fixnum(payload) if representation == Representation::FixnumUnboxed => *payload,
        Constant::Fixnum(payload) => (payload << 1) | 1,
        Constant::Boolean(true) => TRUEV,
        Constant::Boolean(false) => FALSEV,
        Constant::Nil => NIL,
    };
    generator.konst(word)
}

/// `operand` in `representation`: a payload is retagged for a tagged
/// destination, and a known fixnum is untagged for an unboxed one.
pub(super) fn convert(
    generator: &mut FnGen<'_>,
    operand: Operand,
    representation: Representation,
) -> CValue {
    let unboxed = Representation::FixnumUnboxed;
    match (operand.representation == unboxed, representation == unboxed) {
        (true, false) => generator.fix_retag(operand.value),
        // INVARIANT: the verifier admits an unboxed destination only for a
        // fixnum source, so the arithmetic shift drops just the tag bit.
        (false, true) => generator.builder.ins().sshr_imm_s(operand.value, 1),
        _ => operand.value,
    }
}

/// The tagged word of `operand`.
pub(super) fn tagged(generator: &mut FnGen<'_>, operand: Operand) -> CValue {
    convert(generator, operand, Representation::UnknownTagged)
}

/// The Clojure truth of `operand` as a Cranelift boolean: false only for
/// `nil` and `false`. An unboxed fixnum is always true.
pub(super) fn truthy(generator: &mut FnGen<'_>, operand: Operand) -> CValue {
    if operand.representation == Representation::FixnumUnboxed {
        return generator.builder.ins().iconst(types::I8, 1);
    }
    let ins = generator.builder.ins();
    let not_nil = ins.icmp_imm_s(IntCC::NotEqual, operand.value, NIL);
    let ins = generator.builder.ins();
    let not_false = ins.icmp_imm_s(IntCC::NotEqual, operand.value, FALSEV);
    generator.builder.ins().band(not_nil, not_false)
}

/// Whether `instruction` is checked arithmetic that `clojure_ir::propagate_facts`
/// proved free of overflow: a tagged fixnum result and no safepoint.
///
/// GC: the root planner saw no safepoint there, so the emission must not
/// have a slow path; `clojure_ir::verify_facts` requires fixnum operands.
pub(super) fn exact(instruction: &Instruction) -> bool {
    !instruction.effects.may_safepoint()
        && instruction.representation == Some(Representation::FixnumTagged)
}

/// The tagged result of the unary `op` on `operand`, without an overflow
/// check when `exact` holds.
pub(super) fn unary(
    generator: &mut FnGen<'_>,
    op: UnaryOp,
    operand: Operand,
    exact: bool,
) -> CValue {
    let guard = !operand.is_fixnum();
    let value = tagged(generator, operand);
    if exact && !guard {
        let step = match op {
            UnaryOp::Inc => Some(2),
            UnaryOp::Dec => Some(-2),
            UnaryOp::Not => None,
        };
        if let Some(step) = step {
            return generator.builder.ins().iadd_imm_s(value, step);
        }
    }
    match op {
        UnaryOp::Inc => generator.gen_fix_unop(value, 1, generator.rt.inc, guard),
        UnaryOp::Dec => generator.gen_fix_unop(value, -1, generator.rt.dec, guard),
        UnaryOp::Not => {
            let truth = truthy(generator, operand);
            let (falsehood, truehood) = (generator.konst(FALSEV), generator.konst(TRUEV));
            generator.builder.ins().select(truth, falsehood, truehood)
        }
    }
}

/// The tagged result of the binary `op` on `left` and `right`, without an
/// overflow check when `exact` holds.
pub(super) fn binary(
    generator: &mut FnGen<'_>,
    op: BinaryOp,
    (left, right): (Operand, Operand),
    exact: bool,
) -> CValue {
    let proven = left.is_fixnum() && right.is_fixnum();
    let (a, b) = (tagged(generator, left), tagged(generator, right));
    let guard = numeric_guard((left, right), (a, b));
    if exact && proven && matches!(op, BinaryOp::Add | BinaryOp::Sub) {
        // The tagged sum of `x << 1 | 1` and `y << 1` is `(x + y) << 1 | 1`.
        let shifted = generator.untagged(b);
        return if op == BinaryOp::Add {
            generator.builder.ins().iadd(a, shifted)
        } else {
            generator.builder.ins().isub(a, shifted)
        };
    }
    let runtime = generator.rt;
    if let Some((condition, slow)) = comparison(generator, op) {
        return generator.gen_fix_cmp(a, b, condition, slow, guard);
    }
    match op {
        BinaryOp::Sub => generator.gen_fix_arith(a, b, false, runtime.sub, guard),
        BinaryOp::Mul => generator.gen_fix_mul(a, b, runtime.mul, guard),
        // INVARIANT: every comparison returned above, so `op` is `Add`.
        _ => generator.gen_fix_arith(a, b, true, runtime.add, guard),
    }
}

/// The guard of a checked operation on `left` and `right`, whose tagged
/// words are `a` and `b`: none when both are proven fixnums, the double path
/// when one may be a boxed number, and otherwise the tag test of the
/// operands not proven (#1164).
fn numeric_guard((left, right): (Operand, Operand), (a, b): (CValue, CValue)) -> NumericGuard {
    let guard = NumericGuard::new(
        left.is_fixnum() && right.is_fixnum(),
        known_double(left, right),
    );
    match (guard, left.is_fixnum(), right.is_fixnum()) {
        (NumericGuard::Fixnum, true, false) => NumericGuard::Operand(b),
        (NumericGuard::Fixnum, false, true) => NumericGuard::Operand(a),
        _ => guard,
    }
}

/// Whether `left` or `right` may be a boxed number, such as a loaded double
/// constant or a result computed from one, which gives a checked operation
/// the double path (#1181).
pub(super) fn known_double(left: Operand, right: Operand) -> bool {
    left.may_be_boxed || right.may_be_boxed
}

/// The fixnum condition and the runtime slow path of the comparison `op`;
/// `None` for arithmetic.
pub(super) fn comparison(generator: &FnGen<'_>, op: BinaryOp) -> Option<(IntCC, FuncId)> {
    let runtime = generator.rt;
    Some(match op {
        BinaryOp::Equal => (IntCC::Equal, runtime.eq),
        BinaryOp::LessThan => (IntCC::SignedLessThan, runtime.lt),
        BinaryOp::LessThanOrEqual => (IntCC::SignedLessThanOrEqual, runtime.le),
        BinaryOp::GreaterThan => (IntCC::SignedGreaterThan, runtime.gt),
        BinaryOp::GreaterThanOrEqual => (IntCC::SignedGreaterThanOrEqual, runtime.ge),
        BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul => return None,
    })
}

/// `true` when the tagged `word` is nil, else `false`, as `cljn_nilp`
/// answers: nil is the single immediate word [`NIL`]. `false` when `tagged`
/// is not set, since an unboxed fixnum is never nil.
pub(super) fn is_nil(generator: &mut FnGen<'_>, word: CValue, tagged: bool) -> CValue {
    if !tagged {
        return generator.konst(FALSEV);
    }
    let nil = generator.builder.ins().icmp_imm_s(IntCC::Equal, word, NIL);
    let (truehood, falsehood) = (generator.konst(TRUEV), generator.konst(FALSEV));
    generator.builder.ins().select(nil, truehood, falsehood)
}

/// `true` when `operand` is an object of the types of `kind`, else `false`,
/// through the direct path's pointer guard and type-byte test (#1441). An
/// unboxed fixnum is never an object. [`TypeTestKind::Fixnum`] tests the tag
/// bit instead (#1164), which an unboxed fixnum always passes.
pub(super) fn type_test(generator: &mut FnGen<'_>, kind: TypeTestKind, operand: Operand) -> CValue {
    let fixnum = kind == TypeTestKind::Fixnum;
    if operand.representation == Representation::FixnumUnboxed {
        return generator.konst(if fixnum { TRUEV } else { FALSEV });
    }
    let matches = if fixnum {
        generator.fix_guard(operand.value)
    } else {
        generator.type_test_value(operand.value, ir_type_test_tags(kind))
    };
    let (truehood, falsehood) = (generator.konst(TRUEV), generator.konst(FALSEV));
    generator.builder.ins().select(matches, truehood, falsehood)
}
