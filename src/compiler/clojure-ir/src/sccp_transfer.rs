//! The transfer functions of the SCCP analysis (#1163): the fact of each
//! computed instruction from its operands' facts, and the refinement of a fact
//! along a branch edge. See [`crate::sccp`] for the analysis that applies them.
//!
//! INVARIANT: every function here is monotone: a larger operand fact never
//! gives a smaller result, which the termination of the analysis needs.

use crate::facts::{Fact, Interval, TypeSet};
use crate::{BinaryOp, Constant, InstructionKind, Representation, TypeTestKind, UnaryOp, ValueId};

/// The fact a value of `representation` has when nothing else is known.
pub(crate) fn declared(representation: Option<Representation>) -> Fact {
    match representation {
        Some(Representation::FixnumTagged | Representation::FixnumUnboxed) => {
            Fact::of(TypeSet::FIXNUM)
        }
        Some(Representation::BooleanImmediate) => Fact::of(TypeSet::BOOLEAN),
        Some(Representation::NilImmediate) => Fact::of(TypeSet::NIL),
        Some(Representation::HeapReference | Representation::CallableTagged) => {
            Fact::of(TypeSet::HEAP)
        }
        _ => Fact::UNKNOWN,
    }
}

/// The classes a type test of `kind` accepts.
pub(crate) fn tested_classes(kind: TypeTestKind) -> TypeSet {
    match kind {
        TypeTestKind::PersistentVector => TypeSet::VECTOR,
        TypeTestKind::HostObject => TypeSet::HOST,
        TypeTestKind::Map => TypeSet::MAP,
        TypeTestKind::Fixnum => TypeSet::FIXNUM,
        TypeTestKind::Double => TypeSet::DOUBLE,
    }
}

/// Whether `kind` is one whose result fact the analysis computes from its
/// operands rather than from its declared representation.
pub(crate) fn is_computed(kind: &InstructionKind) -> bool {
    matches!(
        kind,
        InstructionKind::Copy(_)
            | InstructionKind::Unary { .. }
            | InstructionKind::Binary { .. }
            | InstructionKind::TypeTest { .. }
    )
}

/// The fact of `constant`.
pub(crate) fn constant_fact(constant: &Constant) -> Fact {
    match constant {
        Constant::Fixnum(value) => Fact::fixnum(*value),
        Constant::Boolean(value) => Fact::boolean(*value),
        Constant::Nil => Fact::of(TypeSet::NIL),
        Constant::Double(_) => Fact::of(TypeSet::DOUBLE),
    }
}

/// `fact` of a value known truthy (`truthy`) or falsy.
pub(crate) fn truth_refinement(fact: Fact, truthy: bool) -> Fact {
    if truthy {
        fact.restrict(TypeSet::UNKNOWN.difference(TypeSet::FALSY))
    } else {
        fact.restrict(TypeSet::FALSY)
    }
}

/// Which operand of a binary operation a value is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Side {
    Left,
    Right,
    Both,
}

impl Side {
    /// The side of `value` in an operation on `left` and `right`.
    pub(crate) fn of(value: ValueId, left: ValueId, right: ValueId) -> Option<Self> {
        match (value == left, value == right) {
            (true, true) => Some(Self::Both),
            (true, false) => Some(Self::Left),
            (false, true) => Some(Self::Right),
            (false, false) => None,
        }
    }
}

/// The fact of `side` of the comparison `op` on `operands`, given that it
/// answered `taken`. A numeric comparison throws on a non-number, so both
/// operands are numbers on either edge; a fixnum bound follows from a fixnum
/// operand on the other side.
pub(crate) fn comparison_refinement(
    op: BinaryOp,
    taken: bool,
    side: Side,
    operands: (Fact, Fact),
    fact: Fact,
) -> Fact {
    if side == Side::Both {
        return if op == BinaryOp::Equal {
            fact
        } else {
            fact.restrict(TypeSet::NUMBER)
        };
    }
    let (other, left) = match side {
        Side::Left => (operands.1, true),
        _ => (operands.0, false),
    };
    match op {
        BinaryOp::Equal if taken && other.is_fixnum() => fact
            .restrict(TypeSet::FIXNUM.union(TypeSet::OTHER))
            .bound(other.range),
        BinaryOp::Equal => fact,
        BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul => fact,
        _ => {
            let number = fact.restrict(TypeSet::NUMBER);
            if !other.is_fixnum() {
                return number;
            }
            number.bound(order_bound(op, taken, left, other.range))
        }
    }
}

/// The fixnum bound of one side of the ordering `op` that answered `taken`:
/// of its left operand (`left`) or of its right one, whose other operand is a
/// fixnum of `other`.
fn order_bound(op: BinaryOp, taken: bool, left: bool, other: Interval) -> Interval {
    let (min, max) = (crate::facts::FIXNUM_MIN, crate::facts::FIXNUM_MAX);
    // The ordering that holds with the value on the left: `value REL other`.
    let relation = match (op, left) {
        (BinaryOp::LessThan, true) | (BinaryOp::GreaterThan, false) => BinaryOp::LessThan,
        (BinaryOp::LessThanOrEqual, true) | (BinaryOp::GreaterThanOrEqual, false) => {
            BinaryOp::LessThanOrEqual
        }
        (BinaryOp::GreaterThan, true) | (BinaryOp::LessThan, false) => BinaryOp::GreaterThan,
        _ => BinaryOp::GreaterThanOrEqual,
    };
    let relation = if taken { relation } else { negate(relation) };
    match relation {
        BinaryOp::LessThan => Interval {
            lo: min,
            hi: other.hi.saturating_sub(1).max(min),
        },
        BinaryOp::LessThanOrEqual => Interval {
            lo: min,
            hi: other.hi,
        },
        BinaryOp::GreaterThan => Interval {
            lo: other.lo.saturating_add(1).min(max),
            hi: max,
        },
        _ => Interval {
            lo: other.lo,
            hi: max,
        },
    }
}

/// The ordering that holds when `relation` does not.
fn negate(relation: BinaryOp) -> BinaryOp {
    match relation {
        BinaryOp::LessThan => BinaryOp::GreaterThanOrEqual,
        BinaryOp::LessThanOrEqual => BinaryOp::GreaterThan,
        BinaryOp::GreaterThan => BinaryOp::LessThanOrEqual,
        _ => BinaryOp::LessThan,
    }
}

/// The fact of `op` on an operand of `fact`.
pub(crate) fn unary(op: UnaryOp, fact: Fact) -> Fact {
    match op {
        UnaryOp::Not => match fact.truth() {
            Some(truth) => Fact::boolean(!truth),
            None => Fact::of(TypeSet::BOOLEAN),
        },
        UnaryOp::Inc => arithmetic(BinaryOp::Add, fact, Fact::fixnum(1)),
        UnaryOp::Dec => arithmetic(BinaryOp::Sub, fact, Fact::fixnum(1)),
    }
}

/// The fact of `op` on operands of `left` and `right`.
pub(crate) fn binary(op: BinaryOp, left: Fact, right: Fact) -> Fact {
    match op {
        BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul => arithmetic(op, left, right),
        _ => comparison(op, left, right),
    }
}

/// Checked arithmetic: a fixnum when both operands are fixnums and the
/// interval of the result stays in the fixnum range; otherwise any number,
/// such as the boxed long of an overflowing sum or a double. A non-number
/// throws.
fn arithmetic(op: BinaryOp, left: Fact, right: Fact) -> Fact {
    if left.types.is_empty() || right.types.is_empty() {
        return Fact::of(TypeSet::EMPTY);
    }
    if !(left.is_fixnum() && right.is_fixnum()) {
        return Fact::of(TypeSet::NUMBER);
    }
    let (a, b) = (left.range, right.range);
    let (lo, hi) = match op {
        BinaryOp::Add => (
            i128::from(a.lo) + i128::from(b.lo),
            i128::from(a.hi) + i128::from(b.hi),
        ),
        BinaryOp::Sub => (
            i128::from(a.lo) - i128::from(b.hi),
            i128::from(a.hi) - i128::from(b.lo),
        ),
        _ => product_bounds(a, b),
    };
    match Interval::checked(lo, hi) {
        Some(range) => Fact::fixnum_in(range),
        None => Fact::of(TypeSet::FIXNUM.union(TypeSet::OTHER)),
    }
}

/// The bounds of the product of a value of `a` and one of `b`.
fn product_bounds(a: Interval, b: Interval) -> (i128, i128) {
    let corners = [
        i128::from(a.lo) * i128::from(b.lo),
        i128::from(a.lo) * i128::from(b.hi),
        i128::from(a.hi) * i128::from(b.lo),
        i128::from(a.hi) * i128::from(b.hi),
    ];
    let lo = corners.iter().copied().min().unwrap_or(0);
    let hi = corners.iter().copied().max().unwrap_or(0);
    (lo, hi)
}

/// A comparison: a boolean, known when both operands are fixnums whose
/// intervals decide it.
fn comparison(op: BinaryOp, left: Fact, right: Fact) -> Fact {
    if !(left.is_fixnum() && right.is_fixnum()) {
        return Fact::of(TypeSet::BOOLEAN);
    }
    let (a, b) = (left.range, right.range);
    let decided = match op {
        BinaryOp::LessThan => decide(a.hi < b.lo, a.lo >= b.hi),
        BinaryOp::LessThanOrEqual => decide(a.hi <= b.lo, a.lo > b.hi),
        BinaryOp::GreaterThan => decide(a.lo > b.hi, a.hi <= b.lo),
        BinaryOp::GreaterThanOrEqual => decide(a.lo >= b.hi, a.hi < b.lo),
        _ => decide(
            a.constant().is_some() && a.constant() == b.constant(),
            a.meet(b).is_none(),
        ),
    };
    decided.map_or(Fact::of(TypeSet::BOOLEAN), Fact::boolean)
}

/// `Some(true)` when `always` holds, `Some(false)` when `never` does.
fn decide(always: bool, never: bool) -> Option<bool> {
    if always {
        Some(true)
    } else if never {
        Some(false)
    } else {
        None
    }
}

/// A type test of `classes` on a value of `fact`.
pub(crate) fn type_test(classes: TypeSet, fact: Fact) -> Fact {
    if fact.types.is_subset(classes) && !fact.types.is_empty() {
        Fact::boolean(true)
    } else if fact.types.intersection(classes).is_empty() {
        Fact::boolean(false)
    } else {
        Fact::of(TypeSet::BOOLEAN)
    }
}
