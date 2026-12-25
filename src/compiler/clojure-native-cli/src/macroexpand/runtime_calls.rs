//! User-macro steps of `macroexpand-1` and `macroexpand` (#1297).
//!
//! A compiled program has no macro table, so `(macroexpand-1 'form)` with a
//! quoted literal is folded at build time. This stage owns the steps of the
//! program's own macros, which only its interpreters can run: when the quoted
//! form calls one, `macroexpand-1` becomes the quoted expansion and
//! `macroexpand` takes user steps until the head names no user macro, and then
//! leaves `(clojure.core/macroexpand 'expansion)` for the analyzer, which folds
//! the `clojure.core` macro steps. A step of a core macro whose result names a
//! user macro is not taken again, unlike the JVM's loop.
//!
//! Any other call, such as one with a computed form, passes through unchanged.

use super::scoped::is_local_head;
use super::GroupExpander;
use clojure_diagnostics::Diagnostic;
use clojure_expand::LexicalScope;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// How many steps a call takes: `macroexpand-1` one, `macroexpand` until
/// the head names no macro.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Steps {
    /// `macroexpand-1`.
    Once,
    /// `macroexpand`.
    Fully,
}

/// The steps and the quoted form of list `items` when it is
/// `(macroexpand-1 'form)` or `(macroexpand 'form)`, with an unqualified or
/// core-qualified head that no local in `scope` shadows; else `None`.
pub(super) fn runtime_call<'a>(
    items: &'a [SForm],
    scope: &LexicalScope,
) -> Option<(Steps, &'a SForm)> {
    let [head, arg] = items else {
        return None;
    };
    let Form::Symbol(name) = head.node.strip_meta() else {
        return None;
    };
    if is_local_head(name, scope) || !is_core_or_simple(name) {
        return None;
    }
    let steps = match name.name.as_str() {
        "macroexpand-1" => Steps::Once,
        "macroexpand" => Steps::Fully,
        _ => return None,
    };
    quoted(arg).map(|form| (steps, form))
}

/// Whether `name` is unqualified or qualified by `clojure.core`.
fn is_core_or_simple(name: &Name) -> bool {
    name.ns.as_deref().is_none_or(|ns| ns == "clojure.core")
}

/// The form `arg` quotes, when it is `(quote form)`.
fn quoted(arg: &SForm) -> Option<&SForm> {
    let Form::List(items) = arg.node.strip_meta() else {
        return None;
    };
    match items.as_slice() {
        [head, form] => match head.node.strip_meta() {
            Form::Symbol(name) if name.name == "quote" && is_core_or_simple(name) => Some(form),
            _ => None,
        },
        _ => None,
    }
}

/// `(quote form)` at `span`.
fn quote(form: SForm, span: Span) -> SForm {
    let head = Spanned::new(Form::Symbol(Name::simple("quote")), span);
    Spanned::new(Form::List(vec![head, form]), span)
}

/// The call that replaces a `steps` call on `form` after `user_steps` user
/// macro steps gave `expanded`, at `span`: `None` without a step, so the call
/// is kept; the quoted expansion for `macroexpand-1`; and for `macroexpand`
/// a new call on it, for the analyzer's core steps.
pub(super) fn replacement(
    steps: Steps,
    expanded: SForm,
    user_steps: usize,
    span: Span,
) -> Option<SForm> {
    if user_steps == 0 {
        return None;
    }
    let quoted = quote(expanded, span);
    match steps {
        Steps::Once => Some(quoted),
        Steps::Fully => {
            let head = Spanned::new(
                Form::Symbol(Name::qualified("clojure.core", "macroexpand")),
                span,
            );
            Some(Spanned::new(Form::List(vec![head, quoted]), span))
        }
    }
}

impl GroupExpander<'_> {
    /// The build-time replacement of `(macroexpand-1 'form)` or
    /// `(macroexpand 'form)` in `items` at `span` whose form calls a user
    /// macro, or `None` to keep the call (see the module documentation).
    ///
    /// # Errors
    ///
    /// Returns the diagnostic of a failing macro step, as for any call.
    pub(super) fn fold_runtime_call(
        &mut self,
        items: &[SForm],
        span: Span,
        depth: usize,
        scope: &LexicalScope,
    ) -> Result<Option<SForm>, Diagnostic> {
        let Some((steps, form)) = runtime_call(items, scope) else {
            return Ok(None);
        };
        let mut expanded = form.clone();
        let mut user_steps = 0;
        while user_steps < super::MAX_EXPANSION_DEPTH {
            let Some(next) = self.expand_call(&expanded, depth + user_steps)? else {
                break;
            };
            expanded = next;
            user_steps += 1;
            if steps == Steps::Once {
                break;
            }
        }
        Ok(replacement(steps, expanded, user_steps, span))
    }
}

#[cfg(test)]
#[path = "../../tests/unit/macroexpand/runtime_calls/mod.rs"]
mod tests;
