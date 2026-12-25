//! Lexical locals while user macros expand (#1152).
//!
//! The build-time expander walks every form a namespace compiles. Binding
//! forms make their names visible to the operands they scope, through the
//! same [`clojure_expand::rewrite_operands`] rules the analyzer's core-macro
//! expansion uses. A list whose unqualified head names a visible local is a
//! call of that local, not a macro call. A macro receives the visible locals
//! as `&env`: a map from each local symbol to `nil`, or `nil` when no local
//! is visible, as at the top level on the JVM.
//!
//! The expander runs before core macros and destructuring expand, so `&env`
//! holds the names a pattern binds but not the generated `vec__N`/`map__N`
//! locals of the JVM's expansion.

use super::GroupExpander;
use clojure_diagnostics::Diagnostic;
use clojure_expand::{
    binder, classify_head, rewrite_operands, Binder, Head, LexicalScope, LexicalView, NsEnv,
    ScopedRewrite,
};
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};
use clojure_value::Value;
use std::collections::HashSet;

/// Whether list head `head` is an unqualified symbol naming a visible local.
pub(super) fn is_local_head(head: &Name, scope: &LexicalScope) -> bool {
    head.ns.is_none() && scope.is_local(&head.name)
}

/// How core form `head` scopes its operands, or `None` for a local, another
/// namespace's name or a non-symbol head.
pub(super) fn core_binder(head: &SForm, scope: &LexicalScope) -> Option<Binder> {
    let Form::Symbol(name) = head.node.strip_meta() else {
        return None;
    };
    match classify_head(name, scope, &NsEnv::default()) {
        Head::Special(special) => binder(special.name()),
        Head::Core(core) => binder(core),
        Head::Local | Head::Namespace | Head::Qualified => None,
    }
}

/// The `&env` of a macro called with `scope` visible: each distinct local
/// symbol mapped to `nil`, innermost binding first; `nil` without locals.
pub(super) fn env_value(scope: &LexicalScope) -> Value {
    let mut seen = HashSet::new();
    let entries: Vec<(Value, Value)> = scope
        .names()
        .rev()
        .filter(|name| seen.insert(*name))
        .map(|name| (Value::symbol(Name::simple(name)), Value::Nil))
        .collect();
    if entries.is_empty() {
        Value::Nil
    } else {
        Value::Map(clojure_value::PMap::from_pairs(entries))
    }
}

impl GroupExpander<'_> {
    /// Expands the operands of non-empty list `items` in the scope its head
    /// sets up. A symbol head is kept; any other head is an expression and
    /// expands in the enclosing scope.
    ///
    /// # Errors
    ///
    /// Returns the first diagnostic an operand's expansion reports.
    pub(super) fn expand_operands(
        &mut self,
        mut items: Vec<SForm>,
        span: Span,
        depth: usize,
        scope: &mut LexicalScope,
    ) -> Result<SForm, Diagnostic> {
        if items.is_empty() {
            return Ok(Spanned::new(Form::List(items), span));
        }
        let operands = items.split_off(1);
        let head = items.remove(0);
        let scoping = core_binder(&head, scope);
        let head = match head.node.strip_meta() {
            Form::Symbol(_) => head,
            _ => self.expand(head, depth, scope)?,
        };
        let mut pass = ScopedPass {
            expander: self,
            depth,
            failure: None,
        };
        let operands = rewrite_operands(scoping, operands, scope, &mut pass);
        if let Some(failure) = pass.failure {
            return Err(failure);
        }
        let mut rewritten = vec![head];
        rewritten.extend(operands);
        Ok(Spanned::new(Form::List(rewritten), span))
    }
}

/// Adapts the fallible expander to [`ScopedRewrite`]: the first failure is
/// kept, and later operands are returned unexpanded since the list is
/// discarded.
struct ScopedPass<'e, 'r> {
    expander: &'e mut GroupExpander<'r>,
    depth: usize,
    failure: Option<Diagnostic>,
}

impl ScopedRewrite for ScopedPass<'_, '_> {
    fn rewrite(&mut self, form: SForm, scope: &mut LexicalScope) -> SForm {
        if self.failure.is_some() {
            return form;
        }
        let span = form.span;
        match self.expander.expand(form, self.depth, scope) {
            Ok(expanded) => expanded,
            Err(diagnostic) => {
                self.failure = Some(diagnostic);
                Spanned::new(Form::Nil, span)
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/macroexpand/scoped/mod.rs"]
mod tests;
