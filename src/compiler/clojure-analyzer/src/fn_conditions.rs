//! Condition maps of `fn`, `defn`, and `defn-` (issue #392).
//!
//! As in the JVM `fn` macro, a method body whose first form is a map followed by
//! more forms treats that map as conditions. Each `:pre` form becomes an `assert`
//! before the body; each `:post` form becomes an `assert` evaluated with `%` bound
//! to the body result, which is then returned:
//!
//! ```text
//! ([n] {:pre [(even? n)] :post [(pos? %)]} body...)
//! => ([n] (clojure.core/assert (even? n))
//!         (let* [% (do body...)] (clojure.core/assert (pos? %)) %))
//! ```
//!
//! A map that is the only body form stays the return value. A condition map without
//! conditions is dropped and the rest of the body is kept in a `do`, so a following
//! map literal is never mistaken for another condition map. This rewrite runs before
//! self-reference ([`crate::named_fn`]) and destructuring ([`crate::destructure`]),
//! which both wrap the body and would hide the map; destructured names are therefore
//! visible to the conditions, as on the JVM.

use crate::destructure;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// Rewrites the condition maps of every method of `(head args...)`, or returns
/// `None` when no method has one.
///
/// `head` must be `fn`, `defn`, or `defn-`; other heads return `None`. The name,
/// docstring, and attribute map before the methods are kept unchanged.
pub(crate) fn expand(head: &str, args: &[SForm], span: Span) -> Option<SForm> {
    if !matches!(head, "fn" | "defn" | "defn-") {
        return None;
    }
    let prefix = destructure::prefix_len(args);
    let methods = rewrite_methods(&args[prefix..])?;
    let mut items = vec![Spanned::new(Form::sym(head), span)];
    items.extend(args[..prefix].iter().cloned());
    items.extend(methods);
    Some(Spanned::new(Form::List(items), span))
}

/// Rewrites a single `[params] body...` method or a sequence of
/// `([params] body...)` arities; `None` when nothing changes.
///
/// Forms that are not arity lists (such as a trailing `defn` attribute map) are
/// copied unchanged.
fn rewrite_methods(methods: &[SForm]) -> Option<Vec<SForm>> {
    let first = methods.first()?;
    if matches!(first.node.strip_meta(), Form::Vector(_)) {
        let body = rewrite_body(&methods[1..])?;
        return Some([vec![first.clone()], body].concat());
    }
    let mut changed = false;
    let output = methods
        .iter()
        .map(|method| match rewrite_arity(method) {
            Some(rewritten) => {
                changed = true;
                rewritten
            }
            None => method.clone(),
        })
        .collect();
    changed.then_some(output)
}

/// Rewrites one `([params] body...)` arity list, or returns `None`.
fn rewrite_arity(method: &SForm) -> Option<SForm> {
    let Form::List(parts) = method.node.strip_meta() else {
        return None;
    };
    let (params, body) = parts.split_first()?;
    let body = rewrite_body(body)?;
    let items = [vec![params.clone()], body].concat();
    Some(Spanned::new(Form::List(items), method.span))
}

/// Replaces a leading condition map of `body` with its assertions.
///
/// Returns `None` when `body` does not start with a map followed by more forms, or
/// when `:pre`/`:post` is present but is not a vector of forms.
fn rewrite_body(body: &[SForm]) -> Option<Vec<SForm>> {
    let (conditions, rest) = body.split_first()?;
    let Form::Map(pairs) = conditions.node.strip_meta() else {
        return None;
    };
    if rest.is_empty() {
        return None;
    }
    let pre = condition_forms(pairs, "pre")?;
    let post = condition_forms(pairs, "post")?;
    let span = conditions.span;
    let mut output: Vec<SForm> = pre.iter().map(assertion).collect();
    match (output.is_empty(), post.is_empty()) {
        (_, false) => output.push(checked_result(rest, &post, span)),
        (false, true) => output.extend(rest.iter().cloned()),
        (true, true) => output.push(do_form(rest, span)),
    }
    Some(output)
}

/// The forms under keyword `key` of a condition map: empty when absent, `None`
/// when the value is not a vector.
fn condition_forms(pairs: &[(SForm, SForm)], key: &str) -> Option<Vec<SForm>> {
    let value = pairs.iter().find_map(|(k, v)| {
        matches!(k.node.strip_meta(), Form::Keyword(n) if n.ns.is_none() && n.name == key)
            .then_some(v)
    });
    match value.map(|v| v.node.strip_meta()) {
        None => Some(Vec::new()),
        Some(Form::Vector(items)) => Some(items.clone()),
        Some(_) => None,
    }
}

/// `(let* [% (do body...)] (clojure.core/assert post)... %)`.
fn checked_result(body: &[SForm], post: &[SForm], span: Span) -> SForm {
    let result = Spanned::new(Form::sym("%"), span);
    let binding = Spanned::new(
        Form::Vector(vec![result.clone(), do_form(body, span)]),
        span,
    );
    let mut items = vec![Spanned::new(Form::sym("let*"), span), binding];
    items.extend(post.iter().map(assertion));
    items.push(result);
    Spanned::new(Form::List(items), span)
}

/// `(clojure.core/assert condition)`, spanned at the condition.
fn assertion(condition: &SForm) -> SForm {
    let assert = Form::Symbol(Name::qualified("clojure.core", "assert"));
    Spanned::new(
        Form::List(vec![
            Spanned::new(assert, condition.span),
            condition.clone(),
        ]),
        condition.span,
    )
}

/// `(do body...)`.
fn do_form(body: &[SForm], span: Span) -> SForm {
    let mut items = vec![Spanned::new(Form::sym("do"), span)];
    items.extend(body.iter().cloned());
    Spanned::new(Form::List(items), span)
}

#[cfg(test)]
#[path = "../tests/unit/fn_conditions/mod.rs"]
mod tests;
