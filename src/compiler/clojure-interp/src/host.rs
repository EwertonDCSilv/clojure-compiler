//! Build-time host functions and macros for user macros (issue #268).
//!
//! User macros and the definitions they read run in this interpreter while the
//! build expands. Pedestal reads configuration there (`System/getProperty`,
//! `System/getenv`, classpath resources). The interpreter resolves a qualified
//! call by its name, so these natives are installed under their simple names:
//!
//! - `getProperty`: the JVM names of the build host's `os.name` (`Linux`,
//!   `Mac OS X`) and `os.arch` (`amd64`, `aarch64`) and `java.version` `21`,
//!   as compiled code answers them (#993, #994); nil for any other property;
//! - `getenv`: the build process's environment variable, or nil;
//! - `resource`: nil, since no classpath resources are bundled;
//! - `valueOf`: `Boolean/valueOf`, true only for `"true"` ignoring case;
//! - `parseInt`: `Integer/parseInt` of a string, in radix 10 or the given one.
//!
//! Configuration is therefore read at build time, once, from the build environment.
//! The module also provides `boolean?`, `qualified-symbol?` and the `when-let` macro.

use crate::Interp;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, SForm};
use clojure_value::{NativeFn, Value};

/// Defines the native `name` in `it`.
fn install(
    it: &mut Interp,
    name: &'static str,
    f: impl Fn(&[Value]) -> Result<Value, String> + 'static,
) {
    it.define(name, Value::Native(NativeFn::new(name, f)));
}

/// The single argument of `name`, or an arity error.
fn one<'a>(name: &str, args: &'a [Value]) -> Result<&'a Value, String> {
    match args {
        [value] => Ok(value),
        _ => Err(format!(
            "{name}: esperava 1 argumento, recebeu {}",
            args.len()
        )),
    }
}

/// The value of JVM system property `name` that compiled code also reports:
/// the build host's operating system and architecture and the JDK version.
fn system_property(name: &str) -> Option<&'static str> {
    match name {
        "os.name" => Some(match std::env::consts::OS {
            "linux" => "Linux",
            "macos" => "Mac OS X",
            _ => "Unknown",
        }),
        "os.arch" => Some(match std::env::consts::ARCH {
            "x86_64" => "amd64",
            "aarch64" => "aarch64",
            _ => "unknown",
        }),
        "java.version" => Some("21"),
        _ => None,
    }
}

/// Installs the build-time host natives into `it`.
pub(crate) fn install_natives(it: &mut Interp) {
    install(it, "getProperty", |a| match one("System/getProperty", a)? {
        Value::Str(name) => Ok(system_property(name).map_or(Value::Nil, Value::str)),
        _ => Ok(Value::Nil),
    });
    install(it, "resource", |a| {
        one("io/resource", a).map(|_| Value::Nil)
    });
    install(it, "getenv", |a| match one("System/getenv", a)? {
        Value::Str(name) => Ok(std::env::var(name.as_ref())
            .map(Value::str)
            .unwrap_or(Value::Nil)),
        other => Err(format!(
            "System/getenv: esperava string, recebeu {}",
            other.type_name()
        )),
    });
    install(it, "valueOf", |a| match one("Boolean/valueOf", a)? {
        Value::Str(text) => Ok(Value::Bool(text.eq_ignore_ascii_case("true"))),
        Value::Nil => Ok(Value::Bool(false)),
        other => Err(format!(
            "Boolean/valueOf: esperava string, recebeu {}",
            other.type_name()
        )),
    });
    install(it, "parseInt", |a| match a {
        [Value::Str(text)] => parse_int(text, 10).map(Value::Int),
        [Value::Str(text), Value::Int(radix)] => parse_int(text, *radix).map(Value::Int),
        _ => Err(format!(
            "Integer/parseInt: argumentos inválidos ({})",
            a.len()
        )),
    });
    install(it, "boolean?", |a| {
        Ok(Value::Bool(matches!(one("boolean?", a)?, Value::Bool(_))))
    });
    install(it, "qualified-symbol?", |a| {
        Ok(Value::Bool(
            matches!(one("qualified-symbol?", a)?, Value::Symbol(n) if n.ns.is_some()),
        ))
    });
}

/// `Integer/parseInt`: an optional sign followed by digits of `radix`, within
/// the 32-bit `int` range; anything else is Java's `NumberFormatException`
/// message.
fn parse_int(text: &str, radix: i64) -> Result<i64, String> {
    let invalid = || format!("For input string: \"{text}\"");
    let radix = u32::try_from(radix)
        .ok()
        .filter(|radix| (2..=36).contains(radix))
        .ok_or_else(|| {
            format!("radix {radix} fora do intervalo de Character.MIN_RADIX a MAX_RADIX")
        })?;
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
        return Err(invalid());
    }
    i32::from_str_radix(text, radix)
        .map(i64::from)
        .map_err(|_| invalid())
}

/// Expands the build-time macros this module owns, or the multimethod macros
/// of [`crate::multimethods`], or returns `None`.
///
/// `(when-let [b v] body...)` becomes `(let* [t v] (if t (let [b t] body...) nil))`.
pub(crate) fn expand_macro(name: &str, args: &[SForm], span: Span, temp: String) -> Option<SForm> {
    if name != "when-let" {
        return crate::multimethods::expand(name, args, span);
    }
    let (binding, body) = args.split_first()?;
    let Form::Vector(pair) = binding.node.strip_meta() else {
        return None;
    };
    let [pattern, value] = pair.as_slice() else {
        return None;
    };
    let node = |form: Form| Spanned::new(form, span);
    let local = node(Form::sym(&temp));
    let mut inner = vec![
        node(Form::sym("let")),
        node(Form::Vector(vec![pattern.clone(), local.clone()])),
    ];
    inner.extend(body.iter().cloned());
    let test = node(Form::List(vec![
        node(Form::sym("if")),
        local.clone(),
        node(Form::List(inner)),
        node(Form::Nil),
    ]));
    Some(node(Form::List(vec![
        node(Form::sym("let*")),
        node(Form::Vector(vec![local, value.clone()])),
        test,
    ])))
}

#[cfg(test)]
#[path = "../tests/unit/host/mod.rs"]
mod tests;
