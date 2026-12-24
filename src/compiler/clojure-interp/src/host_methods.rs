//! Build-time instance-method calls on strings and exceptions (#1224).
//!
//! A macro helper may call `(.substring s 1)` or `(.length s)`, as
//! camel-snake-kebab's separators do. The interpreter has no reflection, so
//! each supported method is a native named `.method`, which an operator
//! symbol of that name resolves to; its first argument is the receiver.
//! String indices count UTF-16 code units, as on the JVM. The methods are:
//!
//! - on strings: `length`, `isEmpty`, `charAt`, `substring` (1 or 2
//!   indices), `indexOf` and `lastIndexOf` (of a string or a character),
//!   `contains`, `startsWith`, `endsWith`, `toUpperCase`, `toLowerCase`,
//!   `trim` and `equals`;
//! - on exceptions: `getMessage`.
//!
//! Any other method, or a receiver of another type, fails with the method
//! name; the JVM would find the method by reflection.

use crate::Interp;
use clojure_value::{NativeFn, Value};

/// Signature of a string method: the receiver's UTF-16 units and the
/// remaining arguments.
type StringMethod = fn(&[u16], &[Value]) -> Result<Value, String>;

/// The string methods, by name.
const STRING_METHODS: [(&str, StringMethod); 13] = [
    ("length", length),
    ("isEmpty", is_empty),
    ("charAt", char_at),
    ("substring", substring),
    ("indexOf", index_of),
    ("lastIndexOf", last_index_of),
    ("contains", contains),
    ("startsWith", starts_with),
    ("endsWith", ends_with),
    ("toUpperCase", to_upper_case),
    ("toLowerCase", to_lower_case),
    ("trim", trim),
    ("equals", equals),
];

/// Installs one `.method` native per supported method.
pub(crate) fn install(it: &mut Interp) {
    for (method, run) in STRING_METHODS {
        let name = format!(".{method}");
        let call = move |args: &[Value]| match args.split_first() {
            Some((Value::Str(receiver), rest)) => {
                run(&receiver.encode_utf16().collect::<Vec<_>>(), rest)
            }
            Some((other, _)) => Err(unsupported(method, other)),
            None => Err(format!(".{method} requer o objeto receptor")),
        };
        it.define(name.clone(), Value::Native(NativeFn::new(name, call)));
    }
    let get_message = |args: &[Value]| match args {
        [Value::Exception(thrown)] => Ok(thrown
            .message
            .as_ref()
            .map_or(Value::Nil, |text| Value::Str(text.clone()))),
        [other, ..] => Err(unsupported("getMessage", other)),
        [] => Err(".getMessage requer o objeto receptor".to_string()),
    };
    it.define(
        ".getMessage",
        Value::Native(NativeFn::new(".getMessage", get_message)),
    );
}

/// The error for `method` called on a receiver that lacks it.
fn unsupported(method: &str, receiver: &Value) -> String {
    format!(
        "método .{method} não suportado em build-time para {}",
        clojure_value::pr_str(receiver)
    )
}

/// A string value of UTF-16 units; unpaired surrogates become U+FFFD.
fn text(units: &[u16]) -> Value {
    Value::Str(String::from_utf16_lossy(units).into())
}

/// A JVM `int` result.
fn int(count: usize) -> Value {
    Value::Int(i64::try_from(count).unwrap_or(i64::MAX))
}

/// The UTF-16 units of a string argument, or of a character argument when
/// `chars` allows one.
fn units_arg(method: &str, value: Option<&Value>, chars: bool) -> Result<Vec<u16>, String> {
    match value {
        Some(Value::Str(text)) => Ok(text.encode_utf16().collect()),
        Some(Value::Char(c)) if chars => Ok(c.encode_utf16(&mut [0; 2]).to_vec()),
        _ => Err(format!(".{method} requer uma string como argumento")),
    }
}

/// An index argument, which must be an integer.
fn index_arg(method: &str, value: Option<&Value>) -> Result<i64, String> {
    match value {
        Some(Value::Int(index)) => Ok(*index),
        _ => Err(format!(".{method} requer um índice inteiro")),
    }
}

/// `index` as a position of `units`, at most `len`; the JVM's
/// `StringIndexOutOfBoundsException` text otherwise.
fn position(index: i64, len: usize, message: impl Fn() -> String) -> Result<usize, String> {
    usize::try_from(index)
        .ok()
        .filter(|&at| at <= len)
        .ok_or_else(message)
}

fn length(units: &[u16], _: &[Value]) -> Result<Value, String> {
    Ok(int(units.len()))
}

fn is_empty(units: &[u16], _: &[Value]) -> Result<Value, String> {
    Ok(Value::Bool(units.is_empty()))
}

/// `(.charAt s i)`: the UTF-16 unit at `i` as a character.
fn char_at(units: &[u16], args: &[Value]) -> Result<Value, String> {
    let index = index_arg("charAt", args.first())?;
    let message = || format!("Index {index} out of bounds for length {}", units.len());
    let at = position(index, units.len(), message)?;
    let unit = units.get(at).copied().ok_or_else(message)?;
    Ok(Value::Char(
        char::from_u32(unit.into()).unwrap_or('\u{fffd}'),
    ))
}

/// `(.substring s begin)` and `(.substring s begin end)`.
fn substring(units: &[u16], args: &[Value]) -> Result<Value, String> {
    let begin = index_arg("substring", args.first())?;
    let end = match args.get(1) {
        Some(value) => index_arg("substring", Some(value))?,
        None => int_len(units),
    };
    let message = || format!("begin {begin}, end {end}, length {}", units.len());
    let from = position(begin, units.len(), message)?;
    let to = position(end, units.len(), message)?;
    let slice = units.get(from..to).ok_or_else(message)?;
    Ok(text(slice))
}

/// The length of `units` as an index.
fn int_len(units: &[u16]) -> i64 {
    i64::try_from(units.len()).unwrap_or(i64::MAX)
}

/// `(.indexOf s part)`: the first UTF-16 index of `part`, or -1.
fn index_of(units: &[u16], args: &[Value]) -> Result<Value, String> {
    let part = units_arg("indexOf", args.first(), true)?;
    Ok(found(find(units, &part, false)))
}

/// `(.lastIndexOf s part)`: the last UTF-16 index of `part`, or -1.
fn last_index_of(units: &[u16], args: &[Value]) -> Result<Value, String> {
    let part = units_arg("lastIndexOf", args.first(), true)?;
    Ok(found(find(units, &part, true)))
}

/// An index result, -1 when absent.
fn found(index: Option<usize>) -> Value {
    index.map_or(Value::Int(-1), int)
}

/// The first, or with `last` the last, index of `part` in `units`.
fn find(units: &[u16], part: &[u16], last: bool) -> Option<usize> {
    if part.is_empty() {
        return Some(if last { units.len() } else { 0 });
    }
    let mut matches = units.windows(part.len()).enumerate();
    let is_match = |(_, window): &(usize, &[u16])| *window == part;
    let hit = if last {
        matches.rfind(is_match)
    } else {
        matches.find(is_match)
    };
    hit.map(|(index, _)| index)
}

fn contains(units: &[u16], args: &[Value]) -> Result<Value, String> {
    let part = units_arg("contains", args.first(), false)?;
    Ok(Value::Bool(find(units, &part, false).is_some()))
}

fn starts_with(units: &[u16], args: &[Value]) -> Result<Value, String> {
    let part = units_arg("startsWith", args.first(), false)?;
    Ok(Value::Bool(units.starts_with(&part)))
}

fn ends_with(units: &[u16], args: &[Value]) -> Result<Value, String> {
    let part = units_arg("endsWith", args.first(), false)?;
    Ok(Value::Bool(units.ends_with(&part)))
}

fn to_upper_case(units: &[u16], _: &[Value]) -> Result<Value, String> {
    Ok(Value::Str(
        String::from_utf16_lossy(units).to_uppercase().into(),
    ))
}

fn to_lower_case(units: &[u16], _: &[Value]) -> Result<Value, String> {
    Ok(Value::Str(
        String::from_utf16_lossy(units).to_lowercase().into(),
    ))
}

/// `(.trim s)`: without leading and trailing units up to U+0020, as the JVM.
fn trim(units: &[u16], _: &[Value]) -> Result<Value, String> {
    let kept = |unit: &u16| *unit > 0x20;
    let start = units.iter().position(kept).unwrap_or(units.len());
    let end = units.iter().rposition(kept).map_or(start, |last| last + 1);
    Ok(text(units.get(start..end).unwrap_or_default()))
}

/// `(.equals s other)`: true only for an equal string.
fn equals(units: &[u16], args: &[Value]) -> Result<Value, String> {
    Ok(Value::Bool(match args.first() {
        Some(Value::Str(other)) => other.encode_utf16().eq(units.iter().copied()),
        _ => false,
    }))
}

#[cfg(test)]
#[path = "../tests/unit/host_methods/mod.rs"]
mod tests;
