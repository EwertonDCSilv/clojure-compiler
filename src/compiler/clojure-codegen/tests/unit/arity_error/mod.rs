//! Unit tests for arity_error.rs.

use super::*;

#[test]
fn mangled_top_level_names_print_as_namespace_and_name() {
    assert_eq!(jvm_fn_name("user__f"), "user/f");
    assert_eq!(
        jvm_fn_name("b_exceptions_arity-exception__at-least-one"),
        "b.exceptions.arity-exception/at-least-one"
    );
    assert_eq!(
        jvm_fn_name("cljn_http_request__valid?"),
        "cljn.http.request/valid?"
    );
}

#[test]
fn a_name_keeps_its_own_double_underscores() {
    assert_eq!(jvm_fn_name("user__a__b"), "user/a__b");
}

#[test]
fn generated_and_unmangled_names() {
    assert_eq!(jvm_fn_name("__lambda_12"), "fn");
    assert_eq!(jvm_fn_name("__cljn-host-new-File-1"), "fn");
    assert_eq!(jvm_fn_name("->Point"), "->Point");
    assert_eq!(jvm_fn_name("user__"), "user__");
}
