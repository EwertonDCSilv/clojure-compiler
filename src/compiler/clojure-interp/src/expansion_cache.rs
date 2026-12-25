//! The expansions and closure methods the bootstrap interpreter builds once
//! per form (#1362).
//!
//! The JVM expands a macro call once, when it compiles the form; the
//! interpreter evaluates the form again on every call of the function that
//! holds it. Without a cache, every evaluation of `(lazy-seq …)`, `when-let`,
//! `cond` or a destructuring `let` built a fresh expansion, and every
//! evaluation of `fn` copied the function's body into the new closure. This
//! cache keeps:
//!
//! - the expansion of each call of a shared core macro
//!   ([`crate::shared_macros`]) and of each destructuring `let`, `loop` and
//!   `fn`, which are pure functions of the macro name, the operands, the
//!   call's span and the gensym counter, so a form evaluated again reuses its
//!   expansion and its generated names, as the JVM's single expansion does;
//! - the methods each `fn` form parses into, shared by every closure the form
//!   creates, so creating a closure copies no body and the forms of its body
//!   keep one address across closures.
//!
//! User macros, the protocol and multimethod macros and `defn` are not
//! cached: they read the namespace, the imports or `&env`, and a user macro
//! may be redefined.
//!
//! INVARIANT: an entry is found by the address and length of the operand
//! slice, but it is used only when the operands, the span and the macro name
//! are equal to the ones it was built from. Memory a freed form left and a
//! new form reuses therefore never yields another form's expansion. The
//! cache holds at most [`CAPACITY`] entries and starts over when full, so
//! forms evaluated once, such as those `eval` builds, do not accumulate.

use crate::fn_method::parse_methods;
use crate::{Control, EvalError, Interp};
use clojure_span::Span;
use clojure_syntax::SForm;
use clojure_value::FnMethod;
use std::collections::HashMap;
use std::rc::Rc;

/// The most entries the cache holds before it starts over.
const CAPACITY: usize = 1 << 14;

/// The heads whose destructuring expansion is cached.
const DESTRUCTURING_HEADS: [&str; 3] = ["let", "loop", "fn"];

/// The address and length of an operand slice.
type Key = (usize, usize);

/// The key of the operands `args`.
fn key(args: &[SForm]) -> Key {
    (args.as_ptr() as usize, args.len())
}

/// A form an entry was built from: its head name, operands and span.
struct Source {
    name: String,
    args: Vec<SForm>,
    span: Span,
}

impl Source {
    /// The source of `(name args...)` at `span`.
    fn of(name: &str, args: &[SForm], span: Span) -> Self {
        Source {
            name: name.to_owned(),
            args: args.to_vec(),
            span,
        }
    }

    /// Whether this is the source of `(name args...)` at `span`.
    fn is(&self, name: &str, args: &[SForm], span: Span) -> bool {
        self.span == span && self.name == name && self.args == args
    }
}

/// The expansions and closure methods already built, by operand address.
#[derive(Default)]
pub(crate) struct ExpansionCache {
    expansions: HashMap<Key, (Source, Rc<SForm>)>,
    methods: HashMap<Key, (Source, Rc<[FnMethod]>)>,
}

impl ExpansionCache {
    /// The expansion built from `(name args...)` at `span`, if any.
    fn expansion(&self, name: &str, args: &[SForm], span: Span) -> Option<Rc<SForm>> {
        let (source, expanded) = self.expansions.get(&key(args))?;
        source.is(name, args, span).then(|| Rc::clone(expanded))
    }

    /// Remembers `expanded` as the expansion of `(name args...)` at `span`.
    fn remember_expansion(&mut self, name: &str, args: &[SForm], span: Span, expanded: &Rc<SForm>) {
        self.make_room();
        let entry = (Source::of(name, args, span), Rc::clone(expanded));
        self.expansions.insert(key(args), entry);
    }

    /// The methods built from the `fn` operands `args` at `span`, if any.
    fn methods(&self, args: &[SForm], span: Span) -> Option<Rc<[FnMethod]>> {
        let (source, methods) = self.methods.get(&key(args))?;
        source.is("fn", args, span).then(|| Rc::clone(methods))
    }

    /// Remembers `methods` as those of the `fn` operands `args` at `span`.
    fn remember_methods(&mut self, args: &[SForm], span: Span, methods: &Rc<[FnMethod]>) {
        self.make_room();
        let entry = (Source::of("fn", args, span), Rc::clone(methods));
        self.methods.insert(key(args), entry);
    }

    /// Empties the cache when it holds [`CAPACITY`] entries.
    fn make_room(&mut self) {
        if self.expansions.len() + self.methods.len() >= CAPACITY {
            self.expansions.clear();
            self.methods.clear();
        }
    }

    /// The number of entries, for tests.
    #[cfg(test)]
    fn len(&self) -> usize {
        self.expansions.len() + self.methods.len()
    }
}

impl Interp {
    /// The expansion of shared core macro `(name args...)` at `span`, built
    /// on the form's first evaluation and reused afterwards.
    ///
    /// # Errors
    ///
    /// The expander's diagnostic for malformed operands; a failed expansion
    /// is not remembered.
    pub(crate) fn shared_expansion(
        &mut self,
        name: &str,
        args: &[SForm],
        span: Span,
    ) -> Result<Rc<SForm>, Control> {
        if let Some(expanded) = self.expansions.expansion(name, args, span) {
            return Ok(expanded);
        }
        let expanded = Rc::new(self.expand_shared(name, args, span)?);
        self.expansions
            .remember_expansion(name, args, span, &expanded);
        Ok(expanded)
    }

    /// The destructuring expansion of `(name args...)`, as
    /// [`Interp::expand_destructuring`] gives it, built once per form; `None`,
    /// which is not remembered, when the form binds only simple symbols.
    ///
    /// # Errors
    ///
    /// The diagnostic of the first malformed pattern.
    pub(crate) fn destructuring_expansion(
        &mut self,
        name: &str,
        args: &[SForm],
        span: Span,
    ) -> Result<Option<Rc<SForm>>, Control> {
        if !DESTRUCTURING_HEADS.contains(&name) {
            return Ok(None);
        }
        if let Some(expanded) = self.expansions.expansion(name, args, span) {
            return Ok(Some(expanded));
        }
        let Some(expanded) = self.expand_destructuring(name, args, span)? else {
            return Ok(None);
        };
        let expanded = Rc::new(expanded);
        self.expansions
            .remember_expansion(name, args, span, &expanded);
        Ok(Some(expanded))
    }

    /// The methods of `fn` operands `args` after the optional name, parsed
    /// on the form's first evaluation and shared by every closure it creates.
    ///
    /// # Errors
    ///
    /// The parse error of a malformed method; it is not remembered.
    pub(crate) fn closure_methods(
        &mut self,
        args: &[SForm],
        span: Span,
    ) -> Result<Rc<[FnMethod]>, EvalError> {
        if let Some(methods) = self.expansions.methods(args, span) {
            return Ok(methods);
        }
        let methods: Rc<[FnMethod]> = parse_methods(args, span)?.into();
        self.expansions.remember_methods(args, span, &methods);
        Ok(methods)
    }
}

#[cfg(test)]
#[path = "../tests/unit/expansion_cache/mod.rs"]
mod tests;
