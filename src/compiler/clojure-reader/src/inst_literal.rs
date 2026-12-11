//! Instant literals `#inst "timestamp"` (#90).
//!
//! Clojure 1.12.5 reads `#inst` with `clojure.instant/read-instant-date`, which
//! accepts only a string and matches it against the RFC 3339 subset
//!
//! ```text
//! yyyy[-MM[-dd[Thh[:mm[:ss[.fraction]]]]]][Z | (+|-)hh:mm]
//! ```
//!
//! with ASCII digits, where every omitted field takes its smallest value. It
//! then validates the fields in this order: month `1..=12`, day within the
//! month by the Gregorian leap-year rule, hour `0..=23`, minute `0..=59`,
//! second `0..=59` (or 60 when the minute is 59), offset hours `0..=23` and
//! offset minutes `0..=59`. Fraction digits past the ninth are ignored and the
//! instant keeps milliseconds only, as `java.util.Date` does.
//!
//! This reader applies the same grammar and checks while reading, computes the
//! milliseconds since the Unix epoch with [`crate::instant_calendar`], and
//! lowers the literal to a call of the compiled-core constructor:
//!
//! - `#inst "2026-01-02T03:04:05.678Z"` reads as
//!   `(clojure.core/__cljn-inst-literal 1767323045678)`.
//!
//! The call spans the whole literal, its operator the `#inst` tag and its
//! integer the value token, as `specs/READER_SPAN_SPEC.md` rule 6 requires.
//! A value that is not a string, or a timestamp the grammar or a check rejects,
//! is E0045 over the value.
//!
//! INVARIANT: the lowering is a call, so it builds an instant only where the
//! literal is evaluated; a quoted or syntax-quoted `#inst` stays the call form
//! instead of an instant, unlike the JVM.

use crate::instant_calendar::{days_in_month, gregorian_leap, LocalTimestamp};
use crate::Reader;
use clojure_diagnostics::Diagnostic;
use clojure_span::Span;
use clojure_syntax::{Form, Name, SForm};

/// The compiled-core function that builds an instant from epoch milliseconds.
const CONSTRUCTOR: &str = "__cljn-inst-literal";

/// Why `clojure.instant/read-instant-date` rejects a timestamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InstError {
    /// The text does not match the timestamp grammar.
    Syntax,
    /// A field is outside its range; the name is the field's.
    Range(&'static str),
}

/// The fields a timestamp spells, before range checks; omitted fields hold
/// their defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Fields {
    year: i64,
    month: i64,
    day: i64,
    hour: i64,
    minute: i64,
    second: i64,
    nanos: i64,
    /// `-1`, `0` (UTC) or `1`.
    offset_sign: i64,
    offset_hours: i64,
    offset_minutes: i64,
}

/// A cursor over the ASCII bytes of a timestamp.
struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    /// Consumes `byte` when it is next and reports whether it was.
    fn eat(&mut self, byte: u8) -> bool {
        let found = self.bytes.get(self.pos) == Some(&byte);
        self.pos += usize::from(found);
        found
    }

    /// Consumes exactly `count` ASCII digits and returns their value.
    fn digits(&mut self, count: usize) -> Option<i64> {
        let end = self.pos + count;
        let run = self.bytes.get(self.pos..end)?;
        if !run.iter().all(u8::is_ascii_digit) {
            return None;
        }
        self.pos = end;
        Some(
            run.iter()
                .fold(0, |value, digit| value * 10 + i64::from(digit - b'0')),
        )
    }

    /// Consumes a non-empty run of ASCII digits and returns it.
    fn digit_run(&mut self) -> Option<&'a [u8]> {
        let start = self.pos;
        while self.bytes.get(self.pos).is_some_and(u8::is_ascii_digit) {
            self.pos += 1;
        }
        (self.pos > start).then(|| &self.bytes[start..self.pos])
    }

    /// Whether every byte was consumed.
    fn at_end(&self) -> bool {
        self.pos == self.bytes.len()
    }
}

/// Parses `text` as `clojure.instant/read-instant-date` does and returns the
/// instant's milliseconds since the Unix epoch.
///
/// # Errors
///
/// [`InstError::Syntax`] when `text` does not match the grammar, otherwise the
/// [`InstError::Range`] of the first field that fails its check.
pub(crate) fn instant_millis(text: &str) -> Result<i64, InstError> {
    let fields = parse_fields(text).ok_or(InstError::Syntax)?;
    Ok(validated(fields)?.epoch_millis())
}

/// A timestamp split into its date-time part and its offset.
struct Split<'a> {
    /// `yyyy[-MM[-dd[Thh[:mm[:ss[.fraction]]]]]]`, unchecked.
    date_time: &'a [u8],
    /// `-1` or `1` for a `(+|-)hh:mm` offset, `0` for `Z` or none.
    sign: i64,
    /// The `hh:mm` of a signed offset.
    offset: Option<&'a [u8]>,
}

/// Matches `text` against the timestamp grammar. The offset is split off the
/// end first: a trailing `Z` or `(+|-)hh:mm` can never end a date or time, so
/// the split is unambiguous, like the backtracking JVM pattern.
fn parse_fields(text: &str) -> Option<Fields> {
    let split = split_offset(text.as_bytes());
    let mut fields = parse_date_time(split.date_time)?;
    if let Some(offset) = split.offset {
        let mut cursor = Cursor {
            bytes: offset,
            pos: 0,
        };
        fields.offset_hours = cursor.digits(2)?;
        cursor.eat(b':').then_some(())?;
        fields.offset_minutes = cursor.digits(2)?;
    }
    fields.offset_sign = split.sign;
    Some(fields)
}

/// Splits a trailing `Z` or `(+|-)hh:mm` off a timestamp. The `hh` and `mm`
/// digits are checked later, with the rest of the grammar.
fn split_offset(bytes: &[u8]) -> Split<'_> {
    let whole = Split {
        date_time: bytes,
        sign: 0,
        offset: None,
    };
    if let Some(date_time) = bytes.strip_suffix(b"Z") {
        return Split { date_time, ..whole };
    }
    let Some(at) = bytes.len().checked_sub(6) else {
        return whole;
    };
    let sign = match bytes[at] {
        b'+' => 1,
        b'-' => -1,
        _ => return whole,
    };
    if bytes[at + 3] != b':' {
        return whole;
    }
    Split {
        date_time: &bytes[..at],
        sign,
        offset: Some(&bytes[at + 1..]),
    }
}

/// Stores one parsed field of a timestamp.
type StoreField = fn(&mut Fields, i64);

/// Matches `yyyy[-MM[-dd[Thh[:mm[:ss[.fraction]]]]]]` against all of `bytes`.
fn parse_date_time(bytes: &[u8]) -> Option<Fields> {
    let mut cursor = Cursor { bytes, pos: 0 };
    let mut fields = Fields {
        year: cursor.digits(4)?,
        month: 1,
        day: 1,
        hour: 0,
        minute: 0,
        second: 0,
        nanos: 0,
        offset_sign: 0,
        offset_hours: 0,
        offset_minutes: 0,
    };
    let steps: [(u8, StoreField); 5] = [
        (b'-', |f, v| f.month = v),
        (b'-', |f, v| f.day = v),
        (b'T', |f, v| f.hour = v),
        (b':', |f, v| f.minute = v),
        (b':', |f, v| f.second = v),
    ];
    for (separator, store) in steps {
        if !cursor.eat(separator) {
            return cursor.at_end().then_some(fields);
        }
        store(&mut fields, cursor.digits(2)?);
    }
    if cursor.eat(b'.') {
        fields.nanos = nanos_of(cursor.digit_run()?);
    }
    cursor.at_end().then_some(fields)
}

/// Nanoseconds of a fraction: its first nine digits, padded with zeros on the
/// right, as `clojure.instant` reads them.
fn nanos_of(fraction: &[u8]) -> i64 {
    (0..9).fold(0, |value, index| {
        let digit = fraction
            .get(index)
            .map_or(0, |digit| i64::from(digit - b'0'));
        value * 10 + digit
    })
}

/// Checks `fields` in the order of `clojure.instant/validated` and returns the
/// local timestamp they denote.
fn validated(fields: Fields) -> Result<LocalTimestamp, InstError> {
    let last_day = days_in_month(fields.month, gregorian_leap(fields.year));
    let last_second = if fields.minute == 59 { 60 } else { 59 };
    for (name, value, high) in [
        ("months", fields.month, 12),
        ("days", fields.day, last_day),
        ("hours", fields.hour, 23),
        ("minutes", fields.minute, 59),
        ("seconds", fields.second, last_second),
        ("offset-hours", fields.offset_hours, 23),
        ("offset-minutes", fields.offset_minutes, 59),
    ] {
        let low = i64::from(matches!(name, "months" | "days"));
        if !(low..=high).contains(&value) {
            return Err(InstError::Range(name));
        }
    }
    let seconds = (fields.hour * 60 + fields.minute) * 60 + fields.second;
    Ok(LocalTimestamp {
        year: fields.year,
        month: fields.month,
        day: fields.day,
        time_millis: seconds * 1000 + fields.nanos / 1_000_000,
        offset_minutes: fields.offset_sign * (fields.offset_hours * 60 + fields.offset_minutes),
    })
}

impl Reader<'_> {
    /// Lowers `#inst value`, whose tag spans `tag_span`, to the call of the
    /// compiled-core instant constructor with the epoch milliseconds of `value`.
    ///
    /// # Errors
    ///
    /// E0045 over `value` when it is not a string or not a valid timestamp.
    pub(super) fn inst_literal(&self, value: SForm, tag_span: Span) -> Result<SForm, Diagnostic> {
        let Form::Str(text) = &value.node else {
            return Err(self.inst_error(
                format!("`#inst` exige uma string, encontrado `{}`", value.node),
                "escreva o instante entre aspas, como em `#inst \"2026-01-01T00:00:00Z\"`".into(),
                value.span,
            ));
        };
        let millis = instant_millis(text).map_err(|error| {
            self.inst_error(
                format!("instante inválido: `{text}`"),
                invalid_help(error),
                value.span,
            )
        })?;
        let constructor = SForm::new(
            Form::Symbol(Name::qualified("clojure.core", CONSTRUCTOR)),
            tag_span,
        );
        let argument = SForm::new(Form::Int(millis), value.span);
        let span = Span::new(self.src, tag_span.start, value.span.end);
        Ok(SForm::new(Form::List(vec![constructor, argument]), span))
    }

    /// Builds E0045 with `message` and `help` over the `#inst` value at `span`.
    fn inst_error(&self, message: String, help: String, span: Span) -> Diagnostic {
        self.err("E0045", message, span).with_help(help)
    }
}

/// The help text that explains `error` to the user.
fn invalid_help(error: InstError) -> String {
    match error {
        InstError::Syntax => {
            "use o formato `aaaa[-MM[-dd[Thh[:mm[:ss[.fração]]]]]][Z|±hh:mm]`".into()
        }
        InstError::Range(field) => format!("o campo `{field}` está fora do intervalo válido"),
    }
}

#[cfg(test)]
#[path = "../tests/unit/inst_literal/mod.rs"]
mod tests;
