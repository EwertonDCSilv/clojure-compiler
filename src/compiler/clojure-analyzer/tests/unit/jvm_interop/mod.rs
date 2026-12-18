//! Unit tests for jvm_interop.rs (#459).

use super::*;
use clojure_span::Span;

fn span() -> Span {
    Span::new(0, 0, 0)
}

#[test]
fn java_name_defaults_unqualified_classes_to_java_lang() {
    assert_eq!(java_name("Object"), "java.lang.Object");
    assert_eq!(
        java_name("java.text.SimpleDateFormat"),
        "java.text.SimpleDateFormat"
    );
}

#[test]
fn bridge_call_carries_opcode_subject_and_payload_vector() {
    let call = bridge_call(
        JvmOp::Static,
        string("java.lang.Math", span()),
        vec![],
        span(),
    );
    assert_eq!(
        call.node.to_string(),
        "(clojure.core/__cljn-jvm 2 \"java.lang.Math\" [])"
    );
}

#[test]
fn guarded_call_evaluates_receiver_and_arguments_once() {
    let target = Spanned::new(Form::sym("x"), span());
    let arg = Spanned::new(Form::Int(1), span());
    let native = Spanned::new(
        Form::List(vec![
            Spanned::new(Form::sym("f"), span()),
            target.clone(),
            arg.clone(),
        ]),
        span(),
    );
    let call = guarded_call(("m", native), &target, &[arg], span())
        .node
        .to_string();
    assert!(
        call.starts_with("(let* [__cljn-jvm-receiver x __cljn-jvm-arg0 1]"),
        "{call}"
    );
    assert!(
        call.contains("(clojure.core/__cljn-jvm 5 __cljn-jvm-receiver [])"),
        "{call}"
    );
    assert!(
        call.contains("(f __cljn-jvm-receiver __cljn-jvm-arg0)"),
        "{call}"
    );
}

/// The `set!` arguments read from `source`, lowered by [`field_set`].
fn lowered_set(source: &str) -> Option<String> {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    field_set(&forms, span()).map(|f| f.node.to_string())
}

#[test]
fn field_set_writes_through_dash_members() {
    assert_eq!(lowered_set("(.-x p) 3").as_deref(), Some("(. p -x 3)"));
    assert_eq!(lowered_set("(. p -y) 4").as_deref(), Some("(. p -y 4)"));
    assert_eq!(lowered_set("Foo/BAR 5").as_deref(), Some("(Foo/-BAR 5)"));
    // A var, a method call or a wrong arity is not a field write.
    assert_eq!(lowered_set("*warn-on-reflection* true"), None);
    assert_eq!(lowered_set("(.x p) 3"), None);
    assert_eq!(lowered_set("(.-x p)"), None);
}
