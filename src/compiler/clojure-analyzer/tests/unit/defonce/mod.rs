//! Unit tests for the defonce normalization applied before global collection.

use super::*;
use crate::global_defs::match_def;

#[test]
fn only_core_defonce_is_lowered() {
    let mut forms = clojure_reader::read_all(
        0,
        "(other/defonce x 0) (clojure.core/defonce ^:private x 1) (defonce x 2)",
    )
    .unwrap();
    let original = forms[0].clone();
    let mut diags = Diagnostics::new();

    normalize(&mut forms, &mut diags);

    assert!(diags.is_empty());
    assert_eq!(forms.len(), 2);
    assert_eq!(forms[0], original);
    let decl = match_def(&forms[1]).unwrap();
    assert_eq!(decl.name, "x");
    assert_eq!(decl.initializer.unwrap().node, Form::Int(1));
}

#[test]
fn a_malformed_duplicate_is_diagnosed() {
    let mut forms = clojure_reader::read_all(0, "(def x 1) (defonce x 2 3)").unwrap();
    let mut diags = Diagnostics::new();

    normalize(&mut forms, &mut diags);

    assert_eq!(forms.len(), 1);
    assert!(!diags.is_empty());
}
