//! `for` and `doseq` comprehensions (issues #227, #986).
//!
//! Core-macro expansion calls [`expand`] for both macros. Modifiers apply in
//! source order to the level they follow: `:let` wraps the rest in `let`,
//! `:when` skips the item, and `:while` stops that level.
//!
//! `for` is lazy, as on the JVM (ADR-0028 G6). Each binding level becomes a
//! named generator `(fn iter [s] (lazy-seq (loop [s (seq s)] ...)))` applied to
//! the level's collection. A skipped item `recur`s to the next one, so long runs
//! of skipped items cost no stack; the innermost level `cons`es the body onto
//! the generator of its rest, and an outer level `concat`s the non-empty seq of
//! its inner level with its own rest. `doseq` stays eager: each level is a
//! `clojure.core/reduce` whose step destructures the binding, and `:while` stops
//! the level with `clojure.core/reduced`; it returns nil.
//!
//! Collections are evaluated once per enclosing iteration, as on the JVM; maps
//! yield `[k v]` entries. A malformed binding vector returns `None` and stays
//! unexpanded.

use super::{auto_gensym, Gensym};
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
pub fn expand(name: &str, args: &[SForm], span: Span, gensym: &mut Gensym<'_>) -> Option<SForm> {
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

/// The generator name and seq local of one `for` level.
struct Cursor {
    iter: SForm,
    seq: SForm,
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

    /// A fresh local symbol named from `prefix`.
    fn fresh(&mut self, prefix: &str) -> SForm {
        let name = auto_gensym(self.gensym, prefix);
        self.sym(&name)
    }

    /// Nil at the comprehension's span.
    fn nil(&self) -> SForm {
        Spanned::new(Form::Nil, self.span)
    }

    /// The whole comprehension: the lazy generator of the first level (`for`),
    /// or the folded levels followed by nil (`doseq`).
    fn comprehension(&mut self, levels: &[Level<'_>]) -> SForm {
        match self.kind {
            Kind::For => self.lazy_level(levels),
            Kind::Doseq => {
                let folded = self.level(levels, self.nil());
                self.list(vec![self.sym("do"), folded, self.nil()])
            }
        }
    }

    /// `((fn iter [s] (lazy-seq (loop [s (seq s)] (if s (let [pattern (first s)]
    /// step) nil)))) coll)`: the lazy seq of the first level of a `for`.
    fn lazy_level(&mut self, levels: &[Level<'_>]) -> SForm {
        // INVARIANT: `parse_levels` and `lazy_continuation` never pass an empty slice.
        let (level, inner) = levels.split_first().expect("parse_levels yields a level");
        let cursor = Cursor {
            iter: self.fresh("iter"),
            seq: self.fresh("s"),
        };
        let item = self.list(vec![self.core("first"), cursor.seq.clone()]);
        let binding = Spanned::new(Form::Vector(vec![level.pattern.clone(), item]), self.span);
        let step = self.lazy_modifiers(&level.modifiers, inner, &cursor);
        let bound = self.list(vec![self.core("let"), binding, step]);
        let test = self.list(vec![self.sym("if"), cursor.seq.clone(), bound, self.nil()]);
        let start = self.list(vec![self.core("seq"), cursor.seq.clone()]);
        let loop_vector = Spanned::new(Form::Vector(vec![cursor.seq.clone(), start]), self.span);
        let looped = self.list(vec![self.core("loop"), loop_vector, test]);
        let lazy = self.list(vec![self.core("lazy-seq"), looped]);
        let params = Spanned::new(Form::Vector(vec![cursor.seq.clone()]), self.span);
        let generator = self.list(vec![self.core("fn"), cursor.iter, params, lazy]);
        self.list(vec![generator, level.coll.clone()])
    }

    /// Applies `modifiers` of a `for` level in order, then its continuation.
    fn lazy_modifiers(
        &mut self,
        modifiers: &[Modifier<'_>],
        inner: &[Level<'_>],
        cursor: &Cursor,
    ) -> SForm {
        let Some((modifier, rest)) = modifiers.split_first() else {
            return self.lazy_continuation(inner, cursor);
        };
        let rest_form = self.lazy_modifiers(rest, inner, cursor);
        match modifier {
            Modifier::Let(bindings) => {
                self.list(vec![self.core("let"), (*bindings).clone(), rest_form])
            }
            Modifier::When(test) => {
                let skip = self.skip_item(cursor);
                self.list(vec![self.sym("if"), (*test).clone(), rest_form, skip])
            }
            Modifier::While(test) => {
                self.list(vec![self.sym("if"), (*test).clone(), rest_form, self.nil()])
            }
        }
    }

    /// `(cons body (iter (rest s)))` at the innermost level; otherwise
    /// `(let [fs (seq inner)] (if fs (concat fs (iter (rest s))) (recur (next s))))`.
    fn lazy_continuation(&mut self, inner: &[Level<'_>], cursor: &Cursor) -> SForm {
        let remaining = self.list(vec![self.core("rest"), cursor.seq.clone()]);
        let rest_seq = self.list(vec![cursor.iter.clone(), remaining]);
        if inner.is_empty() {
            return self.list(vec![self.core("cons"), self.body[0].clone(), rest_seq]);
        }
        let firsts = self.fresh("fs");
        let inner_seq = self.lazy_level(inner);
        let start = self.list(vec![self.core("seq"), inner_seq]);
        let binding = Spanned::new(Form::Vector(vec![firsts.clone(), start]), self.span);
        let joined = self.list(vec![self.core("concat"), firsts.clone(), rest_seq]);
        let skip = self.skip_item(cursor);
        let test = self.list(vec![self.sym("if"), firsts, joined, skip]);
        self.list(vec![self.core("let"), binding, test])
    }

    /// `(recur (next s))`: moves a `for` level to its next item.
    fn skip_item(&self, cursor: &Cursor) -> SForm {
        let next = self.list(vec![self.core("next"), cursor.seq.clone()]);
        self.list(vec![self.sym("recur"), next])
    }

    /// `(clojure.core/reduce (fn [acc pattern] step) init coll)` for the first
    /// `doseq` level.
    fn level(&mut self, levels: &[Level<'_>], init: SForm) -> SForm {
        // INVARIANT: `parse_levels` and `continuation` never pass an empty slice.
        let (level, inner) = levels.split_first().expect("parse_levels yields a level");
        let name = auto_gensym(self.gensym, "acc");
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

    /// Applies the `modifiers` of a `doseq` level in order, then the inner
    /// levels or the body.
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

    /// The next `doseq` level folded into `acc`, or the body run for effect at
    /// the innermost level.
    fn continuation(&mut self, inner: &[Level<'_>], acc: &SForm) -> SForm {
        if !inner.is_empty() {
            return self.level(inner, acc.clone());
        }
        let mut form = vec![self.sym("do")];
        form.extend(self.body.iter().cloned());
        form.push(acc.clone());
        self.list(form)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/macros/comprehension/mod.rs"]
mod tests;
