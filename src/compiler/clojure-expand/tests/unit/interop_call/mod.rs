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

/// `(set! (.m target) value)` as written in `source`'s two arguments.
fn set_args(source: &str) -> Vec<SForm> {
    let forms = clojure_reader::read_all(0, source).expect("reader");
    let Form::List(items) = forms[0].node.clone() else {
        panic!("a list");
    };
    items[1..].to_vec()
}

#[test]
fn a_member_set_becomes_the_one_argument_member_call() {
    let span = Span::point(0, 0);
    let args = set_args("(set! (.__methodImplCache g) cache)");
    let call = member_set(&args, span, JdkEmulation::Enabled).expect("registered setter");
    let Form::List(items) = call.node else {
        panic!("a call");
    };
    assert_eq!(items[0].node, Form::sym(".__methodImplCache"));
    assert_eq!(items[1].node, Form::sym("g"));
    assert_eq!(items[2].node, Form::sym("cache"));
}

#[test]
fn a_member_without_a_one_argument_form_is_not_a_member_set() {
    let span = Span::point(0, 0);
    for source in [
        "(set! (.length s) 1)",
        "(set! x 1)",
        "(set! (.__methodImplCache g h) 1)",
        "(set! (.-x p) 1)",
    ] {
        assert!(
            member_set(&set_args(source), span, JdkEmulation::Enabled).is_none(),
            "{source}"
        );
    }
}

#[test]
fn a_static_field_set_becomes_the_one_argument_static_call() {
    let span = Span::point(0, 0);
    for source in [
        "(set! clojure.lang.RT/checkSpecAsserts flag)",
        "(set! (. clojure.lang.RT checkSpecAsserts) flag)",
    ] {
        let call = member_set(&set_args(source), span, JdkEmulation::Enabled).expect(source);
        let Form::List(items) = call.node else {
            panic!("a call");
        };
        assert_eq!(
            items[0].node,
            Form::Symbol(Name::qualified("clojure.lang.RT", "checkSpecAsserts")),
            "{source}"
        );
        assert_eq!(items[1].node, Form::sym("flag"), "{source}");
    }
    // A static field without a one-argument static, or a missing class, is not one.
    for source in [
        "(set! Math/PI 3)",
        "(set! (. Missing F) 1)",
        "(set! (. x) 1)",
    ] {
        assert!(
            member_set(&set_args(source), span, JdkEmulation::Enabled).is_none(),
            "{source}"
        );
    }
}

#[test]
fn zero_argument_static_calls_can_read_registered_fields() {
    let span = Span::point(0, 0);
    let host = |name: &str| find_class(name, JdkEmulation::Enabled);
    let lowering = Lowering {
        host: &host,
        emulation: JdkEmulation::Enabled,
        unregistered: &RegistryOnly,
    };
    for (source, class, field) in [
        ("(Long/MAX_VALUE)", "Long", "MAX_VALUE"),
        ("(. Math PI)", "Math", "PI"),
    ] {
        let args = set_args(source);
        let operator = if args.is_empty() {
            Operator::Static(class, field)
        } else {
            Operator::Dot
        };
        let actual = lower(operator, &args, span, &lowering).expect("registered field");
        let expected = static_field_read((class, field), span, &host).expect("registered field");
        assert_eq!(actual.node, expected.node, "{source}");
    }
}
