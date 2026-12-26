//! Unit tests for record_fields.rs.

use super::*;
use std::collections::HashSet;

fn fields() -> HashSet<String> {
    ["name", "enter", "length"]
        .iter()
        .map(|f| f.to_string())
        .collect()
}

#[test]
fn a_zero_argument_member_named_like_a_record_field_reads_it() {
    assert!(reads_record_field(
        "enter",
        0,
        &fields(),
        JdkEmulation::Enabled
    ));
}

#[test]
fn name_uses_the_host_dispatcher_that_handles_namespaces_and_records() {
    assert!(!reads_record_field(
        "name",
        0,
        &fields(),
        JdkEmulation::Enabled
    ));
}

#[test]
fn other_members_arities_and_host_methods_are_not_field_reads() {
    assert!(!reads_record_field(
        "leave",
        0,
        &fields(),
        JdkEmulation::Enabled
    ));
    assert!(!reads_record_field(
        "name",
        1,
        &fields(),
        JdkEmulation::Enabled
    ));
    // `String.length()` is a registered host method; it keeps the registry.
    assert!(!reads_record_field(
        "length",
        0,
        &fields(),
        JdkEmulation::Enabled
    ));
}

#[test]
fn the_read_passes_the_target_and_the_field_keyword() {
    let target = clojure_reader::read_all(0, "^Interceptor i")
        .expect("reader")
        .remove(0);
    let span = target.span;
    assert_eq!(
        field_read(&target, "name", span).node.to_string(),
        "(clojure.core/__cljn-record-field ^Interceptor i :name)"
    );
}

#[test]
fn a_record_class_constructor_calls_its_positional_factory() {
    let records: HashSet<String> = ["FooBar".to_string()].into_iter().collect();
    let args = clojure_reader::read_all(0, "1 x").expect("reader");
    let span = args[0].span;
    let call =
        |class| record_factory_call(class, &args, &records, span).map(|f| f.node.to_string());
    assert_eq!(call("FooBar").as_deref(), Some("(->FooBar 1 x)"));
    assert_eq!(call("my.ns.FooBar").as_deref(), Some("(->FooBar 1 x)"));
    assert_eq!(call("Other"), None);
}

#[test]
fn the_field_access_form_names_the_field() {
    assert_eq!(field_name("-error"), "error");
    assert_eq!(field_name("error"), "error");
    assert_eq!(field_name("-"), "");
}

#[test]
fn a_dot_form_with_one_symbol_member_names_its_target_and_member() {
    let forms = clojure_reader::read_all(0, "e -error").expect("reader");
    let (target, member) = dot_member(&forms).expect("dot member");
    assert_eq!(target.node.to_string(), "e");
    assert_eq!(member, "-error");
    for source in ["e a/error", "e (error)", "e -error 1", "e"] {
        let forms = clojure_reader::read_all(0, source).expect("reader");
        assert!(dot_member(&forms).is_none(), "{source}");
    }
}
