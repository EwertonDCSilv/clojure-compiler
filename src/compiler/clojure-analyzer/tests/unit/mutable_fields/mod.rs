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
