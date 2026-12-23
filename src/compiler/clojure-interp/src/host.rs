//! Build-time host functions and macros for user macros (issue #268).
//!
//! User macros and the definitions they read run in this interpreter while the
//! build expands. Pedestal reads configuration there (`System/getProperty`,
//! `System/getenv`, classpath resources). Host members are installed under
//! `Class/member` and `java.lang.Class/member`, since a class-qualified symbol
//! never resolves to a simple name (#870); `resource` keeps its simple name,
//! which `io/resource` reaches through any namespace qualifier:
//!
//! - `System/getProperty`: the JVM names of the build host's `os.name` (`Linux`,
//!   `Mac OS X`) and `os.arch` (`amd64`, `aarch64`) and `java.version` `21`,
//!   as compiled code answers them (#993, #994); nil for any other property;
//! - `System/getenv`: the build process's environment variable, or nil;
//! - `resource`: nil, since no classpath resources are bundled;
//! - `Boolean/valueOf`: true only for `"true"` ignoring case;
//! - `Integer/parseInt`: of a string, in radix 10 or the given one;
//! - `Compiler/CHAR_MAP`: Clojure 1.12.5's map from characters to munged
//!   name text (#1123).
//!
//! Configuration is therefore read at build time, once, from the build environment.
//! The module also provides `boolean?`, `qualified-symbol?` and the conditional
//! binding macros `if-let`, `when-let`, `if-some` and `when-some` (#1073).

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

/// Defines the native `Class/member` under `class` and `java.lang.class`, the
/// names [`Interp::global`] resolves a class-qualified call by (#870).
fn install_member<F>(it: &mut Interp, class: &str, member: &'static str, f: F)
where
    F: Fn(&[Value]) -> Result<Value, String> + Copy + 'static,
{
    for qualifier in [class.to_string(), format!("java.lang.{class}")] {
        it.define(
            format!("{qualifier}/{member}"),
            Value::Native(NativeFn::new(member, f)),
        );
    }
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
    install_member(it, "System", "getProperty", |a| {
        match one("System/getProperty", a)? {
            Value::Str(name) => Ok(system_property(name).map_or(Value::Nil, Value::str)),
            _ => Ok(Value::Nil),
        }
    });
    install(it, "resource", |a| {
        one("io/resource", a).map(|_| Value::Nil)
    });
    install_member(it, "System", "getenv", |a| match one("System/getenv", a)? {
        Value::Str(name) => Ok(std::env::var(name.as_ref())
            .map(Value::str)
            .unwrap_or(Value::Nil)),
        other => Err(format!(
            "System/getenv: esperava string, recebeu {}",
            other.type_name()
        )),
    });
    install_member(it, "Boolean", "valueOf", |a| {
        match one("Boolean/valueOf", a)? {
            Value::Str(text) => Ok(Value::Bool(text.eq_ignore_ascii_case("true"))),
            Value::Nil => Ok(Value::Bool(false)),
            other => Err(format!(
                "Boolean/valueOf: esperava string, recebeu {}",
                other.type_name()
            )),
        }
    });
    install_member(it, "Integer", "parseInt", |a| match a {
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
    for name in ["Compiler/CHAR_MAP", "clojure.lang.Compiler/CHAR_MAP"] {
        it.define(name, compiler_char_map());
    }
}

/// The munged name text of each character that is not valid in a JVM name,
/// the 24 entries of Clojure 1.12.5's `Compiler/CHAR_MAP` (#1123).
const CHAR_MAP: [(char, &str); 24] = [
    ('-', "_"),
    (':', "_COLON_"),
    ('+', "_PLUS_"),
    ('>', "_GT_"),
    ('<', "_LT_"),
    ('=', "_EQ_"),
    ('~', "_TILDE_"),
    ('!', "_BANG_"),
    ('@', "_CIRCA_"),
    ('#', "_SHARP_"),
    ('\'', "_SINGLEQUOTE_"),
    ('"', "_DOUBLEQUOTE_"),
    ('%', "_PERCENT_"),
    ('^', "_CARET_"),
    ('&', "_AMPERSAND_"),
    ('*', "_STAR_"),
    ('|', "_BAR_"),
    ('{', "_LBRACE_"),
    ('}', "_RBRACE_"),
    ('[', "_LBRACK_"),
    (']', "_RBRACK_"),
    ('/', "_SLASH_"),
    ('\\', "_BSLASH_"),
    ('?', "_QMARK_"),
];

/// [`CHAR_MAP`] as a map from characters to strings.
fn compiler_char_map() -> Value {
    let entries = CHAR_MAP
        .iter()
        .map(|(c, text)| (Value::Char(*c), Value::str(*text)))
        .collect();
    Value::Map(std::rc::Rc::new(entries))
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

/// The conditional binding macros: `if-let`, `when-let`, `if-some` and
/// `when-some` (#1073).
pub(crate) const BINDING_MACROS: [&str; 4] = ["if-let", "when-let", "if-some", "when-some"];

/// Expands the build-time macros this module owns, or the multimethod macros
/// of [`crate::multimethods`], or returns `None`.
///
/// A conditional binding binds the value to the fresh local `temp` and tests
/// it once: `(if-let [b v] then else)` becomes
/// `(let* [t v] (if t (let [b t] then) else))`. The `-some` forms test
/// `(clojure.core/nil? t)` instead and swap the branches; the `when-` forms
/// take a body and have a nil else branch. A malformed binding vector, or a
/// wrong number of branches, gives `None`.
pub(crate) fn expand_macro(name: &str, args: &[SForm], span: Span, temp: String) -> Option<SForm> {
    if !BINDING_MACROS.contains(&name) {
        return crate::multimethods::expand(name, args, span);
    }
    let (binding, rest) = args.split_first()?;
    let Form::Vector(pair) = binding.node.strip_meta() else {
        return None;
    };
    let [pattern, value] = pair.as_slice() else {
        return None;
    };
    let node = |form: Form| Spanned::new(form, span);
    let local = node(Form::sym(&temp));
    let (then, otherwise) = branches(name, rest, span)?;
    let bound = node(Form::List(vec![
        node(Form::sym("let")),
        node(Form::Vector(vec![pattern.clone(), local.clone()])),
        then,
    ]));
    let test = if name.ends_with("-some") {
        let is_nil = Form::List(vec![node(Form::sym("clojure.core/nil?")), local.clone()]);
        vec![node(Form::sym("if")), node(is_nil), otherwise, bound]
    } else {
        vec![node(Form::sym("if")), local.clone(), bound, otherwise]
    };
    Some(node(Form::List(vec![
        node(Form::sym("let*")),
        node(Form::Vector(vec![local, value.clone()])),
        node(Form::List(test)),
    ])))
}

/// The bound and the unbound branch of conditional binding `name`: a `when-`
/// body becomes one `do` with a nil else branch; an `if-` form takes a then
/// and an optional else form.
fn branches(name: &str, rest: &[SForm], span: Span) -> Option<(SForm, SForm)> {
    let node = |form: Form| Spanned::new(form, span);
    if name.starts_with("when-") {
        let mut body = vec![node(Form::sym("do"))];
        body.extend(rest.iter().cloned());
        return Some((node(Form::List(body)), node(Form::Nil)));
    }
    match rest {
        [then] => Some((then.clone(), node(Form::Nil))),
        [then, otherwise] => Some((then.clone(), otherwise.clone())),
        _ => None,
    }
}

#[cfg(test)]
#[path = "../tests/unit/host/mod.rs"]
mod tests;
