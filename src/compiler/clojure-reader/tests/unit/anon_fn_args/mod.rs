//! Unit tests for anon_fn_args.rs.

use super::*;
use crate::read_all;

/// Reads one form from `source` and prints it as `clojure-native read` does.
fn printed(source: &str) -> String {
    read_all(0, source).unwrap().remove(0).node.to_string()
}

/// Reads `source` and returns the first diagnostic's code and byte range.
fn first_error(source: &str) -> (&'static str, u32, u32) {
    let error = read_all(0, source).unwrap_err().items.remove(0);
    let span = error.span.expect("reader diagnostics carry a span");
    (error.code, span.start, span.end)
}

#[test]
fn classifies_placeholder_tokens_like_arg_pat() {
    assert_eq!(placeholder("%"), Some(Placeholder::Positional(1)));
    assert_eq!(placeholder("%1"), Some(Placeholder::Positional(1)));
    assert_eq!(placeholder("%20"), Some(Placeholder::Positional(20)));
    assert_eq!(placeholder("%&"), Some(Placeholder::Rest));
    for token in [
        "%0",
        "%01",
        "%21",
        "%1.5",
        "%-1",
        "%&x",
        "%1a",
        "%N",
        "%foo",
        "%/",
        "%#_x",
        "%99999999999",
    ] {
        assert_eq!(placeholder(token), None, "{token:?}");
    }
}

#[test]
fn canonical_names_number_bare_percent() {
    assert_eq!(Placeholder::Positional(1).canonical_name(), "%1");
    assert_eq!(Placeholder::Positional(7).canonical_name(), "%7");
    assert_eq!(Placeholder::Rest.canonical_name(), "%&");
}

#[test]
fn invalid_placeholders_inside_anonymous_functions_are_e0038() {
    let cases = [
        ("#(%0)", 2, 4),
        ("#(%foo)", 2, 6),
        ("#(f %1.5)", 4, 8),
        ("#(%01)", 2, 5),
        ("#(%-1)", 2, 5),
        ("#(%&x)", 2, 5),
        ("#(%21)", 2, 5),
        ("#(%99999999999)", 2, 14),
        ("#([%N])", 3, 5),
        ("#(%#_x 1)", 2, 6),
        ("#(%/)", 2, 4),
    ];
    for (source, start, end) in cases {
        assert_eq!(first_error(source), ("E0038", start, end), "{source:?}");
    }
}

#[test]
fn percent_tokens_outside_anonymous_functions_stay_symbols() {
    assert_eq!(printed("%foo"), "%foo");
    assert_eq!(printed("[% %0 %&x]"), "[% %0 %&x]");
    assert_eq!(printed("#(a%b)"), "(fn* [] (a%b))");
}

#[test]
fn nested_anonymous_functions_are_e0037_at_the_inner_opener() {
    for (source, start) in [("#(#(%))", 2), ("#(f [#(g)])", 5), ("#(#_#(%) 1)", 4)] {
        assert_eq!(
            first_error(source),
            ("E0037", start, start + 2),
            "{source:?}"
        );
    }
    // An explicit `fn` inside `#()` is not an anonymous function literal.
    assert_eq!(printed("#((fn [] %))"), "(fn* [%1] ((fn [] %1)))");
}

#[test]
fn quoted_placeholders_count_and_are_replaced() {
    assert_eq!(printed("#('%)"), "(fn* [%1] ((quote %1)))");
    assert_eq!(printed("#(quote %3)"), "(fn* [%1 %2 %3] (quote %3))");
    assert_eq!(printed("#(%3 #_%5)"), "(fn* [%1 %2 %3 %4 %5] (%3))");
    assert_eq!(printed("#(% %20)").matches('%').count(), 22);
}

#[test]
fn syntax_quoted_placeholders_count_and_become_gensyms() {
    let form = printed("#(`%)");
    assert!(form.starts_with("(fn* [%1] ((quote %1__"), "{form}");
    assert!(form.ends_with("__auto__)))"), "{form}");
    let form = printed("#(`[% %1 %&])");
    assert!(form.starts_with("(fn* [%1 & %&]"), "{form}");
    // The same placeholder maps to one gensym inside one syntax-quote.
    let names: Vec<&str> = form
        .split(['(', ')', ' ', '[', ']'])
        .filter(|part| part.contains("__auto__"))
        .collect();
    assert_eq!(names.len(), 3, "{form}");
    assert_eq!(names[0], names[1], "{form}");
    assert_ne!(names[0], names[2], "{form}");
}

/// #961: inside a syntax-quote template, the parameters of `#(...)` and their
/// uses become one auto-gensym per placeholder, as the JVM `pN__M#` parameters
/// do, instead of being qualified with the current namespace.
#[test]
fn anonymous_functions_inside_syntax_quote_use_template_gensyms() {
    let form = printed("`#(f % %2 %&)");
    assert!(!form.contains("/%"), "{form}");
    let names: Vec<&str> = form
        .split(['(', ')', ' ', '[', ']'])
        .filter(|part| part.contains("__auto__"))
        .collect();
    // Parameters %1 %2 %& and their uses in the body, in that order.
    assert_eq!(names.len(), 6, "{form}");
    assert_eq!(names[0..3], names[3..6], "{form}");
    assert!(names[0].starts_with("%1__"), "{form}");
    assert!(names[2].starts_with("%&__"), "{form}");
}
