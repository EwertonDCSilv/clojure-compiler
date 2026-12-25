//! Unit tests for stack_guard.rs: the interpreter stack budget.

use super::*;

/// Checks `guard` `depth` frames below the caller, each frame holding a buffer
/// so the depth is measurable.
#[inline(never)]
fn exhausted_at(guard: &StackGuard, depth: usize) -> bool {
    let padding = std::hint::black_box([0_u8; 256]);
    if depth == 0 {
        return guard.exhausted();
    }
    let result = exhausted_at(guard, depth - 1);
    std::hint::black_box(padding);
    result
}

#[test]
fn the_first_check_sets_the_base_and_passes() {
    let guard = StackGuard::new(0);
    assert!(!guard.exhausted());
}

#[test]
fn a_check_within_the_budget_passes() {
    let guard = StackGuard::new(DEFAULT_STACK_BUDGET);
    assert!(!guard.exhausted());
    assert!(!exhausted_at(&guard, 16));
}

#[test]
fn a_check_past_the_budget_is_exhausted() {
    let guard = StackGuard::new(1024);
    assert!(!guard.exhausted());
    assert!(exhausted_at(&guard, 64));
}

#[test]
fn a_shallower_check_moves_the_base_up() {
    let guard = StackGuard::new(1024);
    // The first check is deep; at the same depth it stays within the budget.
    assert!(!exhausted_at(&guard, 64));
    assert!(!exhausted_at(&guard, 64));
    // A shallower check raises the base, so the same depth now exceeds it.
    assert!(!guard.exhausted());
    assert!(exhausted_at(&guard, 64));
}

#[test]
fn overflow_throws_a_stack_overflow_error_without_message() {
    let Control::Thrown(Value::Exception(thrown), span) = overflow(None) else {
        panic!("overflow must throw an exception");
    };
    assert_eq!(&*thrown.class, "java.lang.StackOverflowError");
    assert!(thrown.message.is_none());
    assert!(span.is_none());
}
