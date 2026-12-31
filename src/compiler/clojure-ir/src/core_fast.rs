//! Compiled-core functions whose direct calls have an inline fast path
//! (#1160, #1380, #1386; in the IR since #1455, D65).
//!
//! A direct call to one of these arities becomes
//! [`InstructionKind::CoreFast`](crate::InstructionKind::CoreFast): the final
//! lowering computes the result inline when the operands allow it, and
//! otherwise makes the original call, which owns the core's exact result or
//! exception. The constant tests `some?`, `true?` and `false?` compare one
//! word for any value, so they never call; `next` reads the tail of a cons
//! cell (#1476).

/// A compiled-core function arity with an inline fast path.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum CoreFastOp {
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
    /// `(zero? x)`.
    Zero,
    /// `(even? x)`.
    Even,
    /// `(odd? x)`.
    Odd,
    /// `(integer? x)`: a fixnum is an integer.
    IsInteger,
    /// `(reduced? x)`: a fixnum is not a `Reduced`.
    IsReduced,
    /// `(some? x)`: `x` is not `nil`.
    IsSome,
    /// `(true? x)`: `x` is `true`.
    IsTrue,
    /// `(false? x)`: `x` is `false`.
    IsFalse,
    /// `(.charAt s i)` (`__cljn-host-charAt-1`): byte `i` of an ASCII string.
    CharAt,
    /// `(next coll)`: the tail of a cons cell whose tail is a cons cell or
    /// empty (#1476).
    Next,
}

impl CoreFastOp {
    /// The operation of a direct call to the function with linkage name
    /// `name` and `argc` arguments; `None` for any other function or arity.
    pub fn of(name: &str, argc: usize) -> Option<Self> {
        let op = Self::ALL
            .iter()
            .copied()
            .find(|op| name.strip_prefix("clojure_core__") == Some(op.core_name()))?;
        (op.arity() == argc).then_some(op)
    }

    /// Every operation, in declaration order.
    pub const ALL: [Self; 21] = [
        Self::BitAnd,
        Self::BitOr,
        Self::BitXor,
        Self::BitAndNot,
        Self::BitNot,
        Self::ShiftLeft,
        Self::ShiftRight,
        Self::UnsignedShiftRight,
        Self::Pos,
        Self::Neg,
        Self::NumEq,
        Self::Zero,
        Self::Even,
        Self::Odd,
        Self::IsInteger,
        Self::IsReduced,
        Self::IsSome,
        Self::IsTrue,
        Self::IsFalse,
        Self::CharAt,
        Self::Next,
    ];

    /// The name of the function in `clojure.core`, as the linkage name spells
    /// it after `clojure_core__`.
    pub fn core_name(self) -> &'static str {
        match self {
            Self::BitAnd => "bit-and",
            Self::BitOr => "bit-or",
            Self::BitXor => "bit-xor",
            Self::BitAndNot => "bit-and-not",
            Self::BitNot => "bit-not",
            Self::ShiftLeft => "bit-shift-left",
            Self::ShiftRight => "bit-shift-right",
            Self::UnsignedShiftRight => "unsigned-bit-shift-right",
            Self::Pos => "pos?",
            Self::Neg => "neg?",
            Self::NumEq => "==",
            Self::Zero => "zero?",
            Self::Even => "even?",
            Self::Odd => "odd?",
            Self::IsInteger => "integer?",
            Self::IsReduced => "reduced?",
            Self::IsSome => "some?",
            Self::IsTrue => "true?",
            Self::IsFalse => "false?",
            Self::CharAt => "__cljn-host-charAt-1",
            Self::Next => "next",
        }
    }

    /// The argument count of the arity with the fast path.
    pub fn arity(self) -> usize {
        match self {
            Self::BitAnd
            | Self::BitOr
            | Self::BitXor
            | Self::BitAndNot
            | Self::ShiftLeft
            | Self::ShiftRight
            | Self::UnsignedShiftRight
            | Self::NumEq
            | Self::CharAt => 2,
            _ => 1,
        }
    }

    /// Whether the operation never calls: `some?`, `true?` and `false?`
    /// compare one word for any value.
    pub fn is_pure(self) -> bool {
        matches!(self, Self::IsSome | Self::IsTrue | Self::IsFalse)
    }
}

#[cfg(test)]
#[path = "../tests/unit/core_fast/mod.rs"]
mod tests;
