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
    let binding = method_binding(&forms[3]);
    assert!(writable_kind(&binding) == Some(FieldKind::Long));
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
    assert!(writable_kind(&method_binding(&forms[2])) == Some(FieldKind::Value));
    assert!(writable_kind(&method_binding(&forms[3])) == Some(FieldKind::Value));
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

#[test]
fn assignment_rejects_locals_parameters_captures_and_unknown_vars() {
    for (source, message) in [
        ("(let [x 1] (set! x 2))", "binding léxico imutável"),
        ("(defn f [x] (set! x 2))", "binding léxico imutável"),
        (
            "(let [x 1] (fn [] (set! ^long x 2)))",
            "binding léxico imutável",
        ),
        ("(set! absent 2)", "Var de destino não resolvida"),
    ] {
        let forms = clojure_reader::read_all(0, source).unwrap();
        let diagnostics = crate::analyze(&forms).unwrap_err();
        let diagnostic = &diagnostics.items[0];
        assert_eq!(diagnostic.code, "E0160", "{source}");
        assert!(diagnostic.message.contains(message), "{diagnostic:?}");
        assert!(diagnostic.help.is_some(), "{diagnostic:?}");
    }
}
