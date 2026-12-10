//! Unit tests for lib.rs.

use super::*;

#[test]
fn display_roundtrip_ish() {
    assert_eq!(Form::Int(42).to_string(), "42");
    assert_eq!(Form::Float(1.0).to_string(), "1.0");
    assert_eq!(Form::sym("foo").to_string(), "foo");
    assert_eq!(Form::kw("bar").to_string(), ":bar");
    assert_eq!(Form::Symbol(Name::qualified("a", "b")).to_string(), "a/b");
    assert_eq!(Form::Str("hi\n".into()).to_string(), "\"hi\\n\"");
    assert_eq!(Form::Char('\n').to_string(), "\\newline");
}

#[test]
fn kind_names_cover_every_form_variant() {
    let span = clojure_span::Span::point(0, 0);
    let atom = Spanned::new(Form::Nil, span);
    let forms = vec![
        Form::Nil,
        Form::Bool(true),
        Form::Int(1),
        Form::Float(1.5),
        Form::Char('x'),
        Form::Str("x".into()),
        Form::sym("x"),
        Form::kw("x"),
        Form::List(vec![]),
        Form::Vector(vec![]),
        Form::Map(vec![]),
        Form::Set(vec![]),
        Form::Meta {
            meta: Box::new(atom.clone()),
            form: Box::new(atom),
        },
    ];
    let names: Vec<_> = forms.iter().map(Form::kind).collect();
    assert_eq!(
        names,
        [
            "nil", "boolean", "integer", "float", "char", "string", "symbol", "keyword", "list",
            "vector", "map", "set", "meta"
        ]
    );
}

#[test]
fn strip_meta_descends_through_nested_metadata() {
    let span = clojure_span::Span::point(0, 0);
    let inner = Spanned::new(Form::Int(7), span);
    let once = Spanned::new(
        Form::Meta {
            meta: Box::new(Spanned::new(Form::kw("a"), span)),
            form: Box::new(inner),
        },
        span,
    );
    let twice = Form::Meta {
        meta: Box::new(Spanned::new(Form::kw("b"), span)),
        form: Box::new(once),
    };
    assert_eq!(twice.strip_meta(), &Form::Int(7));
}

#[test]
fn displays_collections_escapes_and_named_chars() {
    let span = clojure_span::Span::point(0, 0);
    let sf = |node| Spanned::new(node, span);
    assert_eq!(
        Form::List(vec![sf(Form::Int(1)), sf(Form::Bool(false))]).to_string(),
        "(1 false)"
    );
    assert_eq!(
        Form::Map(vec![(sf(Form::kw("a")), sf(Form::Int(1)))]).to_string(),
        "{:a 1}"
    );
    assert_eq!(Form::Set(vec![sf(Form::Int(1))]).to_string(), "#{1}");
    assert_eq!(
        Form::Str("\"\t\\\r".into()).to_string(),
        "\"\\\"\\t\\\\\\r\""
    );
    assert_eq!(Form::Char('\t').to_string(), "\\tab");
    assert_eq!(Form::Char(' ').to_string(), "\\space");
    assert_eq!(Form::Char('\r').to_string(), "\\return");
}

#[test]
fn non_finite_floats_print_as_symbolic_values() {
    assert_eq!(Form::Float(f64::INFINITY).to_string(), "##Inf");
    assert_eq!(Form::Float(f64::NEG_INFINITY).to_string(), "##-Inf");
    assert_eq!(Form::Float(f64::NAN).to_string(), "##NaN");
    assert_eq!(Form::Float(-f64::NAN).to_string(), "##NaN");
    assert_eq!(Form::Float(2.0).to_string(), "2.0");
    assert_eq!(Form::Float(-0.5).to_string(), "-0.5");
}

#[test]
fn control_characters_print_with_clojure_names() {
    // Clojure names only backspace (U+0008) and formfeed (U+000C) among these;
    // NUL has no name and prints as itself after the backslash.
    assert_eq!(Form::Char('\u{8}').to_string(), "\\backspace");
    assert_eq!(Form::Char('\u{c}').to_string(), "\\formfeed");
    assert_eq!(Form::Char('\0').to_string(), "\\\0");
}

#[test]
fn floats_print_like_java_double_to_string() {
    let cases = [
        (1.0e10, "1.0E10"),
        (4.9e-324, "4.9E-324"),
        (1.0e-4, "1.0E-4"),
        (0.001, "0.001"),
        (1_234_567.0, "1234567.0"),
        (1.0e7, "1.0E7"),
        (9_007_199_254_740_993.0, "9.007199254740992E15"),
        (2.225_073_858_507_201_4e-308, "2.2250738585072014E-308"),
        (1.5e-5, "1.5E-5"),
        (-1.0e21, "-1.0E21"),
        (1.0e23, "1.0E23"),
        (100.0, "100.0"),
        (0.1, "0.1"),
        (-0.0, "-0.0"),
        (9_999_999.0, "9999999.0"),
    ];
    for (value, text) in cases {
        assert_eq!(Form::Float(value).to_string(), text, "{value:e}");
    }
}

#[test]
fn strings_print_backspace_and_formfeed_escapes_like_clojure() {
    let text = Form::Str("b\u{8}f\u{c}z\u{7}\0".into()).to_string();
    assert_eq!(text, "\"b\\bf\\fz\u{7}\0\"");
}

#[test]
fn metadata_maps_print_like_clojure_print_meta() {
    let span = clojure_span::Span::point(0, 0);
    let sf = |node| Spanned::new(node, span);
    let with_meta = |pairs| Form::Meta {
        meta: Box::new(sf(Form::Map(pairs))),
        form: Box::new(sf(Form::sym("x"))),
    };
    // Only `{:tag t}` uses the `^t` shorthand; an empty map prints nothing.
    assert_eq!(
        with_meta(vec![(sf(Form::kw("tag")), sf(Form::sym("String")))]).to_string(),
        "^String x"
    );
    assert_eq!(
        with_meta(vec![(sf(Form::kw("tag")), sf(Form::Bool(true)))]).to_string(),
        "^true x"
    );
    assert_eq!(with_meta(vec![]).to_string(), "x");
    assert_eq!(
        with_meta(vec![(sf(Form::kw("a")), sf(Form::Bool(true)))]).to_string(),
        "^{:a true} x"
    );
    assert_eq!(
        with_meta(vec![
            (sf(Form::kw("tag")), sf(Form::sym("String"))),
            (sf(Form::kw("a")), sf(Form::Bool(true))),
        ])
        .to_string(),
        "^{:tag String, :a true} x"
    );
}
