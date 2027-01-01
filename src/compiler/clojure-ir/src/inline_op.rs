//! Primitives whose final lowering has an inline fast path in front of their
//! runtime call (#1456, D66).
//!
//! The direct path computes these inline when the operands allow it:
//! fixnum division, extremum and wrapping increment, the count and the index
//! read of a vector, and the zero test of an immediate. The IR passes add the
//! index read of a proven vector, which the direct path never emits. An
//! [`InstructionKind::InlineCall`](crate::InstructionKind::InlineCall) of one
//! keeps the runtime call of [`InlineOp::slow_symbol`] as its slow path, which
//! owns the exact result or exception for every other operand.

/// A primitive with an inline fast path and a runtime slow path.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum InlineOp {
    /// `(unchecked-inc x)`: wraps on overflow.
    UncheckedInc,
    /// `(quot x y)`.
    Quot,
    /// `(mod x y)`.
    Mod,
    /// `(quot x d)` with `d` a positive power-of-two literal.
    QuotByPowerOfTwo(i64),
    /// `(mod x d)` with `d` a positive power-of-two literal.
    ModByPowerOfTwo(i64),
    /// `(max x y)`.
    Max,
    /// `(min x y)`.
    Min,
    /// `(count coll)`: the count field of a vector.
    Count,
    /// `(nth coll index)`: an in-range read of a vector or an ASCII string.
    Nth,
    /// `(nth v index)` of a `v` that the facts prove a persistent vector
    /// (#1532): the read tests neither the pointer nor the type of `v`. With
    /// `proven_index`, the facts also prove the index a fixnum, and its tag is
    /// not tested either. [`crate::verify_facts`] checks both proofs.
    VectorNth {
        /// Whether the index is a proven fixnum.
        proven_index: bool,
    },
    /// `(zero? x)` of an immediate.
    IsZero,
}

impl InlineOp {
    /// The runtime symbol of the slow path.
    pub fn slow_symbol(self) -> &'static str {
        match self {
            Self::UncheckedInc => "cljn_unchecked_inc",
            Self::Quot | Self::QuotByPowerOfTwo(_) => "cljn_quot",
            Self::Mod | Self::ModByPowerOfTwo(_) => "cljn_mod",
            Self::Max => "cljn_max2",
            Self::Min => "cljn_min2",
            Self::Count => "cljn_count",
            Self::Nth | Self::VectorNth { .. } => "cljn_nth",
            Self::IsZero => "cljn_zerop",
        }
    }

    /// The argument count.
    pub fn arity(self) -> usize {
        match self {
            Self::UncheckedInc | Self::Count | Self::IsZero => 1,
            _ => 2,
        }
    }

    /// The mnemonic of the printed IR, with the divisor of a power-of-two
    /// division.
    pub fn mnemonic(self) -> String {
        let name = match self {
            Self::QuotByPowerOfTwo(divisor) => return format!("quot.pow2({divisor})"),
            Self::ModByPowerOfTwo(divisor) => return format!("mod.pow2({divisor})"),
            Self::UncheckedInc => "unchecked-inc",
            Self::Quot => "quot",
            Self::Mod => "mod",
            Self::Max => "max",
            Self::Min => "min",
            Self::Count => "count",
            Self::Nth => "nth",
            Self::VectorNth {
                proven_index: false,
            } => "nth.vector",
            Self::VectorNth { proven_index: true } => "nth.vector.fixnum",
            Self::IsZero => "zero?",
        };
        name.to_owned()
    }

    /// The divisor of a power-of-two division, when `divisor` is a positive
    /// power of two; the plain `quot` or `mod` otherwise.
    pub fn division(quot: bool, divisor: Option<i64>) -> Self {
        let power = divisor.filter(|divisor| *divisor > 0 && divisor.count_ones() == 1);
        match (quot, power) {
            (true, Some(divisor)) => Self::QuotByPowerOfTwo(divisor),
            (false, Some(divisor)) => Self::ModByPowerOfTwo(divisor),
            (true, None) => Self::Quot,
            (false, None) => Self::Mod,
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/inline_op/mod.rs"]
mod tests;
