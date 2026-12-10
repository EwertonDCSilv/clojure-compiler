//! Unit tests for syntax_quote.rs.
//!
//! The reader merges and validates metadata before expansion, so these tests
//! build `Form::Meta` wrappers directly to cover the nested wrappers that later
//! stages may construct.

use super::*;

/// Returns `node` spanned over `start..end` of source zero.
fn at(node: Form, start: u32, end: u32) -> SForm {
    Spanned::new(node, Span::new(0, start, end))
}

/// Wraps `form` in a metadata node whose descriptor is `meta`.
fn with_meta(meta: SForm, form: SForm, start: u32, end: u32) -> SForm {
    at(
        Form::Meta {
            meta: Box::new(meta),
            form: Box::new(form),
        },
        start,
        end,
    )
}

/// Returns a simple keyword spanned over `start..end`.
fn keyword(name: &str, start: u32, end: u32) -> SForm {
    at(Form::Keyword(Name::simple(name)), start, end)
}

#[test]
fn nested_wrappers_merge_outer_metadata_over_inner() {
    let base = at(Form::Symbol(Name::simple("x")), 8, 9);
    let inner = with_meta(keyword("b", 4, 6), base.clone(), 3, 9);
    let outer = with_meta(keyword("a", 1, 3), inner, 0, 9);
    let (found, pairs) = explicit_metadata(&outer).unwrap();
    assert_eq!(found, &base);
    let keys: Vec<String> = pairs.iter().map(|(k, _)| k.node.to_string()).collect();
    assert_eq!(keys, [":b", ":a"]);
}

#[test]
fn invalid_descriptor_reports_its_own_span() {
    let form = with_meta(
        at(Form::Int(1), 1, 2),
        at(Form::Symbol(Name::simple("x")), 3, 4),
        0,
        4,
    );
    let error = explicit_metadata(&form).unwrap_err();
    assert_eq!(error.code, "E0027");
    assert_eq!(
        error.message,
        "metadata deve ser símbolo, keyword, string, map ou vetor"
    );
    assert_eq!(error.span, Some(Span::new(0, 1, 2)));
}

#[test]
fn metadata_on_a_non_collection_base_reports_the_wrapper_span() {
    let form = with_meta(keyword("a", 1, 3), at(Form::Int(1), 4, 5), 0, 5);
    let error = explicit_metadata(&form).unwrap_err();
    assert_eq!(error.code, "E0027");
    assert_eq!(
        error.message,
        "metadata só pode ser aplicada a símbolos e coleções"
    );
    assert_eq!(error.span, Some(Span::new(0, 0, 5)));
}
