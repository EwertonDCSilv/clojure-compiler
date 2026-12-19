//! The `clojure.core.async` `go` macro in compiled code (ADR-0023, #369).
//!
//! Native programs have one thread, so a `go` block cannot block a thread at
//! `<!`/`>!` as the JVM's state machine does. After [`crate::expand_all`], this
//! pass rewrites every `(go body...)` into continuation-passing style:
//!
//! ```clojure
//! (clojure.core.async/__go (fn* [k] <body calling k with its value>))
//! ```
//!
//! where `(<! port)` becomes `(clojure.core.async/__take port (fn* [v] rest))`,
//! `(>! port val)` becomes `(clojure.core.async/__put port val (fn* [ok] rest))`
//! and the continuation `rest` is the remainder of the block. The compiled-core
//! targets run every continuation through the dispatch queue, so a block never
//! grows the stack across a park.
//!
//! Supported park positions are the expression positions of `do`, `if`,
//! `let`/`let*`, `loop`/`loop*`, function-call arguments (evaluated left to
//! right, as before) and vector, map and set literals. A `loop` that parks
//! becomes a local named function whose `recur` re-enters it through
//! `clojure.core.async/__bounce`. A park inside `fn`, `try`, `letfn`, `binding`
//! or another special form is E0100, because it would need the JVM's state
//! machine. Nested `go` blocks are rewritten first and are opaque to the outer
//! one, and quoted data is never traversed.
//!
//! This module recognizes blocks and walks the program; the `cps` submodule
//! rewrites one block body.
//!
//! The names `go`, `<!` and `>!` are recognized by the current namespace's
//! `:require` of `clojure.core.async` (alias, `:refer` or `:refer :all`) or by
//! full qualification; a local that shadows them is not distinguished.

use crate::refers::form_refers;
use crate::top_level::{form_aliases, form_ns};
use clojure_diagnostics::Diagnostic;
use clojure_span::Spanned;
use clojure_syntax::{Form, Name, SForm};
use std::collections::HashSet;

mod cps;

/// The namespace whose `go`, `<!` and `>!` this pass rewrites.
const ASYNC_NS: &str = "clojure.core.async";

/// Special forms whose operands are not all evaluated expressions in order; a
/// park inside them is rejected.
const OPAQUE_FORMS: &[&str] = &[
    "fn*",
    "fn",
    "letfn",
    "letfn*",
    "try",
    "binding",
    "def",
    "set!",
    ".",
    "..",
    "case*",
    "reify",
    "deftype",
    "defrecord",
    "new",
    "var",
];

/// How the current namespace names `clojure.core.async`.
#[derive(Debug, Default)]
struct AsyncNames {
    /// Aliases of `clojure.core.async` (`:as`).
    aliases: HashSet<String>,
    /// Names referred unqualified (`:refer [...]`).
    referred: HashSet<String>,
    /// Whether everything is referred (`:refer :all`, `:use`).
    all: bool,
}

impl AsyncNames {
    /// The names the `ns` form `form` gives to `clojure.core.async`.
    fn of_ns_form(form: &SForm) -> Self {
        let refers = form_refers(form);
        Self {
            aliases: form_aliases(form)
                .into_iter()
                .filter(|(_, target)| target == ASYNC_NS)
                .map(|(alias, _)| alias)
                .collect(),
            referred: refers
                .names
                .into_iter()
                .filter(|(_, target)| target == ASYNC_NS)
                .map(|(name, _)| name)
                .collect(),
            all: refers.all.iter().any(|target| target == ASYNC_NS),
        }
    }

    /// Whether `sym` names `clojure.core.async/<name>` here.
    fn names(&self, sym: &Name, name: &str) -> bool {
        if sym.name != name {
            return false;
        }
        match &sym.ns {
            Some(ns) => ns == ASYNC_NS || self.aliases.contains(ns),
            None => self.all || self.referred.contains(name),
        }
    }
}

/// Rewrites every `go` block of the expanded top-level `forms`.
///
/// # Errors
///
/// E0100 for `<!`/`>!` in a position the rewrite does not support.
pub(crate) fn rewrite_program(forms: &[SForm]) -> Result<Vec<SForm>, Diagnostic> {
    let mut names = AsyncNames::default();
    let mut counter = 0;
    let mut out = Vec::with_capacity(forms.len());
    for form in forms {
        if form_ns(form).is_some() {
            names = AsyncNames::of_ns_form(form);
            out.push(form.clone());
            continue;
        }
        let mut rewriter = Rewriter {
            names: &names,
            counter: &mut counter,
        };
        // Most forms have no block; scanning first avoids copying them.
        if rewriter.contains_go(form) {
            out.push(rewriter.walk(form)?);
        } else {
            out.push(form.clone());
        }
    }
    Ok(out)
}

/// The list items of `form`, through metadata.
fn list_items(form: &SForm) -> Option<&[SForm]> {
    match form.node.strip_meta() {
        Form::List(items) if !items.is_empty() => Some(items),
        _ => None,
    }
}

/// The head symbol of list `form`.
fn head_symbol(form: &SForm) -> Option<&Name> {
    match list_items(form)?.first()?.node.strip_meta() {
        Form::Symbol(name) => Some(name),
        _ => None,
    }
}

/// Whether the head of `form` is `name`, unqualified or `clojure.core/`-qualified
/// as core-macro expansions write it (#983).
fn head_is(form: &SForm, name: &str) -> bool {
    head_symbol(form).is_some_and(|head| crate::core_names::names_form(head, name))
}

/// Rewriting state for one top-level form.
struct Rewriter<'a> {
    names: &'a AsyncNames,
    /// Build-wide counter for generated names.
    counter: &'a mut u64,
}

impl Rewriter<'_> {
    /// Fresh `__cljn_go_<prefix>_<n>` name.
    fn fresh(&mut self, prefix: &str) -> String {
        *self.counter += 1;
        format!("__cljn_go_{prefix}_{}", self.counter)
    }

    /// Whether `form` is a `go` call.
    fn is_go(&self, form: &SForm) -> bool {
        head_symbol(form).is_some_and(|head| self.names.names(head, "go"))
    }

    /// Whether `form` is a `<!` or `>!` call.
    fn is_park(&self, form: &SForm) -> bool {
        head_symbol(form)
            .is_some_and(|head| self.names.names(head, "<!") || self.names.names(head, ">!"))
    }

    /// Copies `form`, rewriting each `go` block bottom-up.
    fn walk(&mut self, form: &SForm) -> Result<SForm, Diagnostic> {
        let span = form.span;
        let node = match form.node.strip_meta() {
            Form::List(items) if head_is(form, "quote") => Form::List(items.clone()),
            Form::List(items) => {
                let items = self.walk_all(items)?;
                if self.is_go(form) {
                    return self.rewrite_go(&items[1..], span);
                }
                Form::List(items)
            }
            Form::Vector(items) => Form::Vector(self.walk_all(items)?),
            Form::Set(items) => Form::Set(self.walk_all(items)?),
            Form::Map(pairs) => Form::Map(
                pairs
                    .iter()
                    .map(|(k, v)| Ok((self.walk(k)?, self.walk(v)?)))
                    .collect::<Result<_, Diagnostic>>()?,
            ),
            _ => return Ok(form.clone()),
        };
        Ok(Spanned::new(node, span))
    }

    /// Whether `form` contains a `go` block outside quoted data.
    fn contains_go(&self, form: &SForm) -> bool {
        match form.node.strip_meta() {
            Form::List(_) if head_is(form, "quote") => false,
            Form::List(items) | Form::Vector(items) | Form::Set(items) => {
                self.is_go(form) || items.iter().any(|item| self.contains_go(item))
            }
            Form::Map(pairs) => pairs
                .iter()
                .any(|(k, v)| self.contains_go(k) || self.contains_go(v)),
            _ => false,
        }
    }

    /// Rewrites each of `items`.
    fn walk_all(&mut self, items: &[SForm]) -> Result<Vec<SForm>, Diagnostic> {
        items.iter().map(|item| self.walk(item)).collect()
    }
}

#[cfg(test)]
#[path = "../tests/unit/go_blocks/mod.rs"]
mod tests;
