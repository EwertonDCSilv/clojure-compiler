//! Unit tests for ir_backend/stack_checks.rs: the fixed point of bounded
//! functions (#1167).

use super::{bounded, Calls, MAX_UNCHECKED_DEPTH};

/// A generic entry whose other calls are all quiet.
fn quiet(callees: &[usize]) -> Calls {
    Calls {
        generated: callees.iter().copied().collect(),
        quiet: true,
        private: false,
    }
}

/// A generic entry that also calls unknown code.
fn loud(callees: &[usize]) -> Calls {
    Calls {
        quiet: false,
        ..quiet(callees)
    }
}

/// `calls` of a private entry.
fn private(calls: Calls) -> Calls {
    Calls {
        private: true,
        ..calls
    }
}

/// A function that calls only the runtime, and the chain of callers above
/// it, in any index order, are bounded.
#[test]
fn a_leaf_and_the_chain_above_it_are_bounded() {
    let graph = [quiet(&[1]), quiet(&[2]), quiet(&[]), quiet(&[0, 2])];
    assert_eq!(bounded(&graph), [true; 4]);
}

/// A function that calls unknown code, its callers, direct and mutual
/// recursion, and a caller of a cycle are not bounded; a bounded callee of
/// them still is.
#[test]
fn unknown_calls_and_cycles_are_not_bounded() {
    let graph = [
        loud(&[]),
        quiet(&[0]),
        quiet(&[2]),
        quiet(&[4]),
        quiet(&[3, 5]),
        quiet(&[]),
        quiet(&[3]),
    ];
    assert_eq!(
        bounded(&graph),
        [false, false, false, false, false, true, false]
    );
}

/// A chain of `MAX_UNCHECKED_DEPTH` calls above a leaf is bounded; one more
/// caller is not, nor the callers above it.
#[test]
fn a_chain_deeper_than_the_limit_is_not_bounded() {
    let length = MAX_UNCHECKED_DEPTH + 3;
    let graph: Vec<_> = (0..length)
        .map(|index| {
            if index == 0 {
                quiet(&[])
            } else {
                quiet(&[index - 1])
            }
        })
        .collect();
    let expected: Vec<bool> = (0..length)
        .map(|index| index <= MAX_UNCHECKED_DEPTH)
        .collect();
    assert_eq!(bounded(&graph), expected);
}

/// A private entry that calls unknown code is bounded, and so is a private
/// caller of it; a generic caller of it is not, even when its own calls are
/// quiet, nor a private entry in a cycle.
#[test]
fn a_private_entry_is_bounded_whatever_it_calls_but_not_in_a_cycle() {
    let graph = [
        private(loud(&[])),
        private(loud(&[0])),
        quiet(&[0]),
        private(loud(&[4])),
        private(quiet(&[3])),
        private(quiet(&[5])),
    ];
    assert_eq!(bounded(&graph), [true, true, false, false, false, false]);
}

/// A private entry whose calls are all quiet and reach strictly bounded
/// functions is strictly bounded too, so a generic caller of it is bounded.
#[test]
fn a_quiet_private_entry_keeps_its_generic_callers_bounded() {
    let graph = [quiet(&[1]), private(quiet(&[2])), quiet(&[])];
    assert_eq!(bounded(&graph), [true; 3]);
}
