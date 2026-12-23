//! Unit tests for threading.rs.

use super::*;

/// Threads `(name source...)` once, rendering the result.
fn threaded(name: &str, source: &str, counter: &mut u64) -> Option<String> {
    let args = clojure_reader::read_all(0, source).expect("reader");
    expand_threading(name, &args, Span::point(0, 0), counter).map(|f| f.node.to_string())
}

#[test]
fn thread_first_and_last_insert_without_generated_locals() {
    let mut counter = 0;
    assert_eq!(
        threaded("->", "x (m a) f", &mut counter).as_deref(),
        Some("(f (m x a))")
    );
    assert_eq!(
        threaded("->>", "x (m a) f", &mut counter).as_deref(),
        Some("(f (m a x))")
    );
    assert_eq!(threaded("->", "x", &mut counter).as_deref(), Some("x"));
    assert_eq!(counter, 0);
}

#[test]
fn some_and_cond_threading_use_stage_specific_locals() {
    let mut counter = 0;
    let some = threaded("some->", "x (m a)", &mut counter).expect("some->");
    assert!(some.contains("__cljn_mx_"), "{some}");
    assert!(counter > 0);
    let before = counter;
    let cond = threaded("cond->", "x t (m a)", &mut counter).expect("cond->");
    assert!(cond.contains("__cljn_mx_"), "{cond}");
    assert!(counter > before, "the counter persists across calls");
}

#[test]
fn other_names_and_malformed_calls_are_left_alone() {
    let mut counter = 0;
    assert_eq!(threaded("doto", "x (m)", &mut counter), None);
    assert_eq!(threaded("->", "", &mut counter), None);
    assert!(THREADING_MACROS.contains(&"cond->>"));
}
