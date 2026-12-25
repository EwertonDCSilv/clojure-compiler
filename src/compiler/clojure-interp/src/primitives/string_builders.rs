//! The runtime's string-builder primitives (`runtime/97_string_builder.c`),
//! which the compiled core's `java.lang.StringBuilder` members call (#1281).
//!
//! The compiled-core functions the interpreter loads on demand call
//! `__cljn-sb-new`, `__cljn-sb-append`, `__cljn-sb-to-string`,
//! `__cljn-sb-length`, `__cljn-sb-capacity`, `__cljn-sb-delete`,
//! `__cljn-sb-resize` and `__cljn-sb?` as the executable calls the C runtime.
//! A builder here is a [`HostObject`] of class `java.lang.StringBuilder`
//! whose slot 0 is its text and slot 1 its JVM logical capacity, which
//! follows the runtime's rule: the requested value, then on overflow
//! max(needed, 2 * old + 2). Lengths and indices count UTF-16 units; a
//! surrogate half that an edit leaves alone stays one, as the runtime's
//! WTF-8 does, through [`clojure_value::utf16`] (#1283). The text is a
//! [`Text`], so `length` is O(1), and `append` extends it in place in
//! amortized time proportional to the addition; `toString` shares it, and the
//! next append copies it once (#1361). `deleteCharAt` and `setLength` copy
//! the text. Failures the runtime treats as fatal are errors with its
//! message.

use super::install_fn;
use crate::Interp;
use clojure_value::{utf16, HostObject, Text, Value};
use std::rc::Rc;

/// The class of a builder object.
const CLASS: &str = "java.lang.StringBuilder";
/// Slot of a builder's text.
const TEXT: usize = 0;
/// Slot of a builder's logical capacity.
const CAPACITY: usize = 1;

/// Installs the string-builder primitives.
pub(super) fn install(it: &mut Interp) {
    install_fn(it, "__cljn-sb-new", new);
    install_fn(it, "__cljn-sb-append", append);
    install_fn(it, "__cljn-sb-to-string", |args| {
        Ok(Value::Str(text(builder(args.first())?)))
    });
    install_fn(it, "__cljn-sb-length", |args| {
        Ok(int(text(builder(args.first())?).unit_count()))
    });
    install_fn(it, "__cljn-sb-capacity", |args| {
        Ok(Value::Int(capacity(builder(args.first())?)))
    });
    install_fn(it, "__cljn-sb-delete", delete);
    install_fn(it, "__cljn-sb-resize", resize);
    install_fn(it, "__cljn-sb?", |args| {
        Ok(Value::Bool(matches!(args.first(),
            Some(Value::Host(object)) if object.class == CLASS)))
    });
}

/// The characters of `value` when it is a builder, which is a
/// CharSequence for `seq`, `count`, `first` and `empty?`.
pub(super) fn chars(value: &Value) -> Option<clojure_value::PVec> {
    let target = builder(Some(value)).ok()?;
    Some(
        utf16::unit_chars(&text(target))
            .into_iter()
            .map(Value::Char)
            .collect(),
    )
}

/// The builder argument `value`, or the runtime's error.
fn builder(value: Option<&Value>) -> Result<&Rc<HostObject>, String> {
    match value {
        Some(Value::Host(object)) if object.class == CLASS => Ok(object),
        _ => Err("StringBuilder: receptor inválido".to_string()),
    }
}

/// The text of `builder`, shared with it.
fn text(builder: &HostObject) -> Text {
    match builder.slot(TEXT) {
        Some(Value::Str(text)) => text,
        _ => Text::from(""),
    }
}

/// The UTF-16 units of the text of `builder`.
fn units(builder: &HostObject) -> Vec<u16> {
    utf16::units(&text(builder))
}

/// The logical capacity of `builder`.
fn capacity(builder: &HostObject) -> i64 {
    match builder.slot(CAPACITY) {
        Some(Value::Int(capacity)) => capacity,
        _ => 0,
    }
}

/// A JVM `int` result.
fn int(count: usize) -> Value {
    Value::Int(i64::try_from(count).unwrap_or(i64::MAX))
}

/// The JVM capacity after the content grows to `units` from `old`:
/// unchanged when it fits, else max(units, 2 * old + 2).
fn next_capacity(old: i64, units: usize) -> i64 {
    let units = i64::try_from(units).unwrap_or(i64::MAX);
    if units <= old {
        return old;
    }
    units.max(old.saturating_mul(2).saturating_add(2))
}

/// Replaces the text of `builder` with `units`, growing its capacity.
fn store(builder: &HostObject, units: &[u16]) {
    let grown = next_capacity(capacity(builder), units.len());
    builder.set_slot(TEXT, Value::Str(utf16::from_units(units).into()));
    builder.set_slot(CAPACITY, Value::Int(grown));
}

/// `(__cljn-sb-new capacity)`: an empty builder of logical capacity
/// `capacity`, a nonnegative integer.
fn new(args: &[Value]) -> Result<Value, String> {
    match args.first() {
        Some(Value::Int(capacity)) if *capacity >= 0 => Ok(Value::Host(Rc::new(HostObject::new(
            CLASS,
            vec![Value::Str("".into()), Value::Int(*capacity)],
        )))),
        _ => Err("StringBuilder: capacidade inválida".to_string()),
    }
}

/// `(__cljn-sb-append sb s)`: appends string `s` to `sb`; returns `sb`.
fn append(args: &[Value]) -> Result<Value, String> {
    let target = builder(args.first())?;
    let Some(Value::Str(addition)) = args.get(1) else {
        return Err("StringBuilder.append: esperava string".to_string());
    };
    // The builder holds no reference to its text while it grows, so a text
    // that `toString` did not share is extended in place.
    let mut content = match target.replace_slot(TEXT, Value::Nil) {
        Some(Value::Str(content)) => content,
        _ => Text::from(""),
    };
    content.push_str(addition);
    let grown = next_capacity(capacity(target), content.unit_count());
    target.set_slot(TEXT, Value::Str(content));
    target.set_slot(CAPACITY, Value::Int(grown));
    Ok(Value::Host(Rc::clone(target)))
}

/// `(__cljn-sb-delete sb index)`: removes the UTF-16 unit at `index`, which
/// must be inside the text; returns `sb` and keeps its capacity.
fn delete(args: &[Value]) -> Result<Value, String> {
    let target = builder(args.first())?;
    let mut content = units(target);
    let index = match args.get(1) {
        Some(Value::Int(index)) => usize::try_from(*index).ok(),
        _ => None,
    }
    .filter(|&index| index < content.len())
    .ok_or("StringBuilder.deleteCharAt: índice fora dos limites")?;
    content.remove(index);
    store(target, &content);
    Ok(Value::Host(Rc::clone(target)))
}

/// `(__cljn-sb-resize sb length)`: truncates `sb` to `length` UTF-16 units
/// or pads it with NUL characters; returns nil.
fn resize(args: &[Value]) -> Result<Value, String> {
    let target = builder(args.first())?;
    let length = match args.get(1) {
        Some(Value::Int(length)) => usize::try_from(*length).ok(),
        _ => None,
    }
    .ok_or("StringBuilder.setLength: tamanho inválido")?;
    let mut content = units(target);
    content.resize(length, 0);
    store(target, &content);
    Ok(Value::Nil)
}

#[cfg(test)]
#[path = "../../tests/unit/string_builders/mod.rs"]
mod tests;
