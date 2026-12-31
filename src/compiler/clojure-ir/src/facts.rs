//! The value facts of the SCCP analysis (#1163): type × fixnum interval ×
//! desired representation.
//!
//! A [`Fact`] says what a value may be on every path that reaches its use:
//!
//! - a [`TypeSet`], a set of value classes (`nil`, `false`, `true`, fixnum,
//!   double, character, persistent vector, map or record, host object, and any
//!   other value). The empty set is the bottom of the lattice, the set of every
//!   class is `Unknown`;
//! - an [`Interval`] that bounds the value when it is a fixnum. It says nothing
//!   about the other classes of the set.
//!
//! The join of two facts is the union of their sets and the hull of their
//! intervals, so it only grows. A set has ten classes and an interval widens to
//! the fixnum range ([`Interval::widen`]), so every ascending chain is finite:
//! the analysis terminates. The desired representation of a value follows from
//! its set ([`Fact::desired_representation`]).
//!
//! INVARIANT: the facts are conservative. A value may only be one of the
//! classes of its set, and a fixnum value lies in the interval.

/// Smallest fixnum. ABI: matches FIXNUM_MIN in runtime/00_types.c.
pub const FIXNUM_MIN: i64 = -(1_i64 << 62);
/// Largest fixnum. ABI: matches FIXNUM_MAX in runtime/00_types.c.
pub const FIXNUM_MAX: i64 = (1_i64 << 62) - 1;

/// A set of value classes, one bit per class.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct TypeSet(u16);

impl TypeSet {
    /// No value: the bottom of the lattice.
    pub const EMPTY: Self = Self(0);
    /// `nil`.
    pub const NIL: Self = Self(1 << 0);
    /// `false`.
    pub const FALSE: Self = Self(1 << 1);
    /// `true`.
    pub const TRUE: Self = Self(1 << 2);
    /// A fixnum: a tagged 62-bit integer.
    pub const FIXNUM: Self = Self(1 << 3);
    /// A boxed double.
    pub const DOUBLE: Self = Self(1 << 4);
    /// A character immediate.
    pub const CHAR: Self = Self(1 << 5);
    /// A persistent vector, the objects of `TypeTestKind::PersistentVector`.
    pub const VECTOR: Self = Self(1 << 6);
    /// A map or a record, the objects of `TypeTestKind::Map`.
    pub const MAP: Self = Self(1 << 7);
    /// A host object, the objects of `TypeTestKind::HostObject`.
    pub const HOST: Self = Self(1 << 8);
    /// Any other value, such as a boxed long, a big integer, a string or a
    /// function.
    pub const OTHER: Self = Self(1 << 9);
    /// Either boolean.
    pub const BOOLEAN: Self = Self(Self::FALSE.0 | Self::TRUE.0);
    /// The values that test false: `nil` and `false`.
    pub const FALSY: Self = Self(Self::NIL.0 | Self::FALSE.0);
    /// Any number: the result of checked arithmetic on unknown numbers.
    pub const NUMBER: Self = Self(Self::FIXNUM.0 | Self::DOUBLE.0 | Self::OTHER.0);
    /// The heap objects: what a `HeapReference` may be.
    pub const HEAP: Self =
        Self(Self::DOUBLE.0 | Self::VECTOR.0 | Self::MAP.0 | Self::HOST.0 | Self::OTHER.0);
    /// Every value: `Unknown`.
    pub const UNKNOWN: Self = Self((1 << 10) - 1);

    /// The union of `self` and `other`.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// The classes of both `self` and `other`.
    pub const fn intersection(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    /// The classes of `self` that are not in `other`.
    pub const fn difference(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    /// Whether every class of `self` is in `other`.
    pub const fn is_subset(self, other: Self) -> bool {
        self.0 & !other.0 == 0
    }

    /// Whether `self` has no class.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// A closed interval of fixnums, `lo <= hi`.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Interval {
    /// Smallest value.
    pub lo: i64,
    /// Largest value.
    pub hi: i64,
}

impl Interval {
    /// Every fixnum.
    pub const FULL: Self = Self {
        lo: FIXNUM_MIN,
        hi: FIXNUM_MAX,
    };

    /// The interval of the single fixnum `value`.
    pub const fn exact(value: i64) -> Self {
        Self {
            lo: value,
            hi: value,
        }
    }

    /// The smallest interval that holds `self` and `other`.
    pub fn hull(self, other: Self) -> Self {
        Self {
            lo: self.lo.min(other.lo),
            hi: self.hi.max(other.hi),
        }
    }

    /// `next`, the new bound of a value that was `self`, with each bound that
    /// moved pushed to the end of the fixnum range, so that a loop counter
    /// stops growing one step at a time.
    pub fn widen(self, next: Self) -> Self {
        Self {
            lo: if next.lo < self.lo {
                FIXNUM_MIN
            } else {
                next.lo
            },
            hi: if next.hi > self.hi {
                FIXNUM_MAX
            } else {
                next.hi
            },
        }
    }

    /// The common part of `self` and `other`; `None` when they are disjoint.
    pub fn meet(self, other: Self) -> Option<Self> {
        let interval = Self {
            lo: self.lo.max(other.lo),
            hi: self.hi.min(other.hi),
        };
        (interval.lo <= interval.hi).then_some(interval)
    }

    /// The interval of `lo..=hi` when both bounds are fixnums; `None` when
    /// the range leaves the fixnum range, as an overflowing sum does.
    pub fn checked(lo: i128, hi: i128) -> Option<Self> {
        let fits = |value: i128| (i128::from(FIXNUM_MIN)..=i128::from(FIXNUM_MAX)).contains(&value);
        (fits(lo) && fits(hi)).then_some(Self {
            lo: lo as i64,
            hi: hi as i64,
        })
    }

    /// The single fixnum of the interval, when it has one.
    pub fn constant(self) -> Option<i64> {
        (self.lo == self.hi).then_some(self.lo)
    }
}

/// The representation a consumer may give a value of a fact.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DesiredRepresentation {
    /// A tagged value of more than one class.
    TaggedValue,
    /// Always a fixnum: tag checks may go.
    FixnumRaw,
    /// Always a double.
    DoubleRaw,
    /// Always a boolean, which a branch may test as a flag.
    CondFlag,
}

/// What a value may be: classes and, for a fixnum, its interval.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Fact {
    /// The classes the value may have.
    pub types: TypeSet,
    /// Bounds of the value when it is a fixnum.
    pub range: Interval,
}

impl Fact {
    /// Any value.
    pub const UNKNOWN: Self = Self::of(TypeSet::UNKNOWN);

    /// A value of `types`, any fixnum when `types` has fixnums.
    pub const fn of(types: TypeSet) -> Self {
        Self {
            types,
            range: Interval::FULL,
        }
    }

    /// The fixnum `value`.
    pub const fn fixnum(value: i64) -> Self {
        Self::fixnum_in(Interval::exact(value))
    }

    /// A fixnum of `range`.
    pub const fn fixnum_in(range: Interval) -> Self {
        Self {
            types: TypeSet::FIXNUM,
            range,
        }
    }

    /// The boolean `value`.
    pub const fn boolean(value: bool) -> Self {
        Self::of(if value { TypeSet::TRUE } else { TypeSet::FALSE })
    }

    /// The join of `self` and `other`: a fact that holds for either.
    pub fn join(self, other: Self) -> Self {
        let range = match (self.has_fixnum(), other.has_fixnum()) {
            (true, true) => self.range.hull(other.range),
            (true, false) => self.range,
            (false, true) => other.range,
            (false, false) => Interval::FULL,
        };
        Self {
            types: self.types.union(other.types),
            range,
        }
    }

    /// Whether `self` holds for every value `other` holds for: a fact never
    /// moves down the lattice.
    pub fn includes(self, other: Self) -> bool {
        other.types.is_subset(self.types)
            && (!other.has_fixnum()
                || (self.range.lo <= other.range.lo && other.range.hi <= self.range.hi))
    }

    /// `self` restricted to `types`. INVARIANT: a fact without fixnums keeps
    /// the full interval, so equal facts compare equal.
    pub fn restrict(self, types: TypeSet) -> Self {
        let types = self.types.intersection(types);
        let range = if types.intersection(TypeSet::FIXNUM).is_empty() {
            Interval::FULL
        } else {
            self.range
        };
        Self { types, range }
    }

    /// `self` with its fixnums restricted to `range`; without fixnums when
    /// none lies in it.
    pub fn bound(self, range: Interval) -> Self {
        match self.range.meet(range) {
            Some(range) => Self { range, ..self },
            None => self.restrict(TypeSet::UNKNOWN.difference(TypeSet::FIXNUM)),
        }
    }

    /// Whether the value may be a fixnum.
    pub fn has_fixnum(self) -> bool {
        !self.types.intersection(TypeSet::FIXNUM).is_empty()
    }

    /// Whether the value is always a fixnum.
    pub fn is_fixnum(self) -> bool {
        self.types == TypeSet::FIXNUM
    }

    /// The truth of the value when it is known: `Some(false)` for `nil` and
    /// `false`, `Some(true)` for any other class.
    pub fn truth(self) -> Option<bool> {
        if self.types.is_empty() {
            None
        } else if self.types.is_subset(TypeSet::FALSY) {
            Some(false)
        } else if self.types.intersection(TypeSet::FALSY).is_empty() {
            Some(true)
        } else {
            None
        }
    }

    /// The representation a consumer may give the value.
    pub fn desired_representation(self) -> DesiredRepresentation {
        if self.is_fixnum() {
            DesiredRepresentation::FixnumRaw
        } else if self.types == TypeSet::DOUBLE {
            DesiredRepresentation::DoubleRaw
        } else if !self.types.is_empty() && self.types.is_subset(TypeSet::BOOLEAN) {
            DesiredRepresentation::CondFlag
        } else {
            DesiredRepresentation::TaggedValue
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/facts/mod.rs"]
mod tests;
