//! The JVM exceptions of failed natives of the interpreter (#1282).
//!
//! A native of the interpreter fails with a Portuguese message. When the JVM
//! throws a catchable exception for the same call, [`native_error`] names
//! it from the native's name and arguments: a `ClassCastException` to a
//! class, its `NullPointerException` for nil, the
//! `IllegalArgumentException`/`UnsupportedOperationException` of a value
//! without the capability, an `ArithmeticException`, or the exception a
//! compiled-core function throws for the argument. The classes and null
//! messages are the ones the C runtime passes to its cast and type-error
//! hooks (`die_cast`, `throw_type_error`), and the compiled-core functions
//! the ones the executable calls, so both engines throw the same exception.
//!
//! The table is consulted only after the native failed, so it states which
//! argument the JVM rejects, not whether the call succeeds.

use crate::primitives;
use clojure_value::Value;

/// The compiled-core hook that throws a cast error: `[detail value]`.
pub(crate) const CAST_HOOK: &str = "throw-cast-error";
/// The compiled-core hook that throws a missing-capability error:
/// `[missing value]`.
pub(crate) const NO_METHOD_HOOK: &str = "throw-no-method";

const STRING: &str = "java.lang.String";
const NUMBER: &str = "java.lang.Number";
const NAMED: &str = "clojure.lang.Named";
const PERSISTENT_MAP: &str = "clojure.lang.IPersistentMap";
const ASSOCIATIVE: &str = "clojure.lang.Associative";
const PERSISTENT_COLLECTION: &str = "clojure.lang.IPersistentCollection";

const NOT_SEQABLE: &str = "Don't know how to create ISeq from: ";
const COUNT_UNSUPPORTED: &str = "count not supported on this type: ";
const NO_SYMBOL_CONVERSION: &str = "no conversion to symbol";

const SUBSTRING_FROM_NPE: &str = "Cannot invoke \"String.substring(int)\" because \"s\" is null";
const SUBSTRING_RANGE_NPE: &str =
    "Cannot invoke \"String.substring(int, int)\" because \"s\" is null";
const CHAR_VALUE_NPE: &str =
    "Cannot invoke \"java.lang.Character.charValue()\" because \"x\" is null";
const LONG_VALUE_NPE: &str = "Cannot invoke \"java.lang.Number.longValue()\" because \"x\" is null";
const DOUBLE_VALUE_NPE: &str =
    "Cannot invoke \"java.lang.Number.doubleValue()\" because \"x\" is null";
const GET_NAME_NPE: &str = "Cannot invoke \"clojure.lang.Named.getName()\" because \"x\" is null";
const GET_NAMESPACE_NPE: &str =
    "Cannot invoke \"clojure.lang.Named.getNamespace()\" because \"x\" is null";

/// The compiled-core function that rejects a non-integer bit operand.
const BIT_OPERAND: &str = "bit-operand";
/// The compiled-core function that compiles a pattern or throws its
/// `PatternSyntaxException`.
const COMPILE_PATTERN: &str = "compile-pattern";

const ARITHMETIC: &str = "java.lang.ArithmeticException";
const ILLEGAL_ARGUMENT: &str = "java.lang.IllegalArgumentException";
const OUT_OF_BOUNDS: &str = "java.lang.IndexOutOfBoundsException";
const STRING_OUT_OF_BOUNDS: &str = "java.lang.StringIndexOutOfBoundsException";
const ARRAY_OUT_OF_BOUNDS: &str = "java.lang.ArrayIndexOutOfBoundsException";
const INT_OVERFLOW: &str = "integer overflow";

/// The natives whose arguments are cast to `Number`.
const NUMERIC_NATIVES: [&str; 25] = [
    "+", "-", "*", "/", "inc", "dec", "<", ">", "<=", ">=", "==", "quot", "rem", "mod", "max",
    "min", "num", "zero?", "pos?", "neg?", "+'", "-'", "*'", "inc'", "dec'",
];

/// The NPE of a numeric operation given nil, as the compiled core's
/// `object-get-class-npe`.
const GET_CLASS_NPE: &str = "Cannot invoke \"Object.getClass()\" because \"x\" is null";

/// A JVM exception of a failed native call.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum NativeError {
    /// The `ClassCastException` to the class `detail`, or for a nil `value`
    /// the `NullPointerException` whose message is `detail`.
    Cast {
        /// The target class, or the null message for nil.
        detail: &'static str,
        /// The rejected value.
        value: Value,
    },
    /// The exception of `value` lacking a capability, whose message starts
    /// with `missing`.
    NoMethod {
        /// The message, or its prefix before the class of `value`.
        missing: &'static str,
        /// The rejected value.
        value: Value,
    },
    /// The exception that the one-argument compiled-core `function` throws
    /// for `value`.
    Core {
        /// The compiled-core function.
        function: &'static str,
        /// Its argument.
        value: Value,
    },
    /// The exception of `class` with `message`, which no hook builds.
    Plain {
        /// The fully qualified exception class.
        class: &'static str,
        /// The JVM's message, `None` for an exception without one.
        message: Option<String>,
    },
}

/// How the interpreter throws a [`NativeError`].
#[derive(Debug, PartialEq)]
pub(crate) enum Throw {
    /// Call compiled-core function `.0` with `.1`, which throws.
    Call(&'static str, Vec<Value>),
    /// Build the exception of class `.0` with message `.1`.
    Exception(&'static str, Option<String>),
}

impl NativeError {
    /// The way to throw this error: the compiled-core function and its
    /// arguments, or the exception to build.
    pub(crate) fn throw(self) -> Throw {
        match self {
            NativeError::Cast { detail, value } => {
                Throw::Call(CAST_HOOK, vec![Value::str(detail), value])
            }
            NativeError::NoMethod { missing, value } => {
                Throw::Call(NO_METHOD_HOOK, vec![Value::str(missing), value])
            }
            NativeError::Core { function, value } => Throw::Call(function, vec![value]),
            NativeError::Plain { class, message } => Throw::Exception(class, message),
        }
    }
}

/// The JVM type error of the failed call of native `native` with `args`, or
/// `None` when the JVM throws no type error for it or the interpreter keeps
/// its own failure.
pub(crate) fn native_error(native: &str, args: &[Value]) -> Option<NativeError> {
    let first = args.first()?.unmeta();
    match native {
        "__cljn-str-sub" => substring_error(args),
        "sorted-map" => missing_value_error(args),
        "keys" | "vals" | "next" => unless(!is_scalar(first), || no_method(NOT_SEQABLE, first)),
        "cons" => args
            .get(1)
            .map(Value::unmeta)
            .filter(|coll| is_scalar(coll))
            .and_then(|coll| no_method(NOT_SEQABLE, coll)),
        "dissoc" => unless(matches!(first, Value::Map(_) | Value::Nil), || {
            cast(PERSISTENT_MAP, None, first)
        }),
        "assoc" => unless(is_associative(first), || cast(ASSOCIATIVE, None, first)),
        "conj" => conj_error(args),
        "count" => unless(!is_scalar(first), || no_method(COUNT_UNSUPPORTED, first)),
        "symbol" => symbol_error(args),
        "keyword" => name_parts_error(args),
        "name" => unless(is_named(first) || matches!(first, Value::Str(_)), || {
            cast(NAMED, Some(GET_NAME_NPE), first)
        }),
        "namespace" => unless(is_named(first), || {
            cast(NAMED, Some(GET_NAMESPACE_NPE), first)
        }),
        "char" => unless(is_number(first) || matches!(first, Value::Char(_)), || {
            cast(NUMBER, Some(LONG_VALUE_NPE), first)
        }),
        "int" => int_error(first),
        "long" => long_error(first),
        "unchecked-long" => unless(is_number(first), || {
            cast(NUMBER, Some(LONG_VALUE_NPE), first)
        }),
        "double" => unless(is_number(first), || {
            cast(NUMBER, Some(DOUBLE_VALUE_NPE), first)
        }),
        "nth" => nth_error(args),
        "re-pattern" => pattern_error(first),
        "__regex-expand" => match args {
            [Value::Vector(groups), Value::Str(replacement)] => {
                replacement_error(groups.len(), replacement)
            }
            _ => None,
        },
        name if is_bit_native(name) => bit_error(args),
        name if NUMERIC_NATIVES.contains(&name) => numeric_error(args),
        "even?" | "odd?" => parity_error(first),
        _ => None,
    }
}

/// `(int x)` of a long outside the int range.
fn int_error(value: &Value) -> Option<NativeError> {
    let Value::Int(n) = value else {
        return None;
    };
    unless(i32::try_from(*n).is_ok(), || {
        Some(plain(ARITHMETIC, INT_OVERFLOW))
    })
}

/// `(long x)` that failed: the cast of a value that is neither a number nor
/// a character, or the IllegalArgumentException of a number outside the long
/// range, with the JVM's message (#1530).
fn long_error(value: &Value) -> Option<NativeError> {
    if !is_number(value) && !matches!(value, Value::Char(_)) {
        return cast(NUMBER, Some(LONG_VALUE_NPE), value);
    }
    // Java's Double.toString spells an infinity as a word, not `##Inf`.
    let shown = match value {
        Value::Float(x) if x.is_infinite() => {
            format!("{}Infinity", if *x < 0.0 { "-" } else { "" })
        }
        other => clojure_value::str_text(other),
    };
    Some(plain(
        ILLEGAL_ARGUMENT,
        format!("Value out of range for long: {shown}"),
    ))
}

/// The exception of `class` with `message`.
fn plain(class: &'static str, message: impl Into<String>) -> NativeError {
    let message = Some(message.into());
    NativeError::Plain { class, message }
}

/// `(nth coll i)` without a default, past the bounds of `coll`: the
/// `StringIndexOutOfBoundsException` of a string or StringBuilder with the
/// JDK message, and the message-less `ArrayIndexOutOfBoundsException` of an
/// array or `IndexOutOfBoundsException` of a vector or list, as the C
/// runtime's `nth_out_of_bounds`.
fn nth_error(args: &[Value]) -> Option<NativeError> {
    let [coll, Value::Int(index)] = args else {
        return None;
    };
    let coll = coll.unmeta();
    let (class, length) = match coll {
        Value::Str(text) => (STRING_OUT_OF_BOUNDS, text.unit_count()),
        Value::Vector(items) => (OUT_OF_BOUNDS, items.len()),
        Value::List(items) => (OUT_OF_BOUNDS, items.count()),
        other => match primitives::array_items(other) {
            Some(items) => (ARRAY_OUT_OF_BOUNDS, items.len()),
            None => (
                STRING_OUT_OF_BOUNDS,
                primitives::char_sequence_length(other)?,
            ),
        },
    };
    let inside = usize::try_from(*index).is_ok_and(|at| at < length);
    unless(inside, || {
        let message = (class == STRING_OUT_OF_BOUNDS)
            .then(|| format!("Index {index} out of bounds for length {length}"));
        Some(NativeError::Plain { class, message })
    })
}

/// The error of Java's `appendReplacement` for `replacement` and a match of
/// `groups` groups, the whole match included: a `\` or `$` that ends it, a
/// `$` before a non-digit or `{`, or a reference to a group the match lacks.
/// The messages are the compiled core's.
fn replacement_error(groups: usize, replacement: &str) -> Option<NativeError> {
    let mut chars = replacement.chars().peekable();
    while let Some(c) = chars.next() {
        let error = match c {
            // The escaped character, whatever it is, is copied.
            '\\' => match chars.next() {
                None => plain(ILLEGAL_ARGUMENT, "character to be escaped is missing"),
                Some(_) => continue,
            },
            '$' => match chars.next() {
                None => plain(
                    ILLEGAL_ARGUMENT,
                    "Illegal group reference: group index is missing",
                ),
                Some('{') => plain(ILLEGAL_ARGUMENT, "No group with name"),
                Some(digit) => match digit.to_digit(10) {
                    None => plain(ILLEGAL_ARGUMENT, "Illegal group reference"),
                    Some(group) if group as usize >= groups => {
                        plain(OUT_OF_BOUNDS, format!("No group {group}"))
                    }
                    Some(_) => continue,
                },
            },
            _ => continue,
        };
        return Some(error);
    }
    None
}

/// `(re-pattern source)` of a source that does not compile.
fn pattern_error(source: &Value) -> Option<NativeError> {
    let value = source.clone();
    matches!(source, Value::Str(_)).then_some(NativeError::Core {
        function: COMPILE_PATTERN,
        value,
    })
}

/// Whether native `name` is a bit operation, whose operands are longs.
fn is_bit_native(name: &str) -> bool {
    name.starts_with("bit-") || name == "unsigned-bit-shift-right"
}

/// A bit operation's first operand that is neither a long nor nil.
fn bit_error(args: &[Value]) -> Option<NativeError> {
    let operand = args
        .iter()
        .map(Value::unmeta)
        .find(|arg| !matches!(arg, Value::Int(_) | Value::Nil))?;
    let value = operand.clone();
    Some(NativeError::Core {
        function: BIT_OPERAND,
        value,
    })
}

/// An arithmetic or comparison native's first argument that is nil or
/// certainly not a number: a character, string, name, boolean, collection
/// or function. Host objects, which include Ratios and BigDecimals, are left
/// alone.
fn numeric_error(args: &[Value]) -> Option<NativeError> {
    let operand = args.iter().map(Value::unmeta).find(|arg| {
        matches!(
            arg,
            Value::Nil
                | Value::Char(_)
                | Value::Str(_)
                | Value::Keyword(_)
                | Value::Symbol(_)
                | Value::Bool(_)
                | Value::List(_)
                | Value::Vector(_)
                | Value::Map(_)
                | Value::Set(_)
                | Value::Fn(_)
                | Value::Native(_)
        )
    })?;
    cast(NUMBER, Some(GET_CLASS_NPE), operand)
}

/// `(even? x)` or `(odd? x)` of a value that is not an integer, named by its
/// `str`, empty for nil.
fn parity_error(value: &Value) -> Option<NativeError> {
    unless(matches!(value, Value::Int(_) | Value::BigInt(_)), || {
        let text = match value {
            Value::Nil => String::new(),
            other => clojure_value::str_text(other),
        };
        Some(plain(
            ILLEGAL_ARGUMENT,
            format!("Argument must be an integer: {text}"),
        ))
    })
}

/// `error()` unless the argument is acceptable.
fn unless(acceptable: bool, error: impl FnOnce() -> Option<NativeError>) -> Option<NativeError> {
    match acceptable {
        true => None,
        false => error(),
    }
}

/// The cast of `value` to `class`; for nil, the NPE `null_message`, or
/// `None` when nil fails without a JVM exception of its own.
fn cast(
    class: &'static str,
    null_message: Option<&'static str>,
    value: &Value,
) -> Option<NativeError> {
    let detail = match value {
        Value::Nil => null_message?,
        _ => class,
    };
    let value = value.clone();
    Some(NativeError::Cast { detail, value })
}

/// The missing capability `missing` of `value`.
fn no_method(missing: &'static str, value: &Value) -> Option<NativeError> {
    let value = value.clone();
    Some(NativeError::NoMethod { missing, value })
}

/// The `IllegalArgumentException` of `sorted-map` given a key without a
/// value, the last of an odd number of `args`, named as `String.valueOf`
/// names it, as `PersistentTreeMap.create` throws (#1392).
fn missing_value_error(args: &[Value]) -> Option<NativeError> {
    let key = args.last().filter(|_| args.len() % 2 == 1)?;
    let text = match key {
        Value::Nil => "null".to_string(),
        other => clojure_value::str_text(other),
    };
    Some(plain(
        ILLEGAL_ARGUMENT,
        format!("No value supplied for key: {text}"),
    ))
}

/// `(__cljn-str-sub s start end)`, which `subs` calls with a nil `end` for a
/// non-string `s` of its 2-arity: the string, then each bound.
fn substring_error(args: &[Value]) -> Option<NativeError> {
    let [text, bounds @ ..] = args else {
        return None;
    };
    if !matches!(text.unmeta(), Value::Str(_)) {
        let null_message = match bounds.get(1) {
            Some(Value::Nil) | None => SUBSTRING_FROM_NPE,
            Some(_) => SUBSTRING_RANGE_NPE,
        };
        return cast(STRING, Some(null_message), text.unmeta());
    }
    bounds
        .iter()
        .find(|bound| !is_number(bound))
        .and_then(|bound| cast(NUMBER, Some(CHAR_VALUE_NPE), bound))
}

/// `(conj coll x...)`: a `coll` that is no collection, or a map given an
/// item that is not seqable.
fn conj_error(args: &[Value]) -> Option<NativeError> {
    let [coll, items @ ..] = args else {
        return None;
    };
    match coll.unmeta() {
        Value::Map(_) => items
            .iter()
            .find(|item| is_scalar(item.unmeta()))
            .and_then(|item| no_method(NOT_SEQABLE, item)),
        other if is_scalar(other) || matches!(other, Value::Str(_)) => {
            cast(PERSISTENT_COLLECTION, None, other)
        }
        _ => None,
    }
}

/// `(symbol x)` of a value without a symbol, or `(symbol ns name)`.
fn symbol_error(args: &[Value]) -> Option<NativeError> {
    match args {
        [single] => {
            let convertible = matches!(
                single.unmeta(),
                Value::Symbol(_) | Value::Keyword(_) | Value::Str(_) | Value::Var(_)
            );
            unless(convertible, || no_method(NO_SYMBOL_CONVERSION, single))
        }
        _ => name_parts_error(args),
    }
}

/// `(symbol ns name)` or `(keyword ns name)`: a namespace other than nil or a
/// string, then a name other than a string, is cast to `String`; a nil name
/// keeps the interpreter's failure, as the runtime's.
fn name_parts_error(args: &[Value]) -> Option<NativeError> {
    let [namespace, name] = args else {
        return None;
    };
    let is_text = |value: &Value| matches!(value.unmeta(), Value::Str(_));
    if !matches!(namespace.unmeta(), Value::Nil) && !is_text(namespace) {
        return cast(STRING, None, namespace.unmeta());
    }
    unless(is_text(name), || cast(STRING, None, name.unmeta()))
}

/// `value` when it is seqable; for a scalar, the failure of native `name`,
/// which [`native_error`] reports as the JVM's IllegalArgumentException
/// (#1521).
pub(crate) fn seqable<'a>(value: &'a Value, name: &str) -> Result<&'a Value, String> {
    match is_scalar(value.unmeta()) {
        true => Err(format!(
            "{name} requer uma coleção, recebeu {}",
            value.type_name()
        )),
        false => Ok(value),
    }
}

/// Whether `value` is a scalar: a value no collection, seq or string
/// function accepts.
fn is_scalar(value: &Value) -> bool {
    matches!(
        value,
        Value::Bool(_)
            | Value::Int(_)
            | Value::BigInt(_)
            | Value::Float(_)
            | Value::Char(_)
            | Value::Keyword(_)
            | Value::Symbol(_)
            | Value::Fn(_)
            | Value::Native(_)
    )
}

/// Whether `value` is a number of the interpreter.
fn is_number(value: &Value) -> bool {
    matches!(value, Value::Int(_) | Value::BigInt(_) | Value::Float(_))
}

/// Whether `value` is a keyword or symbol.
fn is_named(value: &Value) -> bool {
    matches!(value, Value::Keyword(_) | Value::Symbol(_))
}

/// Whether `assoc` accepts `value` as its receiver: nil, a map or a vector.
fn is_associative(value: &Value) -> bool {
    matches!(value, Value::Nil | Value::Map(_) | Value::Vector(_))
}

#[cfg(test)]
#[path = "../tests/unit/native_errors/mod.rs"]
mod tests;
