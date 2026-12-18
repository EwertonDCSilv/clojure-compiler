//! Unit tests for ast.rs.

use super::*;

/// ABI: the IDs of the built-in dynamic Vars match `runtime/85_writers.c`;
/// `*print-namespace-maps*` is slot 5 (#642).
#[test]
fn built_in_dynamic_vars_use_the_runtime_ids() {
    let ids: Vec<_> = [
        "*out*",
        "*err*",
        "*flush-on-newline*",
        "*in*",
        "*command-line-args*",
        "*print-namespace-maps*",
    ]
    .iter()
    .map(|name| dyn_var_id(name))
    .collect();
    assert_eq!(ids, [0, 1, 2, 3, 4, 5].map(Some));
    assert_eq!(dyn_var_id("*print-length*"), None);
}
