//! Inline Object.toString lowering accepts only a receiver-only method.

use super::*;

#[test]
fn matches_object_names_without_confusing_other_qualified_names() {
    assert!(is_object_section(&Name::simple("Object")));
    assert!(is_object_section(&Name::simple("java.lang.Object")));
    assert!(!is_object_section(&Name::qualified("my", "Object")));
}

#[test]
fn normalizes_only_the_supported_signature() {
    for (source, accepted) in [
        ("(toString [x] nil)", true),
        ("(toString [x p] nil)", false),
    ] {
        let forms = clojure_reader::read_all(0, source).unwrap();
        let Form::List(method) = &forms[0].node else {
            panic!("expected method list");
        };
        let result = normalize(method);
        assert_eq!(result.is_some(), accepted);
        if let Some(items) = result {
            assert!(matches!(&items[0].node, Form::Symbol(name) if name.name == TO_STRING_METHOD));
        }
    }
}
