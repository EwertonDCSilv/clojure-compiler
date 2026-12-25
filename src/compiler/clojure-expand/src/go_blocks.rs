//! The `clojure.core.async` `go` rewrite shared by both engines (ADR-0023,
//! ADR-0029, #369, #1247).
//!
//! Native programs and the bootstrap interpreter have one thread, so a `go`
//! block cannot block a thread at `<!`/`>!` as the JVM's state machine does.
//! [`Rewriter::walk`] rewrites every `(go body...)` of a macro-expanded form
//! into continuation-passing style:
//!
//! ```clojure
//! (clojure.core.async/__go (fn* [k] <body calling k with its value>))
//! ```
//!
//! where `(<! port)` becomes `(clojure.core.async/__take port (fn* [v] rest))`,
//! `(>! port val)` becomes `(clojure.core.async/__put port val (fn* [ok] rest))`
//! and the continuation `rest` is the remainder of the block. The
//! `clojure.core.async` targets run every continuation through the dispatch
//! queue, so a block never grows the stack across a park.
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
//! The analyzer rewrites the blocks of the expanded program after its core
//! macros; the interpreter rewrites one block when it evaluates it, after
//! `macroexpand-all` of its body. Each engine gives the [`AsyncNames`] its
//! namespace declares; a local that shadows them is not distinguished. This
//! module recognizes blocks and walks a form; the `cps` submodule rewrites
//! one block body.

use clojure_diagnostics::Diagnostic;
use clojure_span::Spanned;
use clojure_syntax::{Form, Name, SForm};
use std::collections::HashSet;

mod cps;

/// The namespace whose `go`, `<!` and `>!` this pass rewrites.
pub const ASYNC_NS: &str = "clojure.core.async";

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
pub struct AsyncNames {
    /// Aliases of `clojure.core.async` (`:as`).
    pub aliases: HashSet<String>,
    /// Names referred unqualified (`:refer [...]`).
    pub referred: HashSet<String>,
    /// Whether everything is referred (`:refer :all`, `:use`).
    pub all: bool,
}

impl AsyncNames {
    /// Whether `sym` names `clojure.core.async/<name>` here.
    pub fn names(&self, sym: &Name, name: &str) -> bool {
        if sym.name != name {
            return false;
        }
        match &sym.ns {
            Some(ns) => ns == ASYNC_NS || self.aliases.contains(ns),
            None => self.all || self.referred.contains(name),
        }
    }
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
    head_symbol(form).is_some_and(|head| crate::names_form(head, name))
}

/// Rewriting state for the `go` blocks of one form.
pub struct Rewriter<'a> {
    names: &'a AsyncNames,
    /// Counter for generated names, shared by the caller's forms.
    counter: &'a mut u64,
}

impl<'a> Rewriter<'a> {
    /// A rewriter of the blocks that `names` recognizes, numbering its
    /// generated names from `counter`.
    pub fn new(names: &'a AsyncNames, counter: &'a mut u64) -> Self {
        Self { names, counter }
    }

    /// Fresh `__cljn_go_<prefix>_<n>` name.
    fn fresh(&mut self, prefix: &str) -> String {
        *self.counter += 1;
        format!("__cljn_go_{prefix}_{}", self.counter)
    }

    /// Whether `form` is a `go` call.
    pub fn is_go(&self, form: &SForm) -> bool {
        head_symbol(form).is_some_and(|head| self.names.names(head, "go"))
    }

    /// Whether `form` is a `<!` or `>!` call.
    fn is_park(&self, form: &SForm) -> bool {
        head_symbol(form)
            .is_some_and(|head| self.names.names(head, "<!") || self.names.names(head, ">!"))
    }

    /// Copies `form`, rewriting each `go` block bottom-up.
    ///
    /// # Errors
    ///
    /// E0100 for `<!`/`>!` in a position the rewrite does not support.
    pub fn walk(&mut self, form: &SForm) -> Result<SForm, Diagnostic> {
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
    pub fn contains_go(&self, form: &SForm) -> bool {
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
