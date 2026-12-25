//! Unit tests for inventory.rs.

use super::*;
use crate::GensymCounter;

fn core() -> Interp {
    Interp::with_core_and_gensym(GensymCounter::default()).expect("bootstrap core")
}

#[test]
fn every_listed_head_is_dispatched_before_symbol_resolution() {
    let mut it = core();
    for head in HEADS {
        let error = it
            .eval_source("probe.clj", &format!("({head})"))
            .err()
            .map(|error| error.msg)
            .unwrap_or_default();
        assert!(
            !error.contains("não resolvido"),
            "{head} is resolved as a symbol: {error}"
        );
    }
}

#[test]
fn support_distinguishes_heads_macros_values_and_absent_names() {
    let it = core();
    assert_eq!(it.support("if"), Support::Head);
    assert_eq!(it.support("macroexpand-1"), Support::Head);
    assert_eq!(it.support("when"), Support::Macro);
    assert_eq!(it.support("reduce"), Support::Value);
    assert_eq!(it.support("partition-by"), Support::Value);
    assert_eq!(it.support("no-such-core-name"), Support::Absent);
    assert_eq!(Support::Absent.label(), "-");
}
