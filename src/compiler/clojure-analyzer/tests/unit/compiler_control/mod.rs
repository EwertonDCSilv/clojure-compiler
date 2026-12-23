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

/// The operands of the `set!` call `source`.
fn set_operands(source: &str) -> Vec<SForm> {
    let form = clojure_reader::read_all(0, source).unwrap().remove(0);
    let Form::List(items) = form.node else {
        panic!("call");
    };
    items[1..].to_vec()
}

#[test]
fn flag_assignments_name_a_compiler_flag_with_one_value() {
    for source in [
        "(set! *warn-on-reflection* (f))",
        "(set! *unchecked-math* :warn-on-boxed)",
        "(set! clojure.core/*unchecked-math* true)",
    ] {
        assert!(is_flag_assignment(&set_operands(source)), "{source}");
    }
    for source in [
        "(set! *unchecked-math*)",
        "(set! *unchecked-math* true false)",
        "(set! other/*unchecked-math* true)",
        "(set! *print-length* 3)",
        "(set! (.-x p) 3)",
    ] {
        assert!(!is_flag_assignment(&set_operands(source)), "{source}");
    }
}
