//! `clojure.core.async` `go` blocks in the bootstrap interpreter (#1247).
//!
//! The compiled program rewrites each `(go body...)` into continuation-
//! passing style after macroexpansion (ADR-0023). The interpreter applies the
//! same rewrite, [`clojure_expand::go_blocks`], when it evaluates a `go`
//! call: it macroexpands the whole form, as the analyzer's `expand_all` does
//! first, rewrites it, and evaluates the result, which calls
//! `clojure.core.async/__go` and the other targets of `src/stdlib`'s
//! `clojure.core.async`. A park in a position the rewrite rejects fails with
//! its E0100 message.
//!
//! A head names `go`, `<!` or `>!` of `clojure.core.async` when it is
//! qualified by that namespace or by one of the current namespace's aliases
//! of it, or when its unqualified name resolves to that namespace's Var. A
//! local named `go` shadows the macro.
//!
//! [`Interp::run_pending_async`] runs the dispatch queue to empty after a
//! script, as the compiled program does after its last top-level form.

use crate::primitives::identical;
use crate::{Control, EvalError, Interp};
use clojure_expand::go_blocks::{AsyncNames, Rewriter, ASYNC_NS};
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, SForm};
use clojure_value::{Scope, Value};
use std::rc::Rc;

/// The `clojure.core.async` names the rewrite recognizes unqualified.
const ASYNC_OPERATORS: [&str; 3] = ["go", "<!", ">!"];

impl Interp {
    /// The rewritten form of the list `items` when it is a `go` block of
    /// `clojure.core.async`, else `None`.
    ///
    /// # Errors
    ///
    /// Returns the failure of a macro expansion, or the E0100 message of a
    /// park the rewrite does not support.
    pub(crate) fn go_block(
        &mut self,
        items: &[SForm],
        env: &Option<Rc<Scope>>,
        span: Span,
    ) -> Result<Option<SForm>, Control> {
        let Some(Form::Symbol(head)) = items.first().map(|head| head.node.strip_meta()) else {
            return Ok(None);
        };
        let shadowed = head.ns.is_none() && env.as_ref().is_some_and(|s| s.lookup("go").is_some());
        if head.name != "go" || shadowed {
            return Ok(None);
        }
        let names = self.async_names();
        if !names.names(head, "go") {
            return Ok(None);
        }
        let form = self.expand_all(&Spanned::new(Form::List(items.to_vec()), span), span)?;
        // Generated names only need to be unique within one rewrite: a block
        // nested in this one is rewritten with it.
        let mut counter = 0;
        Rewriter::new(&names, &mut counter)
            .walk(&form)
            .map(Some)
            .map_err(|diagnostic| {
                let at = diagnostic.span.unwrap_or(span);
                Control::Err(EvalError::at(diagnostic.message, at))
            })
    }

    /// How the code namespace names `clojure.core.async`: its aliases of it
    /// and the operators whose unqualified name resolves to its Vars.
    fn async_names(&self) -> AsyncNames {
        AsyncNames {
            aliases: self
                .aliases
                .iter()
                .filter(|(_, target)| *target == ASYNC_NS)
                .map(|(alias, _)| alias.clone())
                .collect(),
            referred: ASYNC_OPERATORS
                .into_iter()
                .filter(|name| self.refers_async(name))
                .map(str::to_owned)
                .collect(),
            all: false,
        }
    }

    /// Whether the unqualified `name` resolves to `clojure.core.async/name`.
    fn refers_async(&self, name: &str) -> bool {
        let target = self.globals.get(&format!("{ASYNC_NS}/{name}"));
        match (self.unqualified_global(name), target) {
            (Some(found), Some(target)) => identical(found, target),
            _ => false,
        }
    }

    /// `form` with every macro call expanded, outermost first, and quoted
    /// data kept, as `clojure.walk/macroexpand-all` does.
    ///
    /// # Errors
    ///
    /// Returns the failure of a macro expansion.
    fn expand_all(&mut self, form: &SForm, span: Span) -> Result<SForm, Control> {
        let mut form = form.clone();
        while let Some(expanded) = self.expand_once(&form, span)? {
            form = expanded;
        }
        let node = match &form.node {
            Form::List(items) if is_quote(items) => return Ok(form),
            Form::List(items) => Form::List(self.expand_each(items, span)?),
            Form::Vector(items) => Form::Vector(self.expand_each(items, span)?),
            Form::Set(items) => Form::Set(self.expand_each(items, span)?),
            Form::Map(pairs) => Form::Map(
                pairs
                    .iter()
                    .map(|(key, value)| {
                        Ok((self.expand_all(key, span)?, self.expand_all(value, span)?))
                    })
                    .collect::<Result<_, Control>>()?,
            ),
            _ => return Ok(form),
        };
        Ok(Spanned::new(node, form.span))
    }

    /// Each of `items` macroexpanded by [`Interp::expand_all`].
    fn expand_each(&mut self, items: &[SForm], span: Span) -> Result<Vec<SForm>, Control> {
        items
            .iter()
            .map(|item| self.expand_all(item, span))
            .collect()
    }

    /// Runs the `clojure.core.async` dispatch queue to empty when that
    /// namespace is loaded, so `go` blocks and callbacks a script started
    /// still run after its last form; does nothing otherwise.
    ///
    /// # Errors
    ///
    /// Returns the failure of the queued work that escapes its report.
    pub fn run_pending_async(&mut self) -> Result<Value, EvalError> {
        let Some(drain) = self
            .globals
            .get(&format!("{ASYNC_NS}/__run-pending!"))
            .cloned()
        else {
            return Ok(Value::Nil);
        };
        self.invoke(&drain, vec![], None)
            .map_err(|c| c.into_error(|| EvalError::new("`recur` inválido na fila do core.async")))
    }
}

/// Whether the list `items` is a `quote` form, whose operand is data.
fn is_quote(items: &[SForm]) -> bool {
    matches!(
        items.first().map(|head| head.node.strip_meta()),
        Some(Form::Symbol(name)) if clojure_expand::names_form(name, "quote")
    )
}

#[cfg(test)]
#[path = "../tests/unit/go_blocks/mod.rs"]
mod tests;
