//! The runtime's string primitives (`runtime/95_strings.c`), which the
//! compiled core's string and host-member functions call (#1235).
//!
//! The compiled-core functions the interpreter loads on demand (see
//! [`crate::core_on_demand`]) call `__cljn-str-sub`, `__cljn-str-index-of`,
//! `__cljn-str-trim`, `__cljn-str-replace`, `__cljn-str-upper` and
//! `__cljn-str-lower` as the executable calls the C runtime. Indices count
//! UTF-16 code units, as the runtime's do; a bound inside a character outside
//! the BMP, which the runtime keeps as a surrogate half (WTF-8), becomes
//! U+FFFD here. Upper and lower case are ASCII only, as in the runtime.
//! Failures the runtime treats as fatal are errors with its message.

use super::install_fn;
use crate::Interp;
use clojure_value::Value;

/// `__cljn-str-trim` mode bit: trim the start.
const TRIM_LEFT: i64 = 1;
/// `__cljn-str-trim` mode bit: trim the end.
const TRIM_RIGHT: i64 = 2;
/// `__cljn-str-trim` mode bit: trim code units through U+0020 (`String.trim`).
const TRIM_JAVA: i64 = 4;

/// Installs the string primitives.
pub(super) fn install(it: &mut Interp) {
    install_fn(it, "__cljn-str-sub", sub);
    install_fn(it, "__cljn-str-index-of", index_of);
    install_fn(it, "__cljn-str-trim", trim);
    install_fn(it, "__cljn-str-replace", replace);
    install_fn(it, "__cljn-str-upper", |args| {
        map_text(args, "upper", str::to_ascii_uppercase)
    });
    install_fn(it, "__cljn-str-lower", |args| {
        map_text(args, "lower", str::to_ascii_lowercase)
    });
}

/// The text of string argument `value`, or the runtime's error for `what`.
fn text_arg<'v>(value: Option<&'v Value>, what: &str) -> Result<&'v str, String> {
    match value {
        Some(Value::Str(text)) => Ok(text),
        _ => Err(format!("{what}: esperava string")),
    }
}

/// A string value of UTF-16 units; unpaired surrogates become U+FFFD.
fn from_units(units: &[u16]) -> Value {
    Value::Str(String::from_utf16_lossy(units).into())
}

/// A `subs` bound: an integer, or a double truncated toward zero.
fn bound(value: Option<&Value>) -> Result<i64, String> {
    match value {
        Some(Value::Int(n)) => Ok(*n),
        Some(Value::Float(x)) => Ok(*x as i64),
        _ => Err("subs: esperava índice inteiro".to_string()),
    }
}

/// `(__cljn-str-sub s start end)`: the UTF-16 units of `s` from `start` to
/// `end`; out-of-range bounds fail with the runtime's message.
fn sub(args: &[Value]) -> Result<Value, String> {
    let units: Vec<u16> = text_arg(args.first(), "subs")?.encode_utf16().collect();
    let out_of_bounds = || "subs: índices fora dos limites".to_string();
    let from = usize::try_from(bound(args.get(1))?).map_err(|_| out_of_bounds())?;
    let to = usize::try_from(bound(args.get(2))?).map_err(|_| out_of_bounds())?;
    if to < from || to > units.len() {
        return Err(out_of_bounds());
    }
    Ok(from_units(&units[from..to]))
}

/// `(__cljn-str-index-of s sub from)`: the UTF-16 index of `sub` in `s` at or
/// after `from`, clamped to `[0, length]`, or nil.
fn index_of(args: &[Value]) -> Result<Value, String> {
    let hay: Vec<u16> = text_arg(args.first(), "index-of")?.encode_utf16().collect();
    let needle: Vec<u16> = text_arg(args.get(1), "index-of")?.encode_utf16().collect();
    let from = match args.get(2) {
        Some(Value::Int(n)) => usize::try_from(*n).unwrap_or(0).min(hay.len()),
        _ => 0,
    };
    let found =
        (from..=hay.len().saturating_sub(needle.len())).find(|&at| hay[at..].starts_with(&needle));
    Ok(found.map_or(Value::Nil, |at| {
        Value::Int(i64::try_from(at).unwrap_or(i64::MAX))
    }))
}

/// Whether character `c` is trimmed under `mode`: through U+0020 for
/// [`TRIM_JAVA`], else ASCII whitespace as `clojure.string/trim` sees it.
fn trimmed(c: char, mode: i64) -> bool {
    if mode & TRIM_JAVA != 0 {
        return c <= ' ';
    }
    c == ' ' || ('\t'..='\r').contains(&c) || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// `(__cljn-str-trim s mode)`: `s` without the trimmed characters at the
/// ends `mode` selects (both when `mode` is not an integer).
fn trim(args: &[Value]) -> Result<Value, String> {
    let text = text_arg(args.first(), "trim")?;
    let mode = match args.get(1) {
        Some(Value::Int(n)) => *n,
        _ => TRIM_LEFT | TRIM_RIGHT,
    };
    let mut rest = text;
    if mode & TRIM_LEFT != 0 {
        rest = rest.trim_start_matches(|c| trimmed(c, mode));
    }
    if mode & TRIM_RIGHT != 0 {
        rest = rest.trim_end_matches(|c| trimmed(c, mode));
    }
    Ok(match args.first() {
        Some(original) if rest.len() == text.len() => original.clone(),
        _ => Value::Str(rest.into()),
    })
}

/// `(__cljn-str-replace s target replacement)`: `s` with every occurrence of
/// `target` replaced, left to right; an empty `target` matches before every
/// character and at the end, as `String.replace` does for BMP text.
fn replace(args: &[Value]) -> Result<Value, String> {
    let text = text_arg(args.first(), "replace")?;
    let target = text_arg(args.get(1), "replace")?;
    let replacement = text_arg(args.get(2), "replace")?;
    if !target.is_empty() {
        return Ok(Value::Str(text.replace(target, replacement).into()));
    }
    let mut out = String::from(replacement);
    for c in text.chars() {
        out.push(c);
        out.push_str(replacement);
    }
    Ok(Value::Str(out.into()))
}

/// The string `map` makes of string argument `args[0]`, for primitive `what`.
fn map_text(args: &[Value], what: &str, map: fn(&str) -> String) -> Result<Value, String> {
    Ok(Value::Str(map(text_arg(args.first(), what)?).into()))
}

#[cfg(test)]
#[path = "../../tests/unit/runtime_strings/mod.rs"]
mod tests;
