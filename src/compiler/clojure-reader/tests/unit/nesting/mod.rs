//! Unit tests for nesting.rs.

use super::*;
use crate::{read_all, FormReader};

/// Runs `f` on a thread whose stack is large enough for a read at the limit,
/// since the default test thread stack is smaller than the CLI's.
fn on_large_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(f)
        .expect("thread de teste")
        .join()
        .expect("sem pânico")
}

/// `depth` vectors nested inside each other.
fn vectors(depth: usize) -> String {
    format!("{}{}", "[".repeat(depth), "]".repeat(depth))
}

/// The code and span start of the first diagnostic of reading `text`, or
/// `None` when it reads.
fn failure(text: String) -> Option<(&'static str, u32)> {
    on_large_stack(move || {
        read_all(0, &text)
            .err()
            .map(|d| (d.items[0].code, d.items[0].span.expect("span").start))
    })
}

#[test]
fn collections_read_up_to_the_limit() {
    let limit = MAX_NESTING_DEPTH as usize;
    assert_eq!(failure(vectors(limit)), None);
    assert_eq!(failure(format!("{0} {0}", vectors(limit))), None);
    assert_eq!(failure(format!("({})", vectors(limit - 1))), None);
}

#[test]
fn a_form_past_the_limit_is_e0046_at_its_start() {
    let limit = MAX_NESTING_DEPTH as usize;
    assert_eq!(failure(vectors(limit + 1)), Some(("E0046", limit as u32)));
    assert_eq!(
        failure(format!("{{:k {}}}", vectors(limit))),
        Some(("E0046", 4 + limit as u32 - 1))
    );
}

#[test]
fn nesting_limit_span_skips_line_comments() {
    for (text, width) in [(", ; first\r\n ; second\n λ", 2), ("; comment", 0)] {
        let end = text.len() as u32;
        let mut reader = Reader::new(7, text);
        reader.nesting = MAX_NESTING_DEPTH;
        let diagnostic = reader.enter_nesting().unwrap_err();
        assert_eq!(diagnostic.code, "E0046");
        assert_eq!(diagnostic.span, Some(Span::new(7, end - width, end)));
        assert_eq!(reader.offset(), 0);
        assert_eq!(reader.nesting, MAX_NESTING_DEPTH);
    }
}

#[test]
fn every_nesting_reader_macro_counts() {
    let limit = MAX_NESTING_DEPTH as usize;
    let past = limit + 1;
    let cases = [
        format!("{}x", "'".repeat(past)),
        format!("{}x", "@".repeat(past)),
        format!("{}x", "^:m ".repeat(past)),
        format!("{}x{}", "#?(:clj ".repeat(past), ")".repeat(past)),
        format!("{}x y", "#_".repeat(past)),
        format!("{}x{}", "#{".repeat(past), "}".repeat(past)),
        format!("{}x{}", "`(".repeat(past), ")".repeat(past)),
    ];
    for text in cases {
        let head: String = text.chars().take(12).collect();
        assert_eq!(failure(text).map(|f| f.0), Some("E0046"), "{head}");
    }
    assert_eq!(failure(format!("{}x", "'".repeat(limit - 1))), None);
}

#[test]
fn adversarial_depth_fails_without_overflowing_the_stack() {
    assert_eq!(failure(vectors(1_000_000)).map(|f| f.0), Some("E0046"));
    assert_eq!(
        failure(format!("{}x", "#_".repeat(1_000_000))).map(|f| f.0),
        Some("E0046")
    );
}

#[test]
fn the_incremental_reader_applies_the_same_limit() {
    let limit = MAX_NESTING_DEPTH as usize;
    let text = format!("{} {}", vectors(limit), vectors(limit + 1));
    let codes = on_large_stack(move || {
        let mut reader = FormReader::new(0, &text);
        let first = reader.read_one().map(|f| f.is_some()).map_err(|d| d.code);
        let second = reader.read_one().map(|f| f.is_some()).map_err(|d| d.code);
        (first, second)
    });
    assert_eq!(codes, (Ok(true), Err("E0046")));
}
