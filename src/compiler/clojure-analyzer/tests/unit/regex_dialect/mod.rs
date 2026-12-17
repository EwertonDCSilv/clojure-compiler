//! Unit tests for regex_dialect.rs.
//!
//! Every case of the table shared with the runtime's C parser
//! (`tests/regex/dialect_table.inc`) must classify and describe its pattern as
//! the table states.

use super::*;

const TABLE: &str = include_str!("../../../../../../tests/regex/dialect_table.inc");

/// One `RX_CASE(class, "pattern", "message")` line of the table.
struct Case {
    class: String,
    pattern: String,
    message: String,
}

/// Reads a C string literal at the start of `text`, returning its value and the
/// rest; only the `\\`, `\"` and `\n` escapes are supported.
fn c_string(text: &str) -> (String, &str) {
    let body = text.trim_start().strip_prefix('"').expect("string literal");
    let mut value = String::new();
    let mut chars = body.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return (value, &body[i + 1..]),
            '\\' => match chars.next().expect("escape").1 {
                'n' => value.push('\n'),
                other @ ('\\' | '"') => value.push(other),
                other => panic!("unsupported escape \\{other}"),
            },
            c => value.push(c),
        }
    }
    panic!("unterminated string literal");
}

fn cases() -> Vec<Case> {
    TABLE
        .lines()
        .filter_map(|line| line.strip_prefix("RX_CASE("))
        .map(|rest| {
            let (class, rest) = rest.split_once(',').expect("class");
            let (pattern, rest) = c_string(rest);
            let (message, _) = c_string(rest.trim_start().strip_prefix(',').expect("comma"));
            Case {
                class: class.to_string(),
                pattern,
                message,
            }
        })
        .collect()
}

/// The table's expected outcome for `case`, in [`check`]'s terms.
fn expected(case: &Case) -> Result<(), RegexError> {
    let (kind, prefix) = match case.class.as_str() {
        "OK" => return Ok(()),
        "DIALECT" => (
            RegexErrorKind::Dialect,
            "construção regex fora do dialeto suportado",
        ),
        "INVALID" => (RegexErrorKind::Invalid, "padrão regex inválido"),
        other => panic!("unknown class {other}"),
    };
    Err(RegexError {
        kind,
        message: format!("{prefix}: {}", case.message),
    })
}

#[test]
fn every_shared_table_case_is_classified_as_the_runtime_parser_does() {
    let cases = cases();
    assert!(cases.len() > 50, "table not read: {} cases", cases.len());
    for case in &cases {
        assert_eq!(check(&case.pattern), expected(case), "{:?}", case.pattern);
    }
}

#[test]
fn a_source_above_the_limit_is_invalid() {
    let error = check(&"a".repeat(MAX_SOURCE + 1)).unwrap_err();
    assert_eq!(error.kind, RegexErrorKind::Invalid);
    assert_eq!(
        error.message,
        "padrão regex inválido: fonte acima de 64 KiB"
    );
    assert_eq!(check(&"a".repeat(MAX_SOURCE / 2)), Ok(()));
}

#[test]
fn shapes_mirror_the_runtime_generator() {
    let star = Shape::EMPTY.repeat(0, None);
    assert_eq!(star.insts, 4, "a nullable body adds MARK and CHECK");
    assert_eq!(Shape::LEAF.repeat(0, None).insts, 3);
    assert_eq!(Shape::LEAF.repeat(2, Some(4)).insts, 2 + 2 * 2);
    assert_eq!(Shape::LEAF.alt(Shape::LEAF).insts, 4);
    assert!(Shape::LEAF.group().cat(Shape::ASSERT).insts == 4);
    assert!(Shape::LEAF.alt(Shape::EMPTY).nullable);
}

#[test]
fn diagnostics_carry_the_code_of_their_class() {
    let span = Span::new(0, 3, 9);
    let dialect = check("(?=a)").unwrap_err();
    assert_eq!(diagnostic(&dialect, span).code, "E0150");
    let invalid = check("(a").unwrap_err();
    let diag = diagnostic(&invalid, span);
    assert_eq!(diag.code, "E0151");
    assert_eq!(diag.span, Some(span));
    assert_eq!(diag.message, invalid.message);
}

#[test]
fn a_valid_literal_lowers_to_a_call_keyed_by_its_site() {
    let span = Span::new(2, 10, 16);
    let form = literal_form("a\\d+", span).unwrap();
    assert_eq!(
        form.node.to_string(),
        "(clojure.core/__cljn-regex-literal \"2:10:a\\\\d+\" \"a\\\\d+\")"
    );
    assert_eq!(form.span, span);
}

#[test]
fn literals_sharing_a_macro_call_span_keep_distinct_keys() {
    // Macro expansion re-spans every expanded form to the call site (#981).
    let span = Span::new(1, 7, 30);
    assert_eq!(site_key(span, "AAA"), "1:7:AAA");
    assert_ne!(site_key(span, "AAA"), site_key(span, "BBB"));
    assert_eq!(site_key(span, "AAA"), site_key(span, "AAA"));
    assert_ne!(site_key(span, "a"), site_key(Span::new(1, 8, 30), "a"));
}

#[test]
fn a_rejected_literal_reports_at_its_span() {
    let span = Span::new(0, 4, 9);
    let diag = literal_form("a**", span).unwrap_err();
    assert_eq!(diag.code, "E0151");
    assert_eq!(diag.span, Some(span));
}
