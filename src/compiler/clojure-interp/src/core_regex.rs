//! Build-time `clojure.core` regex functions for macro helpers (#1055).
//!
//! `re-find` matches with the build-time subset of [`crate::pattern`], as
//! `clojure.string/split` and `replace` do. Results follow Clojure/JVM
//! 1.12.5: the matched string without groups, or a vector of the whole match
//! and each group, nil for a group that did not participate.
//!
//! Only `(re-find re s)` is provided: the interpreter has no `re-matcher`
//! objects, so the one-argument arity is not available.

use crate::pattern::{Match, Pattern};
use crate::Interp;
use clojure_value::{NativeFn, Value};
use std::rc::Rc;

/// Installs the regex natives into `it`.
pub(crate) fn install(it: &mut Interp) {
    it.define("re-find", Value::Native(NativeFn::new("re-find", re_find)));
}

/// `(re-find re s)`: the first match of `re` in `s`, or nil.
///
/// # Errors
///
/// Returns a Portuguese message for a wrong argument count, a non-regex
/// pattern, a non-string subject or a construct outside the build-time subset.
fn re_find(args: &[Value]) -> Result<Value, String> {
    let [re, subject] = args else {
        return Err(format!(
            "re-find: esperava 2 argumentos (regex e string), recebeu {}",
            args.len()
        ));
    };
    let (Value::Regex(source), Value::Str(text)) = (re, subject) else {
        return Err(format!(
            "re-find: esperava regex e string, recebeu {} e {}",
            re.type_name(),
            subject.type_name()
        ));
    };
    let text: Vec<char> = text.chars().collect();
    let found = Pattern::compile(source)?.find(&text, 0);
    Ok(found.map_or(Value::Nil, |found| match_value(&text, &found)))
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
        groups => Value::Vector(Rc::new(groups.iter().map(part).collect())),
    }
}

#[cfg(test)]
#[path = "../tests/unit/core_regex/mod.rs"]
mod tests;
