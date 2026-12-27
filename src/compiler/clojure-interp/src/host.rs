//! Build-time host functions and macros for user macros (issue #268).
//!
//! User macros and the definitions they read run in this interpreter while the
//! build expands. Pedestal reads configuration there (`System/getProperty`,
//! `System/getenv`, classpath resources). Host members are installed under
//! `Class/member` and `java.lang.Class/member`, since a class-qualified symbol
//! never resolves to a simple name (#870); `resource`, which
//! [`crate::resources`] defines, keeps its simple name, which `io/resource`
//! reaches through any namespace qualifier:
//!
//! - `System/getProperty`: the JVM names of the build host's `os.name` (`Linux`,
//!   `Mac OS X`) and `os.arch` (`amd64`, `aarch64`) and `java.version` `21`,
//!   as compiled code answers them (#993, #994), and the POSIX line and file
//!   separators (#1280); nil, or the given default, for any other property;
//! - `System/getenv`: the build process's environment variable, or nil, and
//!   with no argument the whole environment as a map (#1280);
//! - `Boolean/valueOf`: true only for `"true"` ignoring case, a boolean
//!   itself, and false for nil (#1280);
//! - `Compiler/CHAR_MAP`: Clojure 1.12.5's map from characters to munged
//!   name text (#1123).
//!
//! `Integer/parseInt` is the compiled core's member, loaded on demand, so a
//! malformed string throws a catchable NumberFormatException (#1280).
//!
//! Configuration is therefore read at build time, once, from the build environment.
//! The module also provides `boolean?` and `qualified-symbol?` (#1073); the
//! conditional binding macros come from the shared engine (#1151).

use crate::Interp;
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

/// The build process's environment as a map of strings, `(System/getenv)`;
/// variables whose name or value is not UTF-8 are left out.
fn environment() -> Value {
    let entries = std::env::vars_os()
        .filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?)))
        .map(|(name, value)| (Value::str(name), Value::str(value)))
        .collect();
    Value::Map(clojure_value::PMap::from_pairs(entries))
}

/// Reads one process environment variable, or nil when it is absent.
fn environment_value(value: &Value) -> Result<Value, String> {
    let Value::Str(name) = value else {
        return Err("getenv: esperava uma string".into());
    };
    Ok(std::env::var(name.as_ref())
        .map(Value::str)
        .unwrap_or(Value::Nil))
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
        // The POSIX separators compiled code reports (#1280).
        "line.separator" => Some("\n"),
        "file.separator" => Some("/"),
        _ => None,
    }
}

/// Installs the build-time host natives into `it`.
pub(crate) fn install_natives(it: &mut Interp) {
    install_member(it, "System", "getProperty", |a| match a {
        [Value::Str(name)] => Ok(system_property(name).map_or(Value::Nil, Value::str)),
        [Value::Str(name), default] => {
            Ok(system_property(name).map_or(default.clone(), Value::str))
        }
        _ => Ok(Value::Nil),
    });
    install_member(it, "System", "getenv", |a| match a {
        [] => Ok(environment()),
        [name] => environment_value(name),
        _ => Err(format!(
            "System/getenv: esperava nenhum argumento ou uma string, recebeu {}",
            a.len()
        )),
    });
    install(it, "getenv", |args| environment_value(one("getenv", args)?));
    install(it, "process-environment", |args| match args {
        [] => Ok(environment()),
        _ => Err("process-environment: esperava nenhum argumento".into()),
    });
    install_member(it, "Boolean", "valueOf", |a| {
        match one("Boolean/valueOf", a)? {
            Value::Str(text) => Ok(Value::Bool(text.eq_ignore_ascii_case("true"))),
            Value::Nil => Ok(Value::Bool(false)),
            Value::Bool(b) => Ok(Value::Bool(*b)),
            other => Err(format!(
                "Boolean/valueOf: esperava string, recebeu {}",
                other.type_name()
            )),
        }
    });
    install(it, "boolean?", |a| {
        Ok(Value::Bool(matches!(one("boolean?", a)?, Value::Bool(_))))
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
    Value::Map(clojure_value::PMap::from_pairs(entries))
}

#[cfg(test)]
#[path = "../tests/unit/host/mod.rs"]
mod tests;
