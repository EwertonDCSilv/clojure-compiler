//! Tests the declared metadata and internal markers used by deftype lowering.

use super::*;

#[test]
fn parses_supported_hints_and_mutability() {
    let forms = clojure_reader::read_all(
        0,
        "plain ^:unsynchronized-mutable mutable ^String reference
         ^long ^:unsynchronized-mutable hinted ^:volatile-mutable volatile
         ^{:unsynchronized-mutable false} disabled ^double other",
    )
    .unwrap();
    let policies = forms.iter().map(declaration).collect::<Vec<_>>();
    assert_eq!(policies.iter().filter(|policy| policy.is_some()).count(), 4);
    assert!(policies[1].as_ref().unwrap().mutable);
    assert!(policies[3].as_ref().unwrap().kind == FieldKind::Long);
    let binding = method_binding(&forms[3], 5);
    let slot = FieldSlot {
        kind: FieldKind::Long,
        index: 5,
    };
    assert_eq!(writable_field(&binding), Some(slot));
    assert_eq!(writable_field(&method_binding(&forms[0], 0)), None);
    assert_eq!(binding.node.strip_meta(), forms[3].node.strip_meta());
}

#[test]
fn reader_reference_hints_keep_boxed_field_storage() {
    let forms = clojure_reader::read_all(
        0,
        r#"^InputStream input ^java.io.InputStream stream
           ^:unsynchronized-mutable ^"[B" bytes
           ^:unsynchronized-mutable ^"[Ljava.lang.Object;" objects
           ^"[J" unsupported"#,
    )
    .unwrap();

    for form in &forms[..4] {
        let policy = declaration(form).expect("supported reference hint");
        assert!(policy.kind == FieldKind::Value);
        assert!(policy.kind.coercion().is_none());
    }
    let value = |index| FieldSlot {
        kind: FieldKind::Value,
        index,
    };
    assert_eq!(
        writable_field(&method_binding(&forms[2], 2)),
        Some(value(2))
    );
    assert_eq!(
        writable_field(&method_binding(&forms[3], 3)),
        Some(value(3))
    );
    assert!(declaration(&forms[4]).is_none());
}

#[test]
fn any_class_hint_keeps_boxed_field_storage_and_primitive_hints_are_refused() {
    let forms = clojure_reader::read_all(
        0,
        "^PushbackReader rdr ^java.io.PushbackReader full ^:unsynchronized-mutable ^Object o
         ^int i ^longs ls ^chars cs",
    )
    .unwrap();
    for form in &forms[..3] {
        assert!(declaration(form).expect("class hint").kind == FieldKind::Value);
    }
    assert!(forms[3..].iter().all(|form| declaration(form).is_none()));
    assert!(is_class_name("PushbackReader") && is_class_name("java.io.Reader"));
    assert!(!is_class_name("int") && !is_class_name("longs"));
}
