//! Decides which symbolic tokens are symbols or keywords, as Clojure 1.12.5
//! `LispReader.matchSymbol` does, and splits them into a [`Name`].
//!
//! A token is valid when it matches `symbolPat`,
//! `[:]?([\D&&[^/]].*/)?(/|[\D&&[^/]][^/]*)`, unless its namespace group ends
//! with `:/`, its name group ends with `:`, or it contains `::` after its first
//! character. Such a symbol or keyword splits at its first `/`, so `a/b/c` has
//! namespace `a` and name `b/c`, and `/` alone is a simple name. A symbol that
//! fails `symbolPat` may still be an array-class symbol matching
//! `arraySymbolPat`, `([\D&&[^/:]].*)/([1-9])`, which splits at its last `/`:
//! `a/b/1` has namespace `a/b` and name `1`. Resolving those classes is #81.
//!
//! `\D` is any character but an ASCII digit, as in Java regular expressions,
//! so Unicode digits may start a name. Auto-resolved keywords `::k` use their
//! own grammar in the reader. An invalid token is E0036 over the whole token.

use clojure_syntax::Name;

/// Whether `c` may start a namespace or a name: `[\D&&[^/]]`.
fn starts_name(c: char) -> bool {
    !c.is_ascii_digit() && c != '/'
}

/// Matches `([\D&&[^/]].*/)?(/|[\D&&[^/]][^/]*)` against all of `text` and
/// returns its namespace and name groups, or `None` without a match.
///
/// The name group cannot contain `/`, so it follows the last slash, except
/// for the name `/` itself after a namespace ending in `/` (`a//`).
fn match_groups(text: &str) -> Option<(Option<&str>, &str)> {
    if text == "/" {
        return Some((None, text));
    }
    if !text.chars().next().is_some_and(starts_name) {
        return None;
    }
    if !text.contains('/') {
        return Some((None, text));
    }
    if let Some(namespace) = text.strip_suffix('/') {
        return namespace.ends_with('/').then_some((Some(namespace), "/"));
    }
    let slash = text.rfind('/')?;
    let (namespace, name) = text.split_at(slash + 1);
    name.chars()
        .next()
        .filter(|&c| starts_name(c))
        .map(|_| (Some(namespace), name))
}

/// Whether the symbolic token `token`, including a keyword's leading `:`,
/// matches `symbolPat` and passes the three `matchSymbol` exclusions.
///
/// The optional `:` is tried consumed first, like the greedy regex, and only
/// the first match is checked against the exclusions.
fn matches_symbol_pattern(token: &str) -> bool {
    let candidates = token.strip_prefix(':').into_iter().chain([token]);
    let Some((namespace, name)) = candidates.into_iter().find_map(match_groups) else {
        return false;
    };
    let colon_namespace = namespace.is_some_and(|namespace| namespace.ends_with(":/"));
    let inner_double_colon = token.match_indices("::").any(|(index, _)| index >= 1);
    !(colon_namespace || name.ends_with(':') || inner_double_colon)
}

/// Splits a valid token at its first `/`; `/` alone is a simple name.
fn split_first_slash(token: &str) -> Name {
    match token.split_once('/') {
        Some((namespace, name)) if !namespace.is_empty() => Name::qualified(namespace, name),
        _ => Name::simple(token),
    }
}

/// Matches `arraySymbolPat` and splits the token at its last `/`.
fn array_class_symbol(token: &str) -> Option<Name> {
    let (component, dimension) = token.rsplit_once('/')?;
    let valid_dimension = matches!(dimension.as_bytes(), [b'1'..=b'9']);
    let valid_component = component
        .chars()
        .next()
        .is_some_and(|c| starts_name(c) && c != ':');
    (valid_dimension && valid_component).then(|| Name::qualified(component, dimension))
}

/// The name of the symbol spelled `token`, or `None` for an invalid token.
///
/// The reserved tokens `nil`, `true` and `false` are handled by the caller.
pub(crate) fn symbol_name(token: &str) -> Option<Name> {
    if matches_symbol_pattern(token) {
        Some(split_first_slash(token))
    } else {
        array_class_symbol(token)
    }
}

/// The name of the keyword `:token`, or `None` for an invalid token.
pub(crate) fn keyword_name(token: &str) -> Option<Name> {
    matches_symbol_pattern(&format!(":{token}")).then(|| split_first_slash(token))
}

#[cfg(test)]
#[path = "../tests/unit/symbol_token/mod.rs"]
mod tests;
