//! UUID literals `#uuid "text"` (#91).
//!
//! Clojure 1.12.5 reads `#uuid` with `clojure.uuid/default-uuid-reader`, which
//! rejects a non-string value and otherwise calls `java.util.UUID/fromString`.
//! On JDK 21 that parser is lenient: the text has at most 36 UTF-16 units and
//! exactly four dashes, and each of the five groups is a signed 64-bit
//! hexadecimal number, with an optional `+`, whose low 32, 16, 16, 16 and 48
//! bits form the UUID. So `"1-2-3-4-5"` is
//! `00000001-0002-0003-0004-000000000005`, and the extra high digits of a
//! wide group are dropped.
//!
//! This reader applies the same grammar while reading and lowers the literal to
//! a call of the compiled-core constructor with the canonical lower-case text:
//!
//! - `#uuid "550E8400-E29B-41D4-A716-446655440000"` reads as
//!   `(clojure.core/__cljn-uuid-literal "550e8400-e29b-41d4-a716-446655440000")`.
//!
//! The call spans the whole literal, its operator the `#uuid` tag and its
//! string the value token, as `specs/READER_SPAN_SPEC.md` rule 6 requires.
//! A value that is not a string, or a string the grammar rejects, is E0044 over
//! the value.
//!
//! INVARIANT: the lowering is a call, so it builds a UUID only where the
//! literal is evaluated; a quoted or syntax-quoted `#uuid` stays the call form
//! instead of a UUID, unlike the JVM. Group digits are ASCII hexadecimal only:
//! the JDK also accepts other Unicode decimal digits, which this reader rejects.
//!
//! INVARIANT: the runtime's `UUID/fromString` (`runtime/98_host_objects.c`,
//! #896) applies the same grammar; a change here must change it too.

use crate::Reader;
use clojure_diagnostics::Diagnostic;
use clojure_span::Span;
use clojure_syntax::{Form, Name, SForm};

/// The compiled-core function that builds a UUID from its canonical text.
const CONSTRUCTOR: &str = "__cljn-uuid-literal";

/// The largest UUID text `java.util.UUID/fromString` accepts, in UTF-16 units.
const MAX_TEXT_UNITS: usize = 36;

/// Bit width of each dash-separated group, most significant first.
const GROUP_BITS: [u32; 5] = [32, 16, 16, 16, 48];

/// Why `java.util.UUID/fromString` rejects a UUID text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UuidError {
    /// More than 36 UTF-16 units.
    TooLarge,
    /// Not exactly four dashes.
    Shape,
    /// A group that is empty, has a digit that is not hexadecimal, or exceeds a
    /// signed 64-bit value.
    Group,
}

/// Parses `text` as JDK 21 `UUID.fromString` does and returns the UUID's
/// canonical form: lower-case hexadecimal groups of 8, 4, 4, 4 and 12 digits.
///
/// # Errors
///
/// The [`UuidError`] that names the first rule `text` breaks.
pub(crate) fn canonical_uuid(text: &str) -> Result<String, UuidError> {
    if text.encode_utf16().count() > MAX_TEXT_UNITS {
        return Err(UuidError::TooLarge);
    }
    let groups: Vec<&str> = text.split('-').collect();
    if groups.len() != GROUP_BITS.len() {
        return Err(UuidError::Shape);
    }
    let mut bits: u128 = 0;
    for (group, width) in groups.into_iter().zip(GROUP_BITS) {
        // `i64::from_str_radix` accepts an optional sign and ASCII digits, like
        // `Long.parseLong`; a group never holds `-`, so it is non-negative.
        let value = i64::from_str_radix(group, 16).map_err(|_| UuidError::Group)?;
        let mask = (1u128 << width) - 1;
        bits = (bits << width) | (value as u128 & mask);
    }
    let hex = format!("{bits:032x}");
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

impl Reader<'_> {
    /// Lowers `#uuid value`, whose tag spans `tag_span`, to the call of the
    /// compiled-core UUID constructor with the canonical text of `value`.
    ///
    /// # Errors
    ///
    /// E0044 over `value` when it is not a string or not a valid UUID text.
    pub(super) fn uuid_literal(&self, value: SForm, tag_span: Span) -> Result<SForm, Diagnostic> {
        let Form::Str(text) = &value.node else {
            return Err(self.uuid_error(
                format!("`#uuid` exige uma string, encontrado `{}`", value.node),
                "escreva o UUID entre aspas, como em `#uuid \"550e8400-e29b-41d4-a716-446655440000\"`",
                value.span,
            ));
        };
        let canonical = canonical_uuid(text).map_err(|error| {
            self.uuid_error(
                format!("string UUID inválida: `{text}`"),
                invalid_help(error),
                value.span,
            )
        })?;
        let constructor = SForm::new(
            Form::Symbol(Name::qualified("clojure.core", CONSTRUCTOR)),
            tag_span,
        );
        let argument = SForm::new(Form::Str(canonical), value.span);
        let span = Span::new(self.src, tag_span.start, value.span.end);
        Ok(SForm::new(Form::List(vec![constructor, argument]), span))
    }

    /// Builds E0044 with `message` and `help` over the `#uuid` value at `span`.
    fn uuid_error(&self, message: String, help: &str, span: Span) -> Diagnostic {
        self.err("E0044", message, span).with_help(help)
    }
}

/// The help text that explains `error` to the user.
fn invalid_help(error: UuidError) -> &'static str {
    match error {
        UuidError::TooLarge => "uma string UUID tem no máximo 36 caracteres",
        UuidError::Shape => "um UUID tem cinco grupos hexadecimais separados por quatro `-`",
        UuidError::Group => {
            "cada grupo do UUID deve ter dígitos hexadecimais que caibam em 64 bits"
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/uuid_literal/mod.rs"]
mod tests;
