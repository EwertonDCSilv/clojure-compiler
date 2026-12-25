//! The `:hierarchy` option of a top-level `defmulti` (#1272).
//!
//! `(defmulti name dispatch-fn :hierarchy href)` dispatches by the hierarchy
//! that reference `href` holds, such as regal's `#'flavor-hierarchy`. The
//! runtime keeps no hierarchy itself: program initialization registers the
//! reference with the compiled core by
//! `(clojure.core/__cljn-multi-hierarchy! <id> href)`, right after the
//! dispatch function, and the core's isa hook reads it on a call without an
//! exact method. A multimethod without the option dispatches by the global
//! hierarchy.

use clojure_span::Spanned;
use clojure_syntax::{Form, Name, SForm};

/// The `href` form of the `:hierarchy` option among the `key value` pairs
/// that follow the dispatch function of top-level `defmulti` form `f`, or
/// `None` without one.
pub(crate) fn hierarchy_option(f: &SForm) -> Option<SForm> {
    let Form::List(items) = f.node.strip_meta() else {
        return None;
    };
    let mut rest = items.get(2..)?;
    if rest.len() > 1 && matches!(rest[0].node.strip_meta(), Form::Str(_)) {
        rest = &rest[1..];
    }
    if rest.len() > 1 && matches!(rest[0].node.strip_meta(), Form::Map(_)) {
        rest = &rest[1..];
    }
    let options = rest.get(1..)?;
    options.chunks(2).find_map(|pair| match pair {
        [key, value] if key.node.strip_meta() == &Form::kw("hierarchy") => Some(value.clone()),
        _ => None,
    })
}

/// The form that registers hierarchy reference `href` for multimethod
/// number `method_id`, at the span of `href`.
pub(crate) fn registration(method_id: i64, href: SForm) -> SForm {
    let span = href.span;
    let node = |form: Form| Spanned::new(form, span);
    node(Form::List(vec![
        node(Form::Symbol(Name::qualified(
            "clojure.core",
            "__cljn-multi-hierarchy!",
        ))),
        node(Form::Int(method_id)),
        href,
    ]))
}

#[cfg(test)]
#[path = "../tests/unit/multi_hierarchy/mod.rs"]
mod tests;
