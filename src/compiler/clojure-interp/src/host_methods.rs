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
//!   `trim` and `equals`; `indexOf` and `lastIndexOf` also take a code
//!   point, as `indexOf(int ch)`;
//! - on string builders: `length`, `charAt`, `substring`, `indexOf` and
//!   `lastIndexOf`, over their text;
//! - on host values such as UUIDs and dates: `equals`, by their class and
//!   text;
//! - on exceptions: `getMessage`.
//!
//! Any other method, or a receiver of another type, fails with the method
//! name; the JVM would find the method by reflection.

use crate::Interp;
use clojure_value::{utf16, NativeFn, Text, Value};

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

/// The methods a `java.lang.StringBuilder` shares with a string, which run
/// on its text (#1281).
const BUILDER_METHODS: [&str; 5] = ["length", "charAt", "substring", "indexOf", "lastIndexOf"];

/// The text of `value` when it is a string builder.
fn builder_text(value: &Value) -> Option<Text> {
    match value {
        Value::Host(object) if object.class == "java.lang.StringBuilder" => match object.slot(0) {
            Some(Value::Str(text)) => Some(text),
            _ => None,
        },
        _ => None,
    }
}

/// Installs one `.method` native per supported method.
pub(crate) fn install(it: &mut Interp) {
    let clock = "__cljn-host-System-nanoTime-0";
    it.define(clock, Value::Native(NativeFn::new(clock, nano_time)));
    for (method, run) in STRING_METHODS {
        let name = format!(".{method}");
        let call = move |args: &[Value]| match args.split_first() {
            Some((Value::Str(receiver), rest)) => text_method(method, receiver, rest)
                .unwrap_or_else(|| {
                    run(&utf16::units(receiver), rest).map(|result| unchanged_or(receiver, result))
                }),
            Some((receiver, rest)) if BUILDER_METHODS.contains(&method) => {
                match builder_text(receiver) {
                    Some(text) => run(&utf16::units(&text), rest),
                    None => Err(unsupported(method, receiver)),
                }
            }
            Some((receiver @ Value::Host(_), rest)) if method == "equals" => {
                Ok(Value::Bool(rest.first() == Some(receiver)))
            }
            Some((other, _)) => Err(unsupported(method, other)),
            None => Err(format!(".{method} requer o objeto receptor")),
        };
        it.define(name.clone(), Value::Native(NativeFn::new(name, call)));
    }
    let get_message = |args: &[Value]| match args {
        [Value::Exception(thrown)] => Ok(thrown.message.as_ref().map_or(Value::Nil, Value::str)),
        [other, ..] => Err(unsupported("getMessage", other)),
        [] => Err(".getMessage requer o objeto receptor".to_string()),
    };
    it.define(
        ".getMessage",
        Value::Native(NativeFn::new(".getMessage", get_message)),
    );
}

/// Reads monotonic nanoseconds relative to the first clock read in this process.
fn nano_time(args: &[Value]) -> Result<Value, String> {
    use std::sync::OnceLock;
    use std::time::Instant;

    static EPOCH: OnceLock<Instant> = OnceLock::new();
    if !args.is_empty() {
        return Err("System/nanoTime não recebe argumentos".to_owned());
    }
    let nanos = EPOCH.get_or_init(Instant::now).elapsed().as_nanos();
    Ok(Value::Int(nanos as i64))
}

impl Interp {
    /// The call of the compiled core's member `__cljn-host-<method>-<arity>`
    /// for a `.method` native that rejected its host-object receiver, such
    /// as `.length` of a `java.io.File` (#1358), or `None` when the receiver
    /// is no host object or the compiled core has no such member.
    pub(crate) fn host_member_fallback(
        &mut self,
        native: &str,
        args: &[Value],
        span: Option<clojure_span::Span>,
    ) -> Option<crate::E> {
        let method = native.strip_prefix('.')?;
        let (Value::Host(_), rest) = args.split_first()? else {
            return None;
        };
        let member = format!("__cljn-host-{method}-{}", rest.len());
        let qualified = clojure_syntax::Name::qualified(crate::namespace::CORE_NS, &member);
        if self.global(&qualified).is_none() && !self.load_on_demand(&qualified).ok()? {
            return None;
        }
        let function = self.global(&qualified)?.clone();
        Some(self.invoke(&function, args.to_vec(), span))
    }
}

/// The receiver itself when a method's string `result` equals it, as
/// `String.trim`, `substring(0)` and the case conversions return `this`, so
/// `identical?` sees the receiver; otherwise `result`.
fn unchanged_or(receiver: &Text, result: Value) -> Value {
    match &result {
        Value::Str(text) if text == receiver => Value::Str(receiver.clone()),
        _ => result,
    }
}

/// The error for `method` called on a receiver that lacks it.
fn unsupported(method: &str, receiver: &Value) -> String {
    format!(
        "método .{method} não suportado em build-time para {}",
        clojure_value::pr_str(receiver)
    )
}

/// A string value of UTF-16 units, a lone surrogate kept as its escape
/// (#1283).
fn text(units: &[u16]) -> Value {
    Value::Str(utf16::from_units(units).into())
}

/// A JVM `int` result.
fn int(count: usize) -> Value {
    Value::Int(i64::try_from(count).unwrap_or(i64::MAX))
}

/// The UTF-16 units of a string argument, or when `chars` allows one, of
/// a character or of a code point, as the JVM's `indexOf(int ch)`.
fn units_arg(method: &str, value: Option<&Value>, chars: bool) -> Result<Vec<u16>, String> {
    match value {
        Some(Value::Str(text)) => Ok(utf16::units(text)),
        Some(Value::Char(c)) if chars => Ok(utf16::units(c.encode_utf8(&mut [0; 4]))),
        Some(Value::Int(code)) if chars => code_point_units(method, *code),
        _ => Err(format!(".{method} requer uma string como argumento")),
    }
}

/// The UTF-16 units of code point `code`; a lone surrogate is one unit.
fn code_point_units(method: &str, code: i64) -> Result<Vec<u16>, String> {
    let code = u32::try_from(code)
        .ok()
        .filter(|&code| code <= 0x10FFFF)
        .ok_or_else(|| format!(".{method} requer um código de caractere válido"))?;
    // A valid code point that is not a char is a surrogate, below 0x10000.
    Ok(match char::from_u32(code) {
        Some(c) => c.encode_utf16(&mut [0; 2]).to_vec(),
        None => vec![u16::try_from(code).unwrap_or(0xFFFD)],
    })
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

/// The string methods that read the facts [`Text`] keeps without copying
/// the units (#1361): `length` and `isEmpty` in O(1), and `charAt`, O(1) on
/// ASCII text; `None` for the other methods.
fn text_method(method: &str, text: &Text, args: &[Value]) -> Option<Result<Value, String>> {
    let len = text.unit_count();
    match method {
        "length" => Some(Ok(int(len))),
        "isEmpty" => Some(Ok(Value::Bool(len == 0))),
        "charAt" => Some(index_arg("charAt", args.first()).and_then(|index| {
            let message = || format!("Index {index} out of bounds for length {len}");
            let at = usize::try_from(index).map_err(|_| message())?;
            text.unit_at(at).map(Value::Char).ok_or_else(message)
        })),
        _ => None,
    }
}

/// `(.charAt s i)`: the UTF-16 unit at `i` as a character.
fn char_at(units: &[u16], args: &[Value]) -> Result<Value, String> {
    let index = index_arg("charAt", args.first())?;
    let message = || format!("Index {index} out of bounds for length {}", units.len());
    let at = position(index, units.len(), message)?;
    let unit = units.get(at).copied().ok_or_else(message)?;
    Ok(Value::Char(utf16::unit_char(unit)))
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

/// `(.indexOf s part)` and `(.indexOf s part from)`: the first UTF-16 index
/// of `part` at or after `from` (0 by default, a negative one counting as
/// 0), or -1.
fn index_of(units: &[u16], args: &[Value]) -> Result<Value, String> {
    let part = units_arg("indexOf", args.first(), true)?;
    let from = from_arg("indexOf", args.get(1), 0)?;
    let from = usize::try_from(from).unwrap_or(0);
    Ok(found(find_from(units, &part, from)))
}

/// `(.lastIndexOf s part)` and `(.lastIndexOf s part from)`: the last UTF-16
/// index of `part` at or before `from` (the end by default), or -1.
fn last_index_of(units: &[u16], args: &[Value]) -> Result<Value, String> {
    let part = units_arg("lastIndexOf", args.first(), true)?;
    let from = from_arg("lastIndexOf", args.get(1), int_len(units))?;
    Ok(found(find_last(units, &part, from)))
}

/// The optional start index argument `value`, or `default`.
fn from_arg(method: &str, value: Option<&Value>, default: i64) -> Result<i64, String> {
    value.map_or(Ok(default), |value| index_arg(method, Some(value)))
}

/// An index result, -1 when absent.
fn found(index: Option<usize>) -> Value {
    index.map_or(Value::Int(-1), int)
}

/// Whether `part` occurs in `units` at `index`.
fn occurs_at(units: &[u16], part: &[u16], index: usize) -> bool {
    units.get(index..index + part.len()) == Some(part)
}

/// The first index of `part` in `units` at or after `from`; an empty
/// `part` is found at `from`, at most the length, as on the JVM.
fn find_from(units: &[u16], part: &[u16], from: usize) -> Option<usize> {
    if part.is_empty() {
        return Some(from.min(units.len()));
    }
    let last = units.len().checked_sub(part.len())?;
    (from..=last).find(|&index| occurs_at(units, part, index))
}

/// The last index of `part` in `units` at or before `from`.
fn find_last(units: &[u16], part: &[u16], from: i64) -> Option<usize> {
    let last = units.len().checked_sub(part.len())?;
    let start = usize::try_from(from).ok()?.min(last);
    (0..=start)
        .rev()
        .find(|&index| occurs_at(units, part, index))
}

fn contains(units: &[u16], args: &[Value]) -> Result<Value, String> {
    let part = units_arg("contains", args.first(), false)?;
    Ok(Value::Bool(find_from(units, &part, 0).is_some()))
}

/// `(.startsWith s prefix)` and `(.startsWith s prefix offset)`: whether
/// `prefix` occurs at UTF-16 index `offset`, false outside the string.
fn starts_with(units: &[u16], args: &[Value]) -> Result<Value, String> {
    let part = units_arg("startsWith", args.first(), false)?;
    let offset = from_arg("startsWith", args.get(1), 0)?;
    let at = usize::try_from(offset).ok().filter(|&at| at <= units.len());
    Ok(Value::Bool(
        at.is_some_and(|at| units[at..].starts_with(&part)),
    ))
}

fn ends_with(units: &[u16], args: &[Value]) -> Result<Value, String> {
    let part = units_arg("endsWith", args.first(), false)?;
    Ok(Value::Bool(units.ends_with(&part)))
}

fn to_upper_case(units: &[u16], _: &[Value]) -> Result<Value, String> {
    Ok(Value::Str(utf16::from_units(units).to_uppercase().into()))
}

fn to_lower_case(units: &[u16], _: &[Value]) -> Result<Value, String> {
    Ok(Value::Str(utf16::from_units(units).to_lowercase().into()))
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
        Some(Value::Str(other)) => utf16::units(other) == units,
        _ => false,
    }))
}

#[cfg(test)]
#[path = "../tests/unit/host_methods/mod.rs"]
mod tests;
