//! Unit tests for facts.rs: the type × interval lattice (#1163).

use super::*;

/// A sample of facts across the lattice, for the algebraic laws.
fn samples() -> Vec<Fact> {
    vec![
        Fact::of(TypeSet::EMPTY),
        Fact::fixnum(0),
        Fact::fixnum(-5),
        Fact::fixnum_in(Interval { lo: 1, hi: 10 }),
        Fact::boolean(true),
        Fact::boolean(false),
        Fact::of(TypeSet::NIL),
        Fact::of(TypeSet::DOUBLE),
        Fact::of(TypeSet::HEAP),
        Fact::of(TypeSet::FIXNUM.union(TypeSet::OTHER)),
        Fact::UNKNOWN,
    ]
}

/// The join is commutative, idempotent and associative, and its result holds
/// for both inputs: an upper bound that never moves down the lattice.
#[test]
fn the_join_is_an_upper_bound_with_the_laws_of_a_semilattice() {
    let facts = samples();
    for &a in &facts {
        assert_eq!(a.join(a), a);
        for &b in &facts {
            let joined = a.join(b);
            assert_eq!(joined, b.join(a), "{a:?} ⊔ {b:?}");
            assert!(joined.includes(a) && joined.includes(b), "{a:?} ⊔ {b:?}");
            for &c in &facts {
                assert_eq!(a.join(b).join(c), a.join(b.join(c)));
            }
        }
    }
}

/// The join is monotone: a larger input never gives a smaller result.
#[test]
fn the_join_is_monotone() {
    let facts = samples();
    for &a in &facts {
        for &b in &facts {
            for &c in &facts {
                if b.includes(a) {
                    assert!(b.join(c).includes(a.join(c)), "{a:?} ⊑ {b:?}, {c:?}");
                }
            }
        }
    }
}

/// A fixnum interval that grows by one each step reaches the fixnum range in
/// one widening, so a loop counter's chain is finite.
#[test]
fn widening_ends_an_ascending_chain_of_intervals() {
    let mut range = Interval::exact(0);
    let mut steps = 0;
    loop {
        let grown = range.hull(Interval {
            lo: range.lo,
            hi: range.hi.saturating_add(1).min(FIXNUM_MAX),
        });
        let next = range.widen(grown);
        if next == range {
            break;
        }
        range = next;
        steps += 1;
        assert!(steps <= 2, "{range:?}");
    }
    assert_eq!(
        range,
        Interval {
            lo: 0,
            hi: FIXNUM_MAX
        }
    );
}

/// Truth: `nil` and `false` are falsy, every other class truthy, and a set of
/// both kinds has no known truth.
#[test]
fn the_truth_of_a_fact_follows_its_classes() {
    assert_eq!(Fact::of(TypeSet::FALSY).truth(), Some(false));
    assert_eq!(Fact::fixnum(0).truth(), Some(true));
    assert_eq!(
        Fact::of(TypeSet::VECTOR.union(TypeSet::TRUE)).truth(),
        Some(true)
    );
    assert_eq!(Fact::of(TypeSet::BOOLEAN).truth(), None);
    assert_eq!(Fact::of(TypeSet::EMPTY).truth(), None);
}

/// The desired representation follows the classes of the fact.
#[test]
fn the_desired_representation_follows_the_classes() {
    use DesiredRepresentation::*;
    assert_eq!(Fact::fixnum(3).desired_representation(), FixnumRaw);
    assert_eq!(
        Fact::of(TypeSet::DOUBLE).desired_representation(),
        DoubleRaw
    );
    assert_eq!(
        Fact::of(TypeSet::BOOLEAN).desired_representation(),
        CondFlag
    );
    assert_eq!(Fact::UNKNOWN.desired_representation(), TaggedValue);
}

/// Bounding keeps the fixnums in the range, and drops the fixnum class when
/// none is; a sum that leaves the fixnum range has no interval.
#[test]
fn bounds_and_checked_intervals_stay_in_the_fixnum_range() {
    let counter = Fact::fixnum_in(Interval { lo: 0, hi: 100 });
    assert_eq!(
        counter.bound(Interval { lo: 50, hi: 200 }).range,
        Interval { lo: 50, hi: 100 }
    );
    assert!(!counter.bound(Interval { lo: 101, hi: 200 }).has_fixnum());
    assert_eq!(Interval::checked(i128::from(FIXNUM_MAX) + 1, 0), None);
    assert_eq!(Interval::checked(-3, 3), Some(Interval { lo: -3, hi: 3 }));
}
