//! Unit tests for interop_call.rs.

use super::*;
use crate::host_classes::find_class;

#[test]
fn operators_are_classified_by_shape() {
    assert_eq!(
        classify(None, ".length"),
        Some(Operator::Instance("length"))
    );
    assert_eq!(classify(None, "."), Some(Operator::Dot));
    assert_eq!(classify(None, ".."), Some(Operator::DotDot));
    assert_eq!(classify(None, "new"), Some(Operator::New));
    assert_eq!(
        classify(None, "StringBuilder."),
        Some(Operator::Constructor("StringBuilder"))
    );
    assert_eq!(
        classify(Some("Math"), "floorDiv"),
        Some(Operator::Static("Math", "floorDiv"))
    );
    assert_eq!(
        classify(Some("java.util.UUID"), "randomUUID"),
        Some(Operator::Static("java.util.UUID", "randomUUID"))
    );
    assert_eq!(classify(Some("str"), "join"), None);
    assert_eq!(classify(None, "foo."), None);
    assert_eq!(classify(None, "length"), None);
}

#[test]
fn class_and_reflector_statics_receive_their_tables() {
    let found = |name: &str| find_class(name, JdkEmulation::Enabled).expect("registered");
    let span = Span::point(0, 0);
    let text = |args: Vec<SForm>| args.iter().map(|a| a.node.to_string()).collect::<Vec<_>>();
    assert_eq!(
        text(static_extra_args(found("java.lang.Class"), "forName", span)),
        ["(clojure.core/__cljn-class-names)"]
    );
    assert_eq!(
        text(static_extra_args(
            found("clojure.lang.Reflector"),
            "invokeConstructor",
            span
        )),
        ["(clojure.core/__cljn-constructor-table)"]
    );
    assert!(static_extra_args(found("java.lang.Class"), "getName", span).is_empty());
    assert!(static_extra_args(found("java.lang.String"), "forName", span).is_empty());
}

#[test]
fn only_get_constructors_receives_the_constructor_table() {
    let span = Span::point(0, 0);
    assert_eq!(instance_extra_args("getConstructors", 0, span).len(), 1);
    assert!(instance_extra_args("getConstructors", 1, span).is_empty());
    assert!(instance_extra_args("getName", 0, span).is_empty());
}
