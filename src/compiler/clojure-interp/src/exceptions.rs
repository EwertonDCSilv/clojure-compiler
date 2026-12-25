//! Exception classes, constructors and `ex-*` functions of the build-time
//! interpreter (#921).
//!
//! The interpreter knows the JVM `Throwable` classes of the host-class
//! registry the analyzer uses (`clojure_expand::host_classes`, #1123,
//! #1235) and their superclass chain, which `catch` uses to match. `(C.)`, `(C. msg)` and
//! `(C. msg cause)` build a [`Thrown`] for each class, under its short and its
//! fully qualified name; `ex-info` builds a `clojure.lang.ExceptionInfo` with
//! data. An error raised by the interpreter itself, such as an unresolved
//! symbol or a failed primitive, is seen by `catch` as a
//! `java.lang.RuntimeException` with the interpreter's message.

use crate::Interp;
use clojure_expand::host_classes::{superclass_name, throwable_class_name, throwable_classes};
use clojure_value::{NativeFn, Thrown, Value};
use std::rc::Rc;

/// The class an interpreter error is caught as.
pub(crate) const RUNTIME_EXCEPTION: &str = "java.lang.RuntimeException";

/// Every known class name: the registry's Throwable family.
fn known_classes() -> impl Iterator<Item = &'static str> {
    throwable_classes()
}

/// The fully qualified name of the class `written` names, by its full or its
/// short name, or `None` for an unknown class.
pub(crate) fn resolve_class(written: &str) -> Option<&'static str> {
    throwable_class_name(written)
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

/// `class` followed by its registered superclasses, up to
/// `java.lang.Throwable`.
fn ancestry(class: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(class), |name| superclass_name(name))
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

/// The exception a Throwable host object of the compiled core stands for
/// (#1292), whose slots are the message, cause and data `host-throwable`
/// gives it; `None` for any other value.
pub(crate) fn from_host_object(value: &Value) -> Option<Value> {
    let Value::Host(object) = value else {
        return None;
    };
    let class = resolve_class(&object.class)?;
    let message = match object.slot(0) {
        Some(Value::Str(text)) => Some(text),
        _ => None,
    };
    let [cause, data] = [1, 2].map(|i| object.slot(i).unwrap_or(Value::Nil));
    Some(exception(class, message.as_deref(), data, cause))
}

/// Installs the constructors of every known class and the `ex-*` functions.
pub(crate) fn install(it: &mut Interp) {
    for class in known_classes().filter(|class| *class != "clojure.lang.ExceptionInfo") {
        // A short name constructs only where it names the class, as the
        // implicit `java.lang` import makes it.
        let short = Some(short_name(class)).filter(|name| resolve_class(name) == Some(class));
        for name in std::iter::once(class).chain(short) {
            let constructor = format!("{name}.");
            let native = NativeFn::new(constructor.clone(), move |args| construct(class, args));
            it.define(constructor, Value::Native(native));
        }
    }
    // The data map keeps its metadata and record type, as slingshot's
    // `^::wrapper?` map and a thrown record need (#1292).
    it.define(
        "ex-info",
        Value::Native(NativeFn::keeping_meta("ex-info", ex_info)),
    );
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

/// `(C.)`, `(C. msg)`, `(C. cause)` or `(C. msg cause)` for the known class
/// `class`; a cause alone gives the message `cause.toString()`, as on the JVM.
fn construct(class: &'static str, args: &[Value]) -> Result<Value, String> {
    let (message, cause) = match args {
        [] => (None, Value::Nil),
        [cause @ Value::Exception(thrown)] => (Some(describe(thrown)), cause.clone()),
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

/// `Throwable.toString()` of `thrown`: its class, then `: message` if any.
fn describe(thrown: &Thrown) -> String {
    match &thrown.message {
        Some(message) => format!("{}: {message}", thrown.class),
        None => thrown.class.to_string(),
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
