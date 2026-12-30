//! Inline double arithmetic and ordering comparison in generated code (#1181).
//!
//! A generic `+`, `-`, `*`, `/`, `<`, `<=`, `>` or `>=` tests for two fixnums
//! inline and called `cljn_add` and its siblings for anything else, which
//! re-tested both representations, converted them through `num_to_double` and
//! boxed the result. The double path here runs where that call was: when
//! neither operand pair is two fixnums, each operand that is a fixnum or a
//! boxed double is read as a double, the operation runs on the FPU, and the
//! result is boxed inline ([`FnGen::float_box_values`]) or becomes the flag of
//! the comparison.
//!
//! A site has the double path only when an operand may be a boxed number at
//! compile time ([`NumericGuard`]). On every site, the fixnum benchmarks
//! executed up to 6% more instructions, from register allocation alone; the
//! other sites keep the runtime call, whose C code tests for doubles first.
//!
//! The runtime call stays as the slow path, which three cases take:
//!
//! 1. two fixnums, an overflow or an exact `/`;
//! 2. an operand that is neither a fixnum nor a double, such as a BigInt, a
//!    Ratio, a BigDecimal, a Byte or a non-number;
//! 3. a double divisor of zero at a site of operands of unknown type, for
//!    which `cljn_div` throws as the JVM's `divide(Object, Object)` does.
//!
//! A `/` with a statically double operand ([`is_static_double`]) divides in
//! IEEE 754 without testing the divisor, with `cljn_div_double` as the slow
//! path, as the JVM's `divide(double, Object)` does (#1473).
//!
//! INVARIANT: the results equal `cljn_add`, `cljn_sub`, `cljn_mul`,
//! `cljn_div`, `cljn_lt`, `cljn_le`, `cljn_gt` and `cljn_ge`: those convert a
//! fixnum with C's `(double)` conversion, as `fcvt_from_sint` does, and
//! compute in IEEE-754 double precision. The ordered comparisons are false
//! on NaN, as C's are.
//!
//! GC: reading the operands collects nothing. Boxing a result can collect on
//! its slow path, which stores the IR backend's pending slow-path roots
//! first; the direct path roots its operands as for the runtime call.
//!
//! ABI: the type byte at offset 0 and the double at offset 16 of `Float`, as
//! runtime/00_types.c asserts.

use crate::constants::{FALSEV, TRUEV};
use crate::{CValue, FnGen};
use clojure_analyzer::{Ast, Callee, Prim};
use cranelift_codegen::ir::condcodes::{FloatCC, IntCC};
use cranelift_codegen::ir::{types, Block, InstBuilder, MemFlagsData as M};

/// `T_FLOAT`, the type byte of a boxed double.
const T_FLOAT: i64 = 23;
/// Byte offset of the double in `Float`.
const FLOAT_VALUE: i32 = 16;

/// An arithmetic operation with an inline double path.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DoubleArith {
    /// `+`, `cljn_add`.
    Add,
    /// `-`, `cljn_sub`.
    Sub,
    /// `*`, `cljn_mul`.
    Mul,
    /// `/`, `cljn_div`: a zero divisor takes the slow path.
    Div,
    /// `/` with a statically double operand, `cljn_div_double`: IEEE 754.
    StaticDiv,
}

/// How a `/` site divides ([`FnGen::div_values`]).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Division {
    /// Two operands of unknown type: the call of `cljn_div` alone.
    Generic,
    /// Operands of unknown type, one of which may be a boxed double: the
    /// double path, then `cljn_div` for two fixnums, a zero divisor, or
    /// another number.
    MayBeDouble,
    /// An operand that is statically a double: the double path without a
    /// zero test, then `cljn_div_double` for another number (#1473).
    StaticDouble,
}

/// How a checked arithmetic operation or comparison guards its operands.
/// The double path is emitted only when an operand may be a double at
/// compile time: a double literal on the direct path, a value that
/// [`clojure_ir::may_be_boxed_numbers`] names in the IR. In fixnum code the
/// extra path changes register allocation enough to cost instructions on
/// the fast path, and operations on values of unknown type are mostly on
/// fixnums.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NumericGuard {
    /// Both operands are proven fixnums: no guard, no slow path.
    Proven,
    /// The fixnum guard, then the runtime call.
    Fixnum,
    /// The fixnum guard, then the double path, then the runtime call.
    Double,
}

impl NumericGuard {
    /// The guard of an operation whose operands are `proven` fixnums or of
    /// which one is a `known_double`.
    pub(crate) fn new(proven: bool, known_double: bool) -> Self {
        match (proven, known_double) {
            (true, _) => Self::Proven,
            (false, true) => Self::Double,
            (false, false) => Self::Fixnum,
        }
    }
}

/// Whether `ast` is a double literal, which makes a comparison take the
/// double path ([`NumericGuard::Double`]).
pub(crate) fn is_double_literal(ast: &Ast) -> bool {
    matches!(ast, Ast::Float(_))
}

/// Whether `ast` is statically a double as the JVM's compiler infers a
/// primitive `double` (#1473): a double literal, or `+`, `-`, `*`, `/`,
/// `inc` or `dec` with such an operand, whose result is always a double. A
/// local is not one on the direct path, even when bound to one.
pub(crate) fn is_static_double(ast: &Ast) -> bool {
    match ast {
        Ast::Float(_) => true,
        Ast::Call {
            callee: Callee::Prim(prim),
            args,
            ..
        } => {
            let arithmetic = [
                Prim::Add,
                Prim::Sub,
                Prim::Mul,
                Prim::Div,
                Prim::Inc,
                Prim::Dec,
            ];
            arithmetic.contains(prim) && args.iter().any(is_static_double)
        }
        _ => false,
    }
}

/// The ordered double condition of the fixnum ordering `cc`; `None` for
/// equality, whose category rule (`(= 1 1.0)` is false) keeps the runtime
/// call.
pub(crate) fn double_condition(cc: IntCC) -> Option<FloatCC> {
    Some(match cc {
        IntCC::SignedLessThan => FloatCC::LessThan,
        IntCC::SignedLessThanOrEqual => FloatCC::LessThanOrEqual,
        IntCC::SignedGreaterThan => FloatCC::GreaterThan,
        IntCC::SignedGreaterThanOrEqual => FloatCC::GreaterThanOrEqual,
        _ => return None,
    })
}

impl FnGen<'_> {
    /// From the current block, the boxed result of `op` on the tagged `a`
    /// and `b` as doubles, branching to `call` for the cases of the module
    /// documentation. Counts one inline double operation.
    ///
    /// INVARIANT: the current block runs only when `a` and `b` are not both
    /// fixnums, as after a failed fixnum guard; the caller seals `call`.
    pub(crate) fn double_arith(
        &mut self,
        op: DoubleArith,
        (a, b): (CValue, CValue),
        call: Block,
    ) -> CValue {
        let (x, y) = self.double_operands(a, b, call);
        let result = match op {
            DoubleArith::Add => self.builder.ins().fadd(x, y),
            DoubleArith::Sub => self.builder.ins().fsub(x, y),
            DoubleArith::Mul => self.builder.ins().fmul(x, y),
            DoubleArith::Div => {
                self.nonzero_divisor(y, call);
                self.builder.ins().fdiv(x, y)
            }
            DoubleArith::StaticDiv => self.builder.ins().fdiv(x, y),
        };
        let bits = self.builder.ins().bitcast(types::I64, M::new(), result);
        self.float_box_values(bits)
    }

    /// From the current block, the `i8` flag of the ordered comparison `cc`
    /// of the tagged `a` and `b` as doubles, branching to `call` for the
    /// cases of the module documentation. Counts one inline double
    /// operation. INVARIANT: as for [`FnGen::double_arith`].
    pub(crate) fn double_order(
        &mut self,
        cc: FloatCC,
        (a, b): (CValue, CValue),
        call: Block,
    ) -> CValue {
        let (x, y) = self.double_operands(a, b, call);
        self.builder.ins().fcmp(cc, x, y)
    }

    /// Emits the fixnum guard of `guard` on the tagged `a` and `b`, leaving a
    /// new fast block current, sealed: a failed guard branches to `slow`,
    /// or, for [`NumericGuard::Double`], to the returned block of the double
    /// path. Emits nothing for [`NumericGuard::Proven`].
    pub(crate) fn guard_fixnums(
        &mut self,
        guard: NumericGuard,
        operands: (CValue, CValue),
        slow: Block,
    ) -> Option<Block> {
        match guard {
            NumericGuard::Proven => None,
            NumericGuard::Fixnum => {
                self.fixnum_guard_to(operands, slow);
                None
            }
            NumericGuard::Double => Some(self.fixnum_guard_or_doubles(operands)),
        }
    }

    /// Branches to a new fast block, left current and sealed, when the
    /// tagged `a` and `b` are both fixnums, else to the returned block of
    /// the double path, which [`FnGen::enter_doubles`] enters.
    pub(crate) fn fixnum_guard_or_doubles(&mut self, (a, b): (CValue, CValue)) -> Block {
        let doubles = self.builder.create_block();
        self.fixnum_guard_to((a, b), doubles);
        doubles
    }

    /// Branches to a new fast block, left current and sealed, when the
    /// tagged `a` and `b` are both fixnums, else to `failed`.
    pub(crate) fn fixnum_guard_to(&mut self, (a, b): (CValue, CValue), failed: Block) {
        let both = self.fix_both_guard(a, b);
        let fast = self.builder.create_block();
        self.builder.ins().brif(both, fast, &[], failed, &[]);
        self.builder.switch_to_block(fast);
        self.builder.seal_block(fast);
    }

    /// Makes `doubles`, whose only predecessor is the failed fixnum guard,
    /// the current block, sealed.
    pub(crate) fn enter_doubles(&mut self, doubles: Block) {
        self.builder.switch_to_block(doubles);
        self.builder.seal_block(doubles);
    }

    /// Ends the current block, which a failed fixnum guard of `op` on the
    /// tagged `a` and `b` enters: jumps to `merge` with the double result,
    /// or to `call`, the runtime call, for the cases of the module
    /// documentation.
    pub(crate) fn double_arith_into(
        &mut self,
        op: DoubleArith,
        operands: (CValue, CValue),
        (merge, call): (Block, Block),
    ) {
        let result = self.double_arith(op, operands, call);
        self.builder.ins().jump(merge, &[result.into()]);
    }

    /// As [`FnGen::double_arith_into`] for the fixnum comparison `cc`,
    /// jumping to `merge` with `true` or `false`; equality jumps to `call`.
    pub(crate) fn double_order_into(
        &mut self,
        cc: IntCC,
        operands: (CValue, CValue),
        (merge, call): (Block, Block),
    ) {
        let Some(condition) = double_condition(cc) else {
            self.builder.ins().jump(call, &[]);
            return;
        };
        let holds = self.double_order(condition, operands, call);
        let truth = self.builder.ins().iconst(types::I64, TRUEV);
        let falsehood = self.builder.ins().iconst(types::I64, FALSEV);
        let result = self.builder.ins().select(holds, truth, falsehood);
        self.builder.ins().jump(merge, &[result.into()]);
    }

    /// `(/ a b)` of the tagged `a` and `b` as `division` describes: the
    /// call of `cljn_div`, which divides exact numbers exactly, or of
    /// `cljn_div_double`, preceded by the double path.
    ///
    /// GC: the caller keeps `a` and `b` rooted as for the call.
    pub(crate) fn div_values(&mut self, (a, b): (CValue, CValue), division: Division) -> CValue {
        let (op, slow) = match division {
            Division::Generic => return self.call2(self.rt.div, a, b),
            Division::MayBeDouble => (DoubleArith::Div, self.rt.div),
            Division::StaticDouble => (DoubleArith::StaticDiv, self.rt.div_double),
        };
        let (doubles, call, merge) = (
            self.builder.create_block(),
            self.builder.create_block(),
            self.builder.create_block(),
        );
        self.builder.append_block_param(merge, types::I64);
        let fixnums = self.fix_both_guard(a, b);
        self.builder.ins().brif(fixnums, call, &[], doubles, &[]);
        self.builder.switch_to_block(doubles);
        self.builder.seal_block(doubles);
        self.double_arith_into(op, (a, b), (merge, call));
        self.builder.switch_to_block(call);
        self.builder.seal_block(call);
        self.store_slow_path_roots();
        let general = self.call2(slow, a, b);
        self.builder.ins().jump(merge, &[general.into()]);
        self.builder.switch_to_block(merge);
        self.builder.seal_block(merge);
        self.builder.block_params(merge)[0]
    }

    /// Both operands as `f64`, branching to `call` when either is neither a
    /// fixnum nor a boxed double. A constant fixnum converts at compile
    /// time, and then the other operand, which is not a fixnum here, is
    /// read as a boxed double without a fixnum test.
    fn double_operands(&mut self, a: CValue, b: CValue, call: Block) -> (CValue, CValue) {
        self.stats.borrow_mut().inline_double_operations += 1;
        match (self.fixnum_constant(a), self.fixnum_constant(b)) {
            (Some(x), _) => {
                let y = self.boxed_double(b, call);
                (self.builder.ins().f64const(x), y)
            }
            (_, Some(y)) => {
                let x = self.boxed_double(a, call);
                (x, self.builder.ins().f64const(y))
            }
            _ => {
                let x = self.double_of(a, call);
                let y = self.double_of(b, call);
                (x, y)
            }
        }
    }

    /// The double of `value` when it is a constant fixnum.
    fn fixnum_constant(&self, value: CValue) -> Option<f64> {
        let constant = self.constant_of(value).filter(|word| word & 1 == 1)?;
        Some((constant >> 1) as f64)
    }

    /// The tagged `value` as an `f64`: a fixnum converted, a boxed double
    /// read; branches to `call` for any other value.
    pub(crate) fn double_of(&mut self, value: CValue, call: Block) -> CValue {
        let fixnum = self.builder.create_block();
        let object = self.builder.create_block();
        let done = self.builder.create_block();
        self.builder.append_block_param(done, types::F64);
        let is_fixnum = self.fix_guard(value);
        self.builder.ins().brif(is_fixnum, fixnum, &[], object, &[]);
        self.builder.switch_to_block(fixnum);
        self.builder.seal_block(fixnum);
        let raw = self.builder.ins().sshr_imm_s(value, 1);
        let converted = self.builder.ins().fcvt_from_sint(types::F64, raw);
        self.builder.ins().jump(done, &[converted.into()]);
        self.builder.switch_to_block(object);
        self.builder.seal_block(object);
        let read = self.boxed_double(value, call);
        self.builder.ins().jump(done, &[read.into()]);
        self.builder.switch_to_block(done);
        self.builder.seal_block(done);
        self.builder.block_params(done)[0]
    }

    /// The double of the boxed double `value`, branching to `call` when
    /// `value` is not an aligned non-null pointer to a `Float`.
    fn boxed_double(&mut self, value: CValue, call: Block) -> CValue {
        let header = self.builder.create_block();
        let float = self.builder.create_block();
        // Reading the type byte is safe only for an aligned non-null pointer.
        let low3 = self.builder.ins().band_imm_s(value, 7);
        let aligned = self.builder.ins().icmp_imm_s(IntCC::Equal, low3, 0);
        let nonzero = self.builder.ins().icmp_imm_s(IntCC::NotEqual, value, 0);
        let pointer = self.builder.ins().band(aligned, nonzero);
        self.builder.ins().brif(pointer, header, &[], call, &[]);
        self.builder.switch_to_block(header);
        self.builder.seal_block(header);
        let ty = self
            .builder
            .ins()
            .uload8(types::I64, M::trusted(), value, 0);
        let is_float = self.builder.ins().icmp_imm_s(IntCC::Equal, ty, T_FLOAT);
        self.builder.ins().brif(is_float, float, &[], call, &[]);
        self.builder.switch_to_block(float);
        self.builder.seal_block(float);
        self.builder
            .ins()
            .load(types::F64, M::trusted(), value, FLOAT_VALUE)
    }

    /// Branches to `call` when the double divisor `y` is zero, for which
    /// `cljn_div` throws; continues in a new block otherwise.
    fn nonzero_divisor(&mut self, y: CValue, call: Block) {
        let divide = self.builder.create_block();
        let zero = self.builder.ins().f64const(0.0);
        let is_zero = self.builder.ins().fcmp(FloatCC::Equal, y, zero);
        self.builder.ins().brif(is_zero, call, &[], divide, &[]);
        self.builder.switch_to_block(divide);
        self.builder.seal_block(divide);
    }
}
