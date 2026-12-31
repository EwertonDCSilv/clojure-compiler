//! Operations on unboxed doubles (#1488).
//!
//! A value of [`Representation::DoubleUnboxed`](crate::Representation) is an
//! IEEE-754 double in a register, legal only inside a function. The
//! instructions of this module compute on such values without a box:
//! [`InstructionKind::DoubleArith`](crate::InstructionKind::DoubleArith) and
//! [`InstructionKind::DoubleCompare`](crate::InstructionKind::DoubleCompare).
//! [`InstructionKind::DoubleUnbox`](crate::InstructionKind::DoubleUnbox) and
//! [`InstructionKind::DoubleBox`](crate::InstructionKind::DoubleBox) convert
//! at the boundary with tagged values.
//!
//! INVARIANT: each operation computes what the runtime's generic operation
//! computes when one operand is a double: `cljn_add` and its siblings convert
//! both operands with `num_to_double` and compute in double precision, so
//! converting the other operand first and then computing gives the same
//! double or the same exception.

/// An arithmetic operation of two unboxed doubles.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum DoubleOp {
    /// `+`, also `inc` with the constant `1.0`.
    Add,
    /// `-`, also `dec` with the constant `1.0`.
    Sub,
    /// `*`.
    Mul,
    /// `/` in IEEE 754: a zero divisor gives ##Inf, ##-Inf or ##NaN, as the
    /// JVM's `divide(double, double)` does (#1473).
    Div,
}

impl DoubleOp {
    /// The mnemonic of the printed IR.
    pub fn mnemonic(self) -> &'static str {
        match self {
            Self::Add => "fadd",
            Self::Sub => "fsub",
            Self::Mul => "fmul",
            Self::Div => "fdiv",
        }
    }
}

/// An ordered comparison of two unboxed doubles, false when either is NaN,
/// as C's comparisons in `cljn_lt` and its siblings are.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum DoubleCmp {
    /// `<`.
    LessThan,
    /// `<=`.
    LessThanOrEqual,
    /// `>`.
    GreaterThan,
    /// `>=`.
    GreaterThanOrEqual,
}

impl DoubleCmp {
    /// The mnemonic of the printed IR.
    pub fn mnemonic(self) -> &'static str {
        match self {
            Self::LessThan => "flt",
            Self::LessThanOrEqual => "fle",
            Self::GreaterThan => "fgt",
            Self::GreaterThanOrEqual => "fge",
        }
    }
}

/// The Clojure operator whose operand a
/// [`InstructionKind::DoubleUnbox`](crate::InstructionKind::DoubleUnbox)
/// converts: it names the operator in the exception of a non-number.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum NumberOperator {
    /// `+`.
    Add,
    /// `-`.
    Sub,
    /// `*`.
    Mul,
    /// `/`.
    Div,
    /// `inc`.
    Inc,
    /// `dec`.
    Dec,
    /// `<`.
    LessThan,
    /// `<=`.
    LessThanOrEqual,
    /// `>`.
    GreaterThan,
    /// `>=`.
    GreaterThanOrEqual,
    /// `double`, the coercion of a `^double` hint (#1530).
    Double,
}

impl NumberOperator {
    /// The operator as Clojure writes it.
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Sub => "-",
            Self::Mul => "*",
            Self::Div => "/",
            Self::Inc => "inc",
            Self::Dec => "dec",
            Self::LessThan => "<",
            Self::LessThanOrEqual => "<=",
            Self::GreaterThan => ">",
            Self::GreaterThanOrEqual => ">=",
            Self::Double => "double",
        }
    }

    /// The operator code that `cljn_number_double_bits` receives.
    ///
    /// ABI: the index of the operator in `number_operators` of
    /// runtime/80_core_operations.c.
    pub fn abi_code(self) -> i64 {
        match self {
            Self::Add => 0,
            Self::Sub => 1,
            Self::Mul => 2,
            Self::Div => 3,
            Self::Inc => 4,
            Self::Dec => 5,
            Self::LessThan => 6,
            Self::LessThanOrEqual => 7,
            Self::GreaterThan => 8,
            Self::GreaterThanOrEqual => 9,
            Self::Double => 10,
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/double_op/mod.rs"]
mod tests;
