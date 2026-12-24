//! Printed forms compared up to a consistent renaming of generated names
//! (#1192, ADR-0030 §3 and AD6).
//!
//! `gensym`, auto-gensyms (`x#`) and the destructuring expanders number the
//! names they generate, and the numbers differ between the JVM, the AOT
//! build and the bootstrap interpreter. A case whose output prints expanded
//! forms declares `normalize = ["generated-names"]`: before its standard
//! output is compared, every generated name is renamed `G__<n>` in order of
//! first appearance: the JVM's `or__5600__auto__` and the native
//! `or__5__auto` both become `G__1`. The prefixes and suffixes of generated
//! names are not compared, since only their identity is observable by a
//! correct program. Each distinct name of one output maps to one name of the
//! other, so a form that reuses a name where the other has two, or any other
//! difference of form, still fails the comparison.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A normalization applied to a case's output before it is compared.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Normalization {
    /// Generated names are renamed in order of first appearance.
    GeneratedNames,
}

/// The suffixes an auto-gensym may carry after its number: the JVM writes
/// `__auto__`, the native expanders `__auto`.
const AUTO_SUFFIXES: [&str; 2] = ["__auto__", "__auto"];

/// `text` with every generated name renamed `G__<n>`, `n` counting distinct
/// names from 1 in order of first appearance. String literals, keywords and
/// character literals are copied unchanged.
pub fn normalize_generated_names(text: &str) -> String {
    let mut names = HashMap::new();
    let mut output = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let length = if first == '"' {
            string_length(rest)
        } else if is_symbol_char(first) {
            rest.find(|c: char| !is_symbol_char(c))
                .unwrap_or(rest.len())
        } else {
            first.len_utf8()
        };
        let (token, tail) = rest.split_at(length);
        output.push_str(&renamed(token, &mut names));
        rest = tail;
    }
    output
}

/// Whether `c` may occur in a printed symbol or keyword.
fn is_symbol_char(c: char) -> bool {
    !c.is_whitespace() && !"()[]{}\",;'`^@~".contains(c)
}

/// The byte length of the string literal that starts `text`, closing quote
/// included; the rest of `text` when the literal is not closed.
fn string_length(text: &str) -> usize {
    let mut escaped = false;
    for (index, c) in text.char_indices().skip(1) {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => return index + 1,
            _ => {}
        }
    }
    text.len()
}

/// `token` renamed when it is a generated name, numbering new names after
/// those already in `names`.
fn renamed(token: &str, names: &mut HashMap<String, usize>) -> String {
    if !is_generated_name(token) {
        return token.to_string();
    }
    let next = names.len() + 1;
    let number = *names.entry(token.to_string()).or_insert(next);
    format!("G__{number}")
}

/// Whether `token` is a generated name: `<prefix>__<number>` followed by an
/// optional [`AUTO_SUFFIXES`] entry, where the number is digits with an
/// optional `_<digits>` part (the native reader's auto-gensyms). Keywords,
/// characters and tokens that start with a digit are not names.
pub(crate) fn is_generated_name(token: &str) -> bool {
    let Some(first) = token.chars().next() else {
        return false;
    };
    if first == ':' || first == '\\' || first.is_ascii_digit() {
        return false;
    }
    let body = AUTO_SUFFIXES
        .iter()
        .find_map(|suffix| token.strip_suffix(suffix))
        .unwrap_or(token);
    let Some((prefix, number)) = body.rsplit_once("__") else {
        return false;
    };
    !prefix.is_empty() && number.split('_').count() <= 2 && number.split('_').all(is_digits)
}

/// Whether `text` is one or more ASCII digits.
fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// `text` with the normalizations of `normalize` applied.
pub(crate) fn normalized(text: &str, normalize: &[Normalization]) -> String {
    match normalize.contains(&Normalization::GeneratedNames) {
        true => normalize_generated_names(text),
        false => text.to_string(),
    }
}

#[cfg(test)]
#[path = "../tests/unit/normalize/mod.rs"]
mod tests;
