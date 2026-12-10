//! Unit tests for discard.rs.

use super::*;
use clojure_span::Span;

#[test]
fn discarded_placeholders_are_recorded_inside_an_anonymous_function() {
    let mut reader = Reader::new(0, "#_ [%2 {:a %&}] x");
    reader.discarded_args = Some(DiscardedArgs::default());
    reader.skip_discarded_form().expect("deve descartar");
    let expected = DiscardedArgs {
        max_pos: 2,
        has_rest: true,
    };
    assert_eq!(reader.discarded_args, Some(expected));
    assert_eq!(reader.offset(), 15, "stops right after the discarded form");
}

#[test]
fn discarded_placeholders_are_ignored_outside_an_anonymous_function() {
    let mut reader = Reader::new(0, "#_ %3");
    reader.skip_discarded_form().expect("deve descartar");
    assert_eq!(reader.discarded_args, None);
}

#[test]
fn a_discard_without_a_form_reports_e0033_over_the_prefix() {
    let mut reader = Reader::new(5, "  #_ ;; c");
    reader.pos = 2;
    let error = reader.skip_discarded_form().unwrap_err();
    assert_eq!(error.code, "E0033");
    assert_eq!(error.span, Some(Span::new(5, 2, 4)));
}

#[test]
fn a_malformed_discarded_form_keeps_its_own_error() {
    let mut reader = Reader::new(0, "#_ {:a}");
    let error = reader.skip_discarded_form().unwrap_err();
    assert_eq!(error.code, "E0006");
}
