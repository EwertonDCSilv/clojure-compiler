//! Exception classes, constructors and `ex-*` functions of the build-time
//! interpreter (#921).
//!
//! The interpreter knows the JVM `Throwable` classes in [`PARENTS`], the
//! ones the analyzer's host-class registry knows (#1123), and their
//! superclass chain, which `catch` uses to match. `(C.)`, `(C. msg)` and
//! `(C. msg cause)` build a [`Thrown`] for each class, under its short and its
//! fully qualified name; `ex-info` builds a `clojure.lang.ExceptionInfo` with
//! data. An error raised by the interpreter itself, such as an unresolved
//! symbol or a failed primitive, is seen by `catch` as a
//! `java.lang.RuntimeException` with the interpreter's message.

use crate::Interp;
use clojure_value::{NativeFn, Thrown, Value};
use std::rc::Rc;

/// Each known class with its direct superclass; `java.lang.Throwable` is the root.
const PARENTS: &[(&str, &str)] = &[
    ("java.lang.Exception", "java.lang.Throwable"),
    ("java.lang.Error", "java.lang.Throwable"),
    ("java.lang.AssertionError", "java.lang.Error"),
    ("java.lang.RuntimeException", "java.lang.Exception"),
    ("clojure.lang.ExceptionInfo", "java.lang.RuntimeException"),
    (
        "java.lang.IllegalArgumentException",
        "java.lang.RuntimeException",
    ),
    (
        "java.lang.NumberFormatException",
        "java.lang.IllegalArgumentException",
    ),
    (
        "java.lang.IllegalStateException",
        "java.lang.RuntimeException",
    ),
    (
        "java.lang.ArithmeticException",
        "java.lang.RuntimeException",
    ),
    ("java.lang.ClassCastException", "java.lang.RuntimeException"),
    (
        "java.lang.NullPointerException",
        "java.lang.RuntimeException",
    ),
    (
        "java.lang.UnsupportedOperationException",
        "java.lang.RuntimeException",
    ),
    (
        "java.lang.IndexOutOfBoundsException",
        "java.lang.RuntimeException",
    ),
    (
        "java.lang.StringIndexOutOfBoundsException",
        "java.lang.IndexOutOfBoundsException",
    ),
    (
        "java.lang.ArrayIndexOutOfBoundsException",
        "java.lang.IndexOutOfBoundsException",
    ),
    (
        "java.lang.ArrayStoreException",
        "java.lang.RuntimeException",
    ),
    ("java.lang.VirtualMachineError", "java.lang.Error"),
    (
        "java.lang.StackOverflowError",
        "java.lang.VirtualMachineError",
    ),
    (
        "java.lang.ReflectiveOperationException",
        "java.lang.Exception",
    ),
    (
        "java.lang.ClassNotFoundException",
        "java.lang.ReflectiveOperationException",
    ),
    (
        "java.util.concurrent.ExecutionException",
        "java.lang.Exception",
    ),
];

/// The class an interpreter error is caught as.
pub(crate) const RUNTIME_EXCEPTION: &str = "java.lang.RuntimeException";

/// Every known class name: the root and each entry of [`PARENTS`].
fn known_classes() -> impl Iterator<Item = &'static str> {
    std::iter::once("java.lang.Throwable").chain(PARENTS.iter().map(|(class, _)| *class))
}

/// The fully qualified name of the class `written` names, by its full or its
/// short name, or `None` for an unknown class.
pub(crate) fn resolve_class(written: &str) -> Option<&'static str> {
    known_classes().find(|class| *class == written || short_name(class) == written)
}

/// The class name without its package.
fn short_name(class: &str) -> &str {
    class.rsplit('.').next().unwrap_or(class)
}

/// Whether `class` is `ancestor` or one of its subclasses.
pub(crate) fn is_a(class: &str, ancestor: &str) -> bool {
    ancestry(class).any(|name| name == ancestor)
}

/// The number of known ancestors of `class`: 0 for `java.lang.Throwable`
/// and for an unknown class.
pub(crate) fn depth(class: &str) -> usize {
    ancestry(class).count() - 1
}

/// `class` followed by its superclasses, up to the root of [`PARENTS`].
fn ancestry(class: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(class), |name| {
        PARENTS
            .iter()
            .find(|(child, _)| child == name)
            .map(|(_, parent)| *parent)
    })
}

/// A new exception value of `class` with `message`, `data` and `cause`.
pub(crate) fn exception(class: &str, message: Option<&str>, data: Value, cause: Value) -> Value {
    Value::Exception(Rc::new(Thrown {
        class: Rc::from(class),
        message: message.map(Rc::from),
        data,
        cause,
    }))
}

/// Installs the constructors of every known class and the `ex-*` functions.
pub(crate) fn install(it: &mut Interp) {
    for class in known_classes().filter(|class| *class != "clojure.lang.ExceptionInfo") {
        for name in [class, short_name(class)] {
            let constructor = format!("{name}.");
            let native = NativeFn::new(constructor.clone(), move |args| construct(class, args));
            it.define(constructor, Value::Native(native));
        }
    }
    define(it, "ex-info", ex_info);
    define(it, "ex-message", |args| {
        field(args, "ex-message", ex_message)
    });
    define(it, "ex-data", |args| {
        field(args, "ex-data", |t| t.data.clone())
    });
    define(it, "ex-cause", |args| {
        field(args, "ex-cause", |t| t.cause.clone())
    });
}

/// Defines the native `name` in `it`.
fn define(it: &mut Interp, name: &str, f: impl Fn(&[Value]) -> Result<Value, String> + 'static) {
    it.define(name, Value::Native(NativeFn::new(name, f)));
}

/// `(C.)`, `(C. msg)` or `(C. msg cause)` for the known class `class`.
fn construct(class: &'static str, args: &[Value]) -> Result<Value, String> {
    let (message, cause) = match args {
        [] => (None, Value::Nil),
        [message] => (message_arg(class, message)?, Value::Nil),
        [message, cause] => (message_arg(class, message)?, cause_arg(class, cause)?),
        _ => return Err(format!("{class}: aridade não suportada ({})", args.len())),
    };
    Ok(exception(class, message.as_deref(), Value::Nil, cause))
}

/// `(ex-info msg map)` or `(ex-info msg map cause)`.
fn ex_info(args: &[Value]) -> Result<Value, String> {
    let (message, data, cause) = match args {
        [message, data] => (message, data, Value::Nil),
        [message, data, cause] => (message, data, cause_arg("ex-info", cause)?),
        _ => return Err(format!("ex-info: aridade errada ({})", args.len())),
    };
    if !matches!(data.unmeta(), Value::Map(_)) {
        return Err("ex-info: os dados precisam ser um mapa".to_string());
    }
    let message = message_arg("ex-info", message)?;
    let class = "clojure.lang.ExceptionInfo";
    Ok(exception(class, message.as_deref(), data.clone(), cause))
}

/// The message argument of `who`: a string, or nil for no message.
fn message_arg(who: &str, value: &Value) -> Result<Option<String>, String> {
    match value {
        Value::Nil => Ok(None),
        Value::Str(text) => Ok(Some(text.to_string())),
        other => Err(format!(
            "{who}: a mensagem precisa ser string, não {}",
            other.type_name()
        )),
    }
}

/// The cause argument of `who`: an exception, or nil.
fn cause_arg(who: &str, value: &Value) -> Result<Value, String> {
    match value {
        Value::Nil | Value::Exception(_) => Ok(value.clone()),
        other => Err(format!(
            "{who}: a causa precisa ser uma exceção, não {}",
            other.type_name()
        )),
    }
}

/// The message of `thrown` as a string value, or nil.
fn ex_message(thrown: &Thrown) -> Value {
    thrown
        .message
        .as_ref()
        .map_or(Value::Nil, |text| Value::Str(text.clone()))
}

/// Applies `read` to the one exception argument of `name`; nil for a value
/// that is not an exception, as on the JVM.
fn field(args: &[Value], name: &str, read: impl Fn(&Thrown) -> Value) -> Result<Value, String> {
    match args {
        [Value::Exception(thrown)] => Ok(read(thrown)),
        [_] => Ok(Value::Nil),
        _ => Err(format!("{name}: aridade errada ({})", args.len())),
    }
}

#[cfg(test)]
#[path = "../tests/unit/exceptions/mod.rs"]
mod tests;
