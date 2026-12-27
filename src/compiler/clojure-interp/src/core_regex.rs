//! Build-time `clojure.core` regex functions for macro helpers (#1055).
//!
//! `re-pattern` (#1233) makes a regex of a string. `re-find`, `re-matches` and
//! `re-seq` (#1233) match with the build-time subset of
//! [`crate::pattern`], as
//! `clojure.string/split` and `replace` do. Results follow Clojure/JVM
//! 1.12.5: the matched string without groups, or a vector of the whole match
//! and each group, nil for a group that did not participate.
//!
//! `re-matches` succeeds only when the pattern matches the whole string;
//! `re-seq` is eager and returns a list, where the JVM's is lazy. With the
//! embedded compiled core, one-argument `re-find` shares its Matcher state.

use crate::pattern::{Match, Pattern};
use crate::Interp;
use clojure_value::{List, NativeFn, Value};

/// Installs the regex natives into `it`.
pub(crate) fn install(it: &mut Interp) {
    it.define("re-find", Value::Native(NativeFn::new("re-find", re_find)));
    it.define(
        "re-matches",
        Value::Native(NativeFn::new("re-matches", re_matches)),
    );
    it.define("re-seq", Value::Native(NativeFn::new("re-seq", re_seq)));
    it.define(
        "re-pattern",
        Value::Native(NativeFn::new("re-pattern", re_pattern)),
    );
}

impl Interp {
    /// Advances a Matcher through the shared core when available.
    pub(crate) fn find_matcher(
        &mut self,
        args: &[Value],
        span: Option<clojure_span::Span>,
    ) -> Option<crate::E> {
        let [Value::Host(object)] = args else {
            return None;
        };
        if object.class != "java.util.regex.Matcher" {
            return None;
        }
        let name = clojure_syntax::Name::qualified(crate::namespace::CORE_NS, "find-matcher");
        if self.global(&name).is_none() && !self.load_on_demand(&name).ok()? {
            return None;
        }
        let function = self.global(&name)?.clone();
        Some(self.invoke(&function, args.to_vec(), span))
    }
}

/// `(re-pattern s)`: the regex of source `s`, which is compiled now, as on
/// the JVM; a regex is returned unchanged.
///
/// # Errors
///
/// Returns a Portuguese message for a source that does not compile, which
/// a `catch` sees as the JVM's `PatternSyntaxException` (#1282), for a wrong
/// argument count, or for a value that is neither a string nor a regex.
fn re_pattern(args: &[Value]) -> Result<Value, String> {
    match args {
        [Value::Str(source)] => Pattern::compile(source)
            .map(|_| Value::Regex(source.as_ref().into()))
            .map_err(|message| format!("re-pattern: {message}")),
        [regex @ Value::Regex(_)] => Ok(regex.clone()),
        [other] => Err(format!(
            "re-pattern: esperava string, recebeu {}",
            other.type_name()
        )),
        _ => Err(format!(
            "re-pattern: esperava 1 argumento, recebeu {}",
            args.len()
        )),
    }
}

/// `(re-find re s)`: the first match of `re` in `s`, or nil.
///
/// # Errors
///
/// Returns a Portuguese message for a wrong argument count, a non-regex
/// pattern, a non-string subject or a construct outside the build-time subset.
fn re_find(args: &[Value]) -> Result<Value, String> {
    let (pattern, text) = regex_args("re-find", args)?;
    let found = pattern.find(&text, 0);
    Ok(found.map_or(Value::Nil, |found| match_value(&text, &found)))
}

/// `(re-matches re s)`: the match of `re` against the whole of `s`, or nil.
///
/// # Errors
///
/// Fails as [`re_find`] does.
fn re_matches(args: &[Value]) -> Result<Value, String> {
    let (pattern, text) = regex_args("re-matches", args)?;
    let found = pattern.matches(&text);
    Ok(found.map_or(Value::Nil, |found| match_value(&text, &found)))
}

/// `(re-seq re s)`: every successive match of `re` in `s`, as a list, or nil
/// when there is none.
///
/// # Errors
///
/// Fails as [`re_find`] does.
fn re_seq(args: &[Value]) -> Result<Value, String> {
    let (pattern, text) = regex_args("re-seq", args)?;
    let found: Vec<Value> = pattern
        .find_all(&text)
        .iter()
        .map(|found| match_value(&text, found))
        .collect();
    if found.is_empty() {
        return Ok(Value::Nil);
    }
    Ok(Value::List(List::from_vec(found)))
}

/// The compiled pattern and the subject's code points of a `(name re s)` call.
fn regex_args(name: &str, args: &[Value]) -> Result<(Pattern, Vec<char>), String> {
    let [re, subject] = args else {
        return Err(format!(
            "{name}: esperava 2 argumentos (regex e string), recebeu {}",
            args.len()
        ));
    };
    let (Value::Regex(source), Value::Str(text)) = (re, subject) else {
        return Err(format!(
            "{name}: esperava regex e string, recebeu {} e {}",
            re.type_name(),
            subject.type_name()
        ));
    };
    Ok((Pattern::compile(source)?, text.chars().collect()))
}

/// The value of one match: its text alone without groups, else a vector of
/// the whole match and every group, nil for a group that did not participate.
fn match_value(text: &[char], found: &Match) -> Value {
    let part = |span: &Option<(usize, usize)>| {
        span.map_or(Value::Nil, |(start, end)| {
            Value::str(text[start..end].iter().collect::<String>())
        })
    };
    match found.as_slice() {
        [whole] => part(whole),
        groups => Value::Vector(groups.iter().map(part).collect::<clojure_value::PVec>()),
    }
}

#[cfg(test)]
#[path = "../tests/unit/core_regex/mod.rs"]
mod tests;
