//! `defmulti` and `defmethod` in the build-time interpreter (#1090).
//!
//! A macro body or helper can dispatch through a multimethod its namespace
//! defined earlier. The two macros expand to calls of the bootstrap helpers in
//! `core.clj`, which keep each multimethod's method table in an atom closed
//! over by the multimethod fn:
//!
//! - `(defmulti name doc? attr-map? dispatch-fn & options)` becomes
//!   `(def name (__multi-fn "name" dispatch-fn default hierarchy))`, where
//!   `default` is the `:default` option or `:default`, and `hierarchy` the
//!   `:hierarchy` option or nil, for the global hierarchy (#1272);
//! - `(defmethod name dispatch-value & fn-tail)` becomes
//!   `(__add-method name dispatch-value (fn & fn-tail))`.
//!
//! Dispatch compares values with `=`, so a vector dispatch value matches
//! element by element; without an exact match it follows `isa?` of the
//! hierarchy once one exists (see `core.clj`). `prefer-method` does not
//! apply. Evaluating `defmulti` again replaces the
//! multimethod and drops its methods; the JVM keeps an existing one. The
//! expander evaluates each top-level form once, so this does not arise there.

use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, SForm};

/// The macros this module owns.
pub(crate) const MACROS: [&str; 2] = ["defmulti", "defmethod"];

/// Expands `defmulti` or `defmethod` with arguments `args`, or `None` for
/// another name or a malformed form.
pub(crate) fn expand(name: &str, args: &[SForm], span: Span) -> Option<SForm> {
    match name {
        "defmulti" => expand_defmulti(args, span),
        "defmethod" => expand_defmethod(args, span),
        _ => None,
    }
}

/// `(def name (__multi-fn "name" dispatch default hierarchy))`.
fn expand_defmulti(args: &[SForm], span: Span) -> Option<SForm> {
    let (target, rest) = args.split_first()?;
    let Form::Symbol(name) = target.node.strip_meta() else {
        return None;
    };
    let (dispatch, options) = without_documentation(rest).split_first()?;
    let node = |form: Form| Spanned::new(form, span);
    let create = node(Form::List(vec![
        node(Form::sym("__multi-fn")),
        node(Form::Str(name.name.clone())),
        dispatch.clone(),
        option(options, "default").unwrap_or_else(|| node(Form::kw("default"))),
        option(options, "hierarchy").unwrap_or_else(|| node(Form::Nil)),
    ]));
    Some(node(Form::List(vec![
        node(Form::sym("def")),
        target.clone(),
        create,
    ])))
}

/// `rest` without a leading docstring and attribute map, each skipped only
/// when more forms follow it.
fn without_documentation(mut rest: &[SForm]) -> &[SForm] {
    if rest.len() > 1 && matches!(rest[0].node.strip_meta(), Form::Str(_)) {
        rest = &rest[1..];
    }
    if rest.len() > 1 && matches!(rest[0].node.strip_meta(), Form::Map(_)) {
        rest = &rest[1..];
    }
    rest
}

/// The value form of option `:name` among the `key value` `options`.
fn option(options: &[SForm], name: &str) -> Option<SForm> {
    let is_named = |key: &SForm| key.node.strip_meta() == &Form::kw(name);
    options.chunks(2).find_map(|pair| match pair {
        [key, value] if is_named(key) => Some(value.clone()),
        _ => None,
    })
}

/// `(__add-method name dispatch-value (fn & fn-tail))`.
fn expand_defmethod(args: &[SForm], span: Span) -> Option<SForm> {
    let [target, dispatch_value, fn_tail @ ..] = args else {
        return None;
    };
    if fn_tail.is_empty() {
        return None;
    }
    let node = |form: Form| Spanned::new(form, span);
    // Core-qualified: a namespace may exclude `fn` (#1296).
    let mut method = vec![clojure_expand::core_symbol("fn", span)];
    method.extend(fn_tail.iter().cloned());
    Some(node(Form::List(vec![
        node(Form::sym("__add-method")),
        target.clone(),
        dispatch_value.clone(),
        node(Form::List(method)),
    ])))
}

#[cfg(test)]
#[path = "../tests/unit/multimethods/mod.rs"]
mod tests;
