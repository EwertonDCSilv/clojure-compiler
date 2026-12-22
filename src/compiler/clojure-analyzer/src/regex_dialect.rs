//! Build-time recognizer for regex literals (ADR-0022 §1, §4 and §8).
//!
//! The runtime owns the only regex compiler (`clojure-codegen/runtime/
//! 99_regex_{syntax,parse,program}.c`). This module walks the same
//! grammar over a `#"…"` literal without building a program, so the analyzer
//! can reject a pattern at its span: **E0150** for a construct outside the
//! dialect and **E0151** for an invalid pattern or one above the ADR-0022
//! limits. It also counts the instructions the runtime would emit, so the
//! 65,535-instruction limit is enforced at build time as well.
//!
//! INVARIANT: this recognizer and the C parser accept, reject and classify the
//! same patterns, and their messages match. The shared table
//! `tests/regex/dialect_table.inc` runs through both (the unit tests of this
//! module and `clojure-codegen/tests/c/runtime_regex.c`); change both sides and
//! the table together.

use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// Pattern source limit in bytes (ADR-0022 §8; C `RX_MAX_SOURCE`).
const MAX_SOURCE: usize = 65536;
/// Instructions per program (ADR-0022 §8; C `RX_MAX_INSTS`).
const MAX_INSTS: u64 = 65535;
/// Bound of a counted repetition (ADR-0022 §8; C `RX_MAX_REPEAT`).
const MAX_REPEAT: u64 = 1000;
/// Nesting of loops over sub-patterns that match "" (ADR-0022 §8; C
/// `RX_MAX_NULLABLE_DEPTH`).
const MAX_NULLABLE_DEPTH: u32 = 16;

/// Why a pattern is rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RegexErrorKind {
    /// Valid `java.util.regex` syntax outside the ADR-0022 dialect (E0150).
    Dialect,
    /// A pattern Java also rejects, or one above the limits (E0151).
    Invalid,
}

/// A rejected pattern: its class and the Portuguese message the runtime's
/// PatternSyntaxException carries for the same pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RegexError {
    /// The error class.
    pub(crate) kind: RegexErrorKind,
    /// The full message, including the UTF-16 index when there is one.
    pub(crate) message: String,
}

/// Flags in effect while parsing, as in the C parser (`RXF_*`).
const COMMENTS: u8 = 8;

/// What the runtime would generate for a parsed sub-pattern: its instruction
/// count, whether it can match the empty string (`rxg_nullable`), and its
/// deepest nesting of MARK/CHECK loops (`RxGen::max_depth`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Shape {
    insts: u64,
    nullable: bool,
    depth: u32,
}

impl Shape {
    const EMPTY: Shape = Shape {
        insts: 0,
        nullable: true,
        depth: 0,
    };
    const LEAF: Shape = Shape {
        insts: 1,
        nullable: false,
        depth: 0,
    };
    const ASSERT: Shape = Shape {
        insts: 1,
        nullable: true,
        depth: 0,
    };

    /// Concatenation (`RXN_CAT`).
    fn cat(self, next: Shape) -> Shape {
        Shape {
            insts: self.insts.saturating_add(next.insts),
            nullable: self.nullable && next.nullable,
            depth: self.depth.max(next.depth),
        }
    }

    /// Alternation (`rxg_alt`: SPLIT, left, JMP, right).
    fn alt(self, other: Shape) -> Shape {
        Shape {
            insts: self.insts.saturating_add(other.insts).saturating_add(2),
            nullable: self.nullable || other.nullable,
            depth: self.depth.max(other.depth),
        }
    }

    /// A capturing group (`RXN_GROUP`: two SAVE instructions).
    fn group(self) -> Shape {
        Shape {
            insts: self.insts.saturating_add(2),
            ..self
        }
    }

    /// `x{min,max}` (`rxg_repeat`); `max` None is unbounded, and a loop over a
    /// nullable body nests one MARK/CHECK level deeper.
    fn repeat(self, min: u64, max: Option<u64>) -> Shape {
        let marked = max.is_none() && self.nullable;
        let required = self.insts.saturating_mul(min);
        let rest = match max {
            // SPLIT, body, JMP, plus MARK/CHECK around a nullable body.
            None => self.insts.saturating_add(if marked { 4 } else { 2 }),
            Some(max) => (max - min).saturating_mul(self.insts.saturating_add(1)),
        };
        Shape {
            insts: required.saturating_add(rest),
            nullable: min == 0 || self.nullable,
            depth: self.depth + u32::from(marked),
        }
    }
}

/// A parsed atom. A `\Q…\E` quote keeps its character count because a
/// following quantifier applies to its last character only, as in Java.
enum Atom {
    Plain(Shape),
    Quote(u64),
}

/// A failure at a byte offset of the pattern.
struct Failure {
    kind: RegexErrorKind,
    message: &'static str,
    pos: usize,
}

/// Result of a recognizer step.
type Parse<T> = Result<T, Failure>;

/// The recursive-descent state, mirroring `RxParser`.
struct Recognizer<'a> {
    src: &'a str,
    pos: usize,
    flags: u8,
}

/// Checks a regex literal's pattern against the ADR-0022 dialect and limits.
///
/// # Errors
///
/// Returns a [`RegexError`] classified as [`RegexErrorKind::Dialect`] or
/// [`RegexErrorKind::Invalid`] with the runtime's message for the pattern.
pub(crate) fn check(source: &str) -> Result<(), RegexError> {
    if source.len() > MAX_SOURCE {
        return Err(invalid_message(
            "padrão regex inválido: fonte acima de 64 KiB",
        ));
    }
    let mut recognizer = Recognizer {
        src: source,
        pos: 0,
        flags: 0,
    };
    let shape = recognizer.parse().map_err(|f| failure_error(source, &f))?;
    // SAVE 0, the body, SAVE 1 and MATCH (`rx_build`).
    if shape.insts.saturating_add(3) > MAX_INSTS {
        return Err(invalid_message(
            "padrão regex inválido: programa acima de 65535 instruções",
        ));
    }
    if shape.depth > MAX_NULLABLE_DEPTH {
        return Err(invalid_message(&format!(
            "padrão regex inválido: repetições anuláveis aninhadas acima de {MAX_NULLABLE_DEPTH}"
        )));
    }
    Ok(())
}

/// The diagnostic of a rejected literal at `span`: E0150 or E0151.
pub(crate) fn diagnostic(error: &RegexError, span: Span) -> Diagnostic {
    let code = match error.kind {
        RegexErrorKind::Dialect => "E0150",
        RegexErrorKind::Invalid => "E0151",
    };
    Diagnostic::error(code, error.message.clone())
        .with_span(span)
        .with_help("ver o dialeto suportado em specs/adr/0022-native-regex-engine.md")
}

/// Lowers the regex literal `#"source"` at `span` to
/// `(clojure.core/__cljn-regex-literal "<source-id>:<offset>:source" "source")`,
/// the compiled-core call that compiles it on first evaluation and returns the
/// same Pattern afterwards (ADR-0022 §4); the key is [`site_key`].
///
/// # Errors
///
/// E0150 or E0151 at `span` when [`check`] rejects the pattern.
pub(crate) fn literal_form(source: &str, span: Span) -> Result<SForm, Diagnostic> {
    check_literal(source, span)?;
    let at = |node| Spanned::new(node, span);
    let key = site_key(span, source);
    Ok(at(Form::List(vec![
        at(Form::Symbol(Name::qualified(
            "clojure.core",
            "__cljn-regex-literal",
        ))),
        at(Form::Str(key)),
        at(Form::Str(source.to_string())),
    ])))
}

/// Checks the regex literal `#"source"` at `span` against the dialect.
///
/// # Errors
///
/// E0150 or E0151 at `span` when [`check`] rejects the pattern.
pub(crate) fn check_literal(source: &str, span: Span) -> Result<(), Diagnostic> {
    check(source).map_err(|error| diagnostic(&error, span))
}

/// The `"<source-id>:<offset>:source"` key of the regex literal `#"source"` at
/// `span`, under which `__cljn-regex-literal` caches its Pattern.
///
/// INVARIANT: macro expansion gives every expanded form the span of the macro
/// call, so several literals of one expansion share `span`; the pattern text
/// keeps their keys distinct (ADR-0028 G1, #981). Literals with the same text
/// in one expansion share a Pattern, where the JVM compiles one per occurrence.
pub(crate) fn site_key(span: Span, source: &str) -> String {
    format!("{}:{}:{source}", span.source, span.start)
}

/// An `Invalid` regex error with `message`.
fn invalid_message(message: &str) -> RegexError {
    RegexError {
        kind: RegexErrorKind::Invalid,
        message: message.to_string(),
    }
}

/// Formats a parse failure as `rx_error_value` does, with the UTF-16 index.
fn failure_error(source: &str, failure: &Failure) -> RegexError {
    let kind = match failure.kind {
        RegexErrorKind::Dialect => "construção regex fora do dialeto suportado",
        RegexErrorKind::Invalid => "padrão regex inválido",
    };
    let index = source[..failure.pos].encode_utf16().count();
    RegexError {
        kind: failure.kind,
        message: format!("{kind}: {} perto do índice {index}", failure.message),
    }
}

mod grammar;

#[cfg(test)]
#[path = "../tests/unit/regex_dialect/mod.rs"]
mod tests;
