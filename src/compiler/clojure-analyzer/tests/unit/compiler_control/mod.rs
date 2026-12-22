//! Tests the analyzer boundary for static reflection controls.

use super::*;

#[test]
fn consumes_only_top_level_assignments_to_the_core_control() {
    let mut forms = clojure_reader::read_all(
        0,
        "(set! *warn-on-reflection* true)
         (clojure.core/set! clojure.core/*warn-on-reflection* false)
         (set! other/*warn-on-reflection* true)
         (do (set! *warn-on-reflection* true))
         '(set! *warn-on-reflection* true)",
    )
    .unwrap();
    let ordinary = forms[2..].to_vec();
    let mut diags = Diagnostics::new();

    strip_reflection_controls(&mut forms, &mut diags);

    assert!(diags.is_empty());
    assert_eq!(forms, ordinary);
}
