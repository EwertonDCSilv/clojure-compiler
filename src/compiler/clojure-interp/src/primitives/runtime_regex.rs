//! The runtime's regex-engine primitives (`runtime/99_regex_match.c`), which
//! the compiled core's `java.util.regex.Pattern` and `Matcher` members call
//! (#1281).
//!
//! The compiled-core functions the interpreter loads on demand, such as
//! `.matcher`, `.group`, `.pattern` and `Pattern/compile`, read a Pattern's
//! slot 1 as its engine program and call `__cljn-regex-compile`,
//! `__cljn-regex-find`, `__cljn-regex-matches`, `__cljn-regex-slice` and
//! `__cljn-regex-next`, as the executable calls the C runtime. Here the
//! program is the interpreter's regex value itself, matched with
//! [`crate::pattern`], and a cursor is a code-point index into the subject
//! where the runtime's is a byte offset: both are opaque to the compiled
//! core, which only passes them back to these primitives. An engine match is
//! the vector `[start end g0 g1 ...]` of the whole match's cursors and each
//! group's text, nil for a group that did not participate.

use super::install_fn;
use crate::pattern::{Match, Pattern};
use crate::Interp;
use clojure_value::{PVec, Value};

/// Installs the regex-engine primitives.
pub(super) fn install(it: &mut Interp) {
    install_fn(it, "__cljn-regex-compile", compile);
    install_fn(it, "__cljn-regex-find", find);
    install_fn(it, "__cljn-regex-matches", matches);
    install_fn(it, "__cljn-regex-slice", slice);
    install_fn(it, "__cljn-regex-next", next);
}

/// `(__cljn-regex-compile source)`: the program of pattern string `source`,
/// or the message of why it does not compile, as a string.
fn compile(args: &[Value]) -> Result<Value, String> {
    let Some(Value::Str(source)) = args.first() else {
        return Err("regex: esperava o texto do padrão".to_string());
    };
    Ok(match Pattern::compile(source) {
        Ok(_) => Value::Regex(source.as_ref().into()),
        Err(message) => Value::Str(message.into()),
    })
}

/// The compiled pattern of program `value` and the code points of subject
/// `subject`.
fn operands(
    value: Option<&Value>,
    subject: Option<&Value>,
) -> Result<(Pattern, Vec<char>), String> {
    match (value, subject) {
        (Some(Value::Regex(source)), Some(Value::Str(text))) => {
            Ok((Pattern::compile(source)?, text.chars().collect()))
        }
        _ => Err("regex: esperava um programa e uma string".to_string()),
    }
}

/// A cursor argument: a code-point index from 0 to `len`.
fn cursor(value: Option<&Value>, len: usize) -> Result<usize, String> {
    match value {
        Some(Value::Int(at)) => usize::try_from(*at).ok().filter(|&at| at <= len),
        _ => None,
    }
    .ok_or_else(|| "regex: posição inicial inválida".to_string())
}

/// A cursor result.
fn int(at: usize) -> Value {
    Value::Int(i64::try_from(at).unwrap_or(i64::MAX))
}

/// The engine match vector of `found` in `text`, or nil without one.
fn engine_match(text: &[char], found: Option<Match>) -> Value {
    let Some(found) = found else {
        return Value::Nil;
    };
    let Some(Some((start, end))) = found.first().copied() else {
        return Value::Nil;
    };
    let group = |span: &Option<(usize, usize)>| {
        span.and_then(|(from, to)| text.get(from..to))
            .map_or(Value::Nil, |part| {
                Value::str(part.iter().collect::<String>())
            })
    };
    let items = [int(start), int(end)]
        .into_iter()
        .chain(found.iter().map(group));
    Value::Vector(items.collect::<PVec>())
}

/// `(__cljn-regex-find program s start)`: the leftmost-first match of
/// `program` in `s` at or after cursor `start`, or nil.
fn find(args: &[Value]) -> Result<Value, String> {
    let (pattern, text) = operands(args.first(), args.get(1))?;
    let start = cursor(args.get(2), text.len())?;
    Ok(engine_match(&text, pattern.find(&text, start)))
}

/// `(__cljn-regex-matches program s)`: the match of `program` against the
/// whole of `s`, or nil.
fn matches(args: &[Value]) -> Result<Value, String> {
    let (pattern, text) = operands(args.first(), args.get(1))?;
    Ok(engine_match(&text, pattern.matches(&text)))
}

/// `(__cljn-regex-slice s from to)`: the text of `s` between cursors `from`
/// and `to`, nil meaning the end.
fn slice(args: &[Value]) -> Result<Value, String> {
    let Some(Value::Str(subject)) = args.first() else {
        return Err("regex: esperava string".to_string());
    };
    let text: Vec<char> = subject.chars().collect();
    let from = cursor(args.get(1), text.len())?;
    let to = match args.get(2) {
        None | Some(Value::Nil) => text.len(),
        end => cursor(end, text.len())?,
    };
    let part = text.get(from..to).ok_or("regex: posições inválidas")?;
    Ok(Value::str(part.iter().collect::<String>()))
}

/// `(__cljn-regex-next s pos)`: the cursor after the code point at `pos`,
/// or nil at the end of `s`.
fn next(args: &[Value]) -> Result<Value, String> {
    let Some(Value::Str(subject)) = args.first() else {
        return Err("regex: esperava string".to_string());
    };
    let len = subject.chars().count();
    let at = cursor(args.get(1), len)?;
    Ok(if at < len { int(at + 1) } else { Value::Nil })
}

#[cfg(test)]
#[path = "../../tests/unit/runtime_regex/mod.rs"]
mod tests;
