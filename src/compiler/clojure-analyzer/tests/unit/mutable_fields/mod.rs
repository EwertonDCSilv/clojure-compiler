//! Tests the field markers used by deftype lowering.

use super::*;

#[test]
fn recognizes_only_the_unhinted_unsynchronized_marker() {
    let forms = clojure_reader::read_all(
        0,
        "plain ^:unsynchronized-mutable mutable
         ^:volatile-mutable volatile ^long ^:unsynchronized-mutable hinted
         ^{:unsynchronized-mutable false} disabled",
    )
    .unwrap();

    assert_eq!(
        forms.iter().map(is_mutable).collect::<Vec<_>>(),
        [false, true, false, false, false]
    );
    let binding = method_binding(&forms[1]);
    assert!(has_marker(&binding, Some(INTERNAL_NS), FIELD_MARKER));
    assert_eq!(binding.node.strip_meta(), forms[1].node.strip_meta());
}
