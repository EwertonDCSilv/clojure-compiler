//! `for` and `doseq` comprehensions (issue #227).
//!
//! Core-macro expansion calls [`expand`] for both macros. Each binding level
//! becomes a `clojure.core/reduce` whose step function destructures the level's
//! binding, so nested levels are nested reductions and patterns use the normal
//! `fn` parameter destructuring. Modifiers apply in source order to the level
//! they follow: `:let` wraps the rest in `let`, `:when` skips the item, and
//! `:while` stops that level with `clojure.core/reduced`.
//!
//! `for` accumulates results by `conj` onto an empty list and reverses it, so it
//! is eager (the JVM's is lazy) and returns `()` when nothing matches. `doseq`
//! evaluates its body for effect and returns nil. Collections are evaluated once
//! per enclosing iteration, as on the JVM; maps fold over `[k v]` entries.
//! A malformed binding vector returns `None` and stays unexpanded.

use crate::destructure::Gensym;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// Which comprehension is being expanded.
#[derive(Clone, Copy)]
enum Kind {
    For,
    Doseq,
}

/// A modifier following a binding, in source order.
enum Modifier<'f> {
    Let(&'f SForm),
    When(&'f SForm),
    While(&'f SForm),
}

/// One binding level: its pattern, its collection and its modifiers.
struct Level<'f> {
    pattern: &'f SForm,
    coll: &'f SForm,
    modifiers: Vec<Modifier<'f>>,
}

/// Expands `(for [bindings] body)` or `(doseq [bindings] body...)`, or returns `None`.
pub(crate) fn expand(
    name: &str,
    args: &[SForm],
    span: Span,
    gensym: &mut Gensym<'_>,
) -> Option<SForm> {
    let kind = match name {
        "for" => Kind::For,
        "doseq" => Kind::Doseq,
        _ => return None,
    };
    let (bindings, body) = args.split_first()?;
    let Form::Vector(items) = bindings.node.strip_meta() else {
        return None;
    };
    if matches!(kind, Kind::For) && body.len() != 1 {
        return None;
    }
    let levels = parse_levels(items)?;
    let mut builder = Builder {
        span,
        gensym,
        kind,
        body,
    };
    Some(builder.comprehension(&levels))
}

/// Splits a binding vector into levels with their modifiers.
///
/// Returns `None` for an odd vector, a modifier before any binding, an unknown
/// keyword or an empty vector.
fn parse_levels(items: &[SForm]) -> Option<Vec<Level<'_>>> {
    if items.is_empty() || !items.len().is_multiple_of(2) {
        return None;
    }
    let mut levels: Vec<Level<'_>> = Vec::new();
    for pair in items.chunks_exact(2) {
        let modifier = match pair[0].node.strip_meta() {
            Form::Keyword(k) if k.ns.is_none() => match k.name.as_str() {
                "let" => Modifier::Let(&pair[1]),
                "when" => Modifier::When(&pair[1]),
                "while" => Modifier::While(&pair[1]),
                _ => return None,
            },
            _ => {
                levels.push(Level {
                    pattern: &pair[0],
                    coll: &pair[1],
                    modifiers: Vec::new(),
                });
                continue;
            }
        };
        levels.last_mut()?.modifiers.push(modifier);
    }
    Some(levels)
}

/// Builds spanned forms and fresh accumulator locals for one comprehension.
struct Builder<'g, 'a, 'b> {
    span: Span,
    gensym: &'g mut Gensym<'a>,
    kind: Kind,
    body: &'b [SForm],
}

impl Builder<'_, '_, '_> {
    /// Unqualified symbol at the comprehension's span.
    fn sym(&self, name: &str) -> SForm {
        Spanned::new(Form::sym(name), self.span)
    }

    /// A `clojure.core`-qualified symbol, which user locals cannot shadow.
    fn core(&self, name: &str) -> SForm {
        Spanned::new(
            Form::Symbol(Name::qualified("clojure.core", name)),
            self.span,
        )
    }

    /// List form at the comprehension's span.
    fn list(&self, items: Vec<SForm>) -> SForm {
        Spanned::new(Form::List(items), self.span)
    }

    /// The whole comprehension: the folded levels, reversed (`for`) or nil (`doseq`).
    fn comprehension(&mut self, levels: &[Level<'_>]) -> SForm {
        let init = match self.kind {
            Kind::For => self.list(vec![self.core("list")]),
            Kind::Doseq => Spanned::new(Form::Nil, self.span),
        };
        let folded = self.level(levels, init);
        match self.kind {
            Kind::For => self.list(vec![self.core("reverse"), folded]),
            Kind::Doseq => self.list(vec![
                self.sym("do"),
                folded,
                Spanned::new(Form::Nil, self.span),
            ]),
        }
    }

    /// `(clojure.core/reduce (fn [acc pattern] step) init coll)` for the first level.
    fn level(&mut self, levels: &[Level<'_>], init: SForm) -> SForm {
        // INVARIANT: `parse_levels` and `continuation` never pass an empty slice.
        let (level, inner) = levels.split_first().expect("parse_levels yields a level");
        let name = (self.gensym)("acc");
        let acc = self.sym(&name);
        let step = self.modifiers(&level.modifiers, inner, &acc);
        let params = Spanned::new(Form::Vector(vec![acc, level.pattern.clone()]), self.span);
        let function = self.list(vec![self.core("fn"), params, step]);
        self.list(vec![
            self.core("reduce"),
            function,
            init,
            level.coll.clone(),
        ])
    }

    /// Applies `modifiers` in order, then the inner levels or the final step.
    fn modifiers(&mut self, modifiers: &[Modifier<'_>], inner: &[Level<'_>], acc: &SForm) -> SForm {
        let Some((modifier, rest)) = modifiers.split_first() else {
            return self.continuation(inner, acc);
        };
        let rest_form = self.modifiers(rest, inner, acc);
        match modifier {
            Modifier::Let(bindings) => {
                self.list(vec![self.core("let"), (*bindings).clone(), rest_form])
            }
            Modifier::When(test) => self.list(vec![
                self.sym("if"),
                (*test).clone(),
                rest_form,
                acc.clone(),
            ]),
            Modifier::While(test) => {
                let stop = self.list(vec![self.core("reduced"), acc.clone()]);
                self.list(vec![self.sym("if"), (*test).clone(), rest_form, stop])
            }
        }
    }

    /// The next level folded into `acc`, or the body's contribution at the innermost level.
    fn continuation(&mut self, inner: &[Level<'_>], acc: &SForm) -> SForm {
        if !inner.is_empty() {
            return self.level(inner, acc.clone());
        }
        match self.kind {
            Kind::For => self.list(vec![self.core("conj"), acc.clone(), self.body[0].clone()]),
            Kind::Doseq => {
                let mut form = vec![self.sym("do")];
                form.extend(self.body.iter().cloned());
                form.push(acc.clone());
                self.list(form)
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/comprehension/mod.rs"]
mod tests;
