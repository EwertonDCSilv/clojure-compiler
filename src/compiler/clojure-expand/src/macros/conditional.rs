//! Binding-conditional, conditional-threading and `condp` macros (issue #226).
//!
//! Core-macro expansion calls [`expand`] for `when-let`, `if-let`, `when-some`,
//! `if-some`, `cond->`, `cond->>`, `some->`, `some->>`, `condp`, `declare`,
//! `comment`, `assert`, `case`, `delay` (a thunk wrapped by
//! `clojure.core/__cljn-delay`, issue #280) and `future` (a thunk passed to
//! `clojure.core/future-call`, #432), and `lazy-seq` (a thunk passed to
//! `clojure.core/__cljn-lazy-new`, #812), `when-first`, `as->` and `lazy-cat`
//! (#999).
//! Each expansion follows the Clojure 1.12.5 macro: the tested or threaded value
//! is bound once to a generated local named as the JVM names it (`G__N`,
//! `pred__N`, `temp__N__auto__`; #1232), and binding forms go through an inner
//! `let`, so destructuring works. `(declare a b)` is `(do (def a) (def b))`;
//! `comment` expands to `nil`, its body never analyzed. `case` delegates to
//! [`super::case`].
//!
//! A malformed call returns `None` and stays unexpanded; the analyzer then reports
//! it as an unresolved call. `condp` without a matching clause or default throws
//! `(java.lang.IllegalArgumentException. "No matching clause: <value>")`, the
//! JVM's exception, and a `test :>> f` clause binds the predicate's result with
//! `if-let`, as the JVM macro does.
//!
//! `(when-first [x xs] body...)` binds `(seq xs)` once and, when it is non-nil,
//! binds `x` to its first item. `(as-> expr name form...)` is `(let [name expr
//! name form...] last-form)`, the name itself without forms. `(lazy-cat coll...)`
//! is `(concat (lazy-seq coll)...)`, so each collection is evaluated only when
//! the items before it are exhausted.
//!
//! `assert` (issue #270) returns nil for a truthy test and otherwise throws
//! `(ex-info "Assert failed: <message>\n<form>" {:kind :assertion-error})` with the
//! JVM's message text; the printed form is computed at build time, since native
//! code has no `pr-str`. Assertions are always enabled (no `*assert*`), and the
//! thrown value is an `ex-info` rather than `java.lang.AssertionError`.

use super::{auto_gensym, Gensym};
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

/// Expands one supported macro call, or returns `None`.
pub fn expand(name: &str, args: &[SForm], span: Span, gensym: &mut Gensym<'_>) -> Option<SForm> {
    let mut b = Builder { span, gensym };
    match name {
        "when-let" => b.binding_conditional(args, Test::Truthy, false),
        "if-let" => b.binding_conditional(args, Test::Truthy, true),
        "when-some" => b.binding_conditional(args, Test::NotNil, false),
        "if-some" => b.binding_conditional(args, Test::NotNil, true),
        "cond->" => b.cond_thread(args, "->"),
        "cond->>" => b.cond_thread(args, "->>"),
        "some->" => b.some_thread(args, "->"),
        "some->>" => b.some_thread(args, "->>"),
        "condp" => b.condp(args),
        "when-first" => b.when_first(args),
        "as->" => b.as_thread(args),
        "lazy-cat" => Some(b.lazy_cat(args)),
        // `comment` discards its body unanalyzed (issue #276).
        "comment" => Some(b.nil()),
        "declare" => Some(b.declare(args)),
        "assert" => b.assert(args),
        "case" => super::case::expand(args, span, &mut *b.gensym),
        "delay" => Some(b.thunk_call("__cljn-delay", args)),
        "lazy-seq" => Some(b.thunk_call("__cljn-lazy-new", args)),
        "future" => Some(b.thunk_call("future-call", args)),
        _ => None,
    }
}

/// How a binding conditional tests its value.
#[derive(Clone, Copy)]
enum Test {
    Truthy,
    NotNil,
}

/// Builds spanned forms and fresh locals for one expansion.
struct Builder<'g, 'a> {
    span: Span,
    gensym: &'g mut Gensym<'a>,
}

impl Builder<'_, '_> {
    /// `(when-let [b v] body...)` / `(if-let [b v] then else?)` and the `-some` forms.
    fn binding_conditional(&mut self, args: &[SForm], test: Test, has_else: bool) -> Option<SForm> {
        let Form::Vector(binding) = args.first()?.node.strip_meta() else {
            return None;
        };
        let [pattern, value] = binding.as_slice() else {
            return None;
        };
        let body = &args[1..];
        if has_else && !(1..=2).contains(&body.len()) {
            return None;
        }
        let temp = self.local("temp");
        let bound = self.vector(vec![pattern.clone(), temp.clone()]);
        let then = match has_else {
            true => self.list(vec![self.core("let"), bound, body[0].clone()]),
            false => self.list([vec![self.core("let"), bound], body.to_vec()].concat()),
        };
        if !has_else && matches!(test, Test::Truthy) {
            let when = self.list(vec![self.core("when"), temp.clone(), then]);
            return Some(self.let_one(temp, value.clone(), when));
        }
        let otherwise = if has_else { body.get(1).cloned() } else { None };
        let check = match test {
            Test::Truthy => temp.clone(),
            Test::NotNil => self.list(vec![self.core("nil?"), temp.clone()]),
        };
        let branches = match test {
            Test::Truthy => vec![then, otherwise.unwrap_or_else(|| self.nil())],
            Test::NotNil => vec![otherwise.unwrap_or_else(|| self.nil()), then],
        };
        let conditional = self.list([vec![self.sym("if"), check], branches].concat());
        Some(self.let_one(temp, value.clone(), conditional))
    }

    /// `(cond-> x test form ...)`: thread `x` through each form whose test holds.
    fn cond_thread(&mut self, args: &[SForm], arrow: &str) -> Option<SForm> {
        let (start, clauses) = args.split_first()?;
        if clauses.len() % 2 != 0 {
            return None;
        }
        let value = self.gensym_local("G__");
        let steps = clauses
            .chunks_exact(2)
            .map(|clause| {
                let threaded = self.list(vec![self.core(arrow), value.clone(), clause[1].clone()]);
                self.list(vec![
                    self.sym("if"),
                    clause[0].clone(),
                    threaded,
                    value.clone(),
                ])
            })
            .collect();
        Some(self.rebinding(value, start, steps))
    }

    /// `(some-> x form ...)`: thread `x` until a step yields nil.
    fn some_thread(&mut self, args: &[SForm], arrow: &str) -> Option<SForm> {
        let (start, forms) = args.split_first()?;
        let value = self.gensym_local("G__");
        let steps = forms
            .iter()
            .map(|form| {
                let threaded = self.list(vec![self.core(arrow), value.clone(), form.clone()]);
                let is_nil = self.list(vec![self.core("nil?"), value.clone()]);
                self.list(vec![self.sym("if"), is_nil, self.nil(), threaded])
            })
            .collect();
        Some(self.rebinding(value, start, steps))
    }

    /// `(clojure.core/let [value start value step ...] last-step)`, as the
    /// JVM's conditional threading macros build it: every step but the last
    /// rebinds `value`, and the last one, or `value` without steps, is the body.
    fn rebinding(&self, value: SForm, start: &SForm, mut steps: Vec<SForm>) -> SForm {
        let body = steps.pop().unwrap_or_else(|| value.clone());
        let mut bindings = vec![value.clone(), start.clone()];
        for step in steps {
            bindings.extend([value.clone(), step]);
        }
        self.list(vec![self.core("let"), self.vector(bindings), body])
    }

    /// `(when-first [x xs] body...)`: `body` with `x` bound to the first item of
    /// a non-empty `(seq xs)`, else nil, as `(clojure.core/when-let [xs#
    /// (seq xs)] (clojure.core/let [x (first xs#)] body...))`.
    fn when_first(&mut self, args: &[SForm]) -> Option<SForm> {
        let (binding, body) = args.split_first()?;
        let Form::Vector(binding) = binding.node.strip_meta() else {
            return None;
        };
        let [pattern, coll] = binding.as_slice() else {
            return None;
        };
        let items = self.local("xs");
        let head = self.list(vec![self.core("first"), items.clone()]);
        let bound = self.vector(vec![pattern.clone(), head]);
        let then = self.list([vec![self.core("let"), bound], body.to_vec()].concat());
        let seq = self.list(vec![self.core("seq"), coll.clone()]);
        let tested = self.vector(vec![items, seq]);
        Some(self.list(vec![self.core("when-let"), tested, then]))
    }

    /// `(as-> expr name form...)`: rebinds `name` to each form in turn.
    fn as_thread(&mut self, args: &[SForm]) -> Option<SForm> {
        let [start, name, forms @ ..] = args else {
            return None;
        };
        let mut bindings = vec![name.clone(), start.clone()];
        let (result, steps) = match forms.split_last() {
            Some((last, steps)) => (last.clone(), steps),
            None => (name.clone(), forms),
        };
        for step in steps {
            bindings.extend([name.clone(), step.clone()]);
        }
        Some(self.list(vec![self.core("let"), self.vector(bindings), result]))
    }

    /// `(lazy-cat coll...)`: `(concat (lazy-seq coll)...)`.
    fn lazy_cat(&mut self, colls: &[SForm]) -> SForm {
        let mut joined = vec![self.core("concat")];
        joined.extend(
            colls
                .iter()
                .map(|coll| self.list(vec![self.core("lazy-seq"), coll.clone()])),
        );
        self.list(joined)
    }

    /// `(condp pred expr test result ... default?)`, including `test :>> f` clauses.
    fn condp(&mut self, args: &[SForm]) -> Option<SForm> {
        let [pred, expr, clauses @ ..] = args else {
            return None;
        };
        let pred_local = self.gensym_local("pred__");
        let expr_local = self.gensym_local("expr__");
        let body = self.condp_clauses(clauses, &pred_local, &expr_local)?;
        let bindings = self.vector(vec![pred_local, pred.clone(), expr_local, expr.clone()]);
        Some(self.list(vec![self.core("let"), bindings, body]))
    }

    /// Lowers the clause list of `condp` into nested conditionals.
    fn condp_clauses(&mut self, clauses: &[SForm], pred: &SForm, expr: &SForm) -> Option<SForm> {
        match clauses {
            [] => Some(self.no_matching_clause(expr)),
            [default] => Some(default.clone()),
            [test, marker, function, rest @ ..] if is_arrow_marker(marker) => {
                let result = self.local("p");
                let applied = self.list(vec![function.clone(), result.clone()]);
                let otherwise = self.condp_clauses(rest, pred, expr)?;
                let check = self.list(vec![pred.clone(), test.clone(), expr.clone()]);
                let binding = self.vector(vec![result, check]);
                Some(self.list(vec![self.core("if-let"), binding, applied, otherwise]))
            }
            [test, result, rest @ ..] => {
                let otherwise = self.condp_clauses(rest, pred, expr)?;
                let check = self.list(vec![pred.clone(), test.clone(), expr.clone()]);
                Some(self.list(vec![self.sym("if"), check, result.clone(), otherwise]))
            }
        }
    }

    /// `(assert x)` / `(assert x message)`: `(if x nil (throw (ex-info text data)))`,
    /// where `text` is `"Assert failed: " message "\n" <printed x>` as on the JVM.
    fn assert(&mut self, args: &[SForm]) -> Option<SForm> {
        let (test, message) = match args {
            [test] => (test, None),
            [test, message] => (test, Some(message)),
            _ => return None,
        };
        let mut text = vec![self.core("str"), self.string("Assert failed: ")];
        if let Some(message) = message {
            text.extend([message.clone(), self.string("\n")]);
        }
        text.push(self.string(&test.node.to_string()));
        let kind = |name: &str| Spanned::new(Form::Keyword(Name::simple(name)), self.span);
        let data = Spanned::new(
            Form::Map(vec![(kind("kind"), kind("assertion-error"))]),
            self.span,
        );
        let info = self.list(vec![self.core("ex-info"), self.list(text), data]);
        let fail = self.list(vec![self.sym("throw"), info]);
        Some(self.list(vec![self.sym("if"), test.clone(), self.nil(), fail]))
    }

    /// Expands delay, future or lazy-seq into its core constructor with a thunk.
    fn thunk_call(&mut self, function: &str, body: &[SForm]) -> SForm {
        let mut thunk = vec![
            self.core("fn"),
            Spanned::new(Form::Vector(Vec::new()), self.span),
        ];
        thunk.extend(body.iter().cloned());
        let make = Spanned::new(
            Form::Symbol(Name::qualified("clojure.core", function)),
            self.span,
        );
        self.list(vec![make, self.list(thunk)])
    }

    /// String literal at the expansion span.
    fn string(&self, text: &str) -> SForm {
        Spanned::new(Form::Str(text.into()), self.span)
    }

    /// `(throw (java.lang.IllegalArgumentException. (str "No matching clause: "
    /// expr)))`, the JVM's exception.
    fn no_matching_clause(&mut self, expr: &SForm) -> SForm {
        let message = Spanned::new(Form::Str("No matching clause: ".into()), self.span);
        let text = self.list(vec![self.core("str"), message, expr.clone()]);
        let class = self.sym("java.lang.IllegalArgumentException.");
        let exception = self.list(vec![class, text]);
        self.list(vec![self.sym("throw"), exception])
    }

    /// `(let [local value] body)`.
    fn let_one(&self, local: SForm, value: SForm, body: SForm) -> SForm {
        self.list(vec![
            self.core("let"),
            self.vector(vec![local, value]),
            body,
        ])
    }

    /// A fresh local named as the JVM auto-gensym `stem#`.
    fn local(&mut self, stem: &str) -> SForm {
        let name = auto_gensym(self.gensym, stem);
        self.sym(&name)
    }

    /// A fresh local named as the JVM's `(gensym prefix)`.
    fn gensym_local(&mut self, prefix: &str) -> SForm {
        let name = (self.gensym)(prefix);
        self.sym(&name)
    }

    /// `(declare a b)`: `(do (def a) (def b))`, one definition without a root
    /// per name, each name carrying the JVM's `{:declared true}` metadata
    /// merged into its own, so `^:dynamic` survives (#1298).
    fn declare(&self, names: &[SForm]) -> SForm {
        let defs = names
            .iter()
            .map(|name| self.list(vec![self.sym("def"), declared_name(name)]));
        self.list(std::iter::once(self.sym("do")).chain(defs).collect())
    }

    /// Unqualified symbol at the expansion span: a special form or a local.
    fn sym(&self, name: &str) -> SForm {
        Spanned::new(Form::sym(name), self.span)
    }

    /// The core symbol `clojure.core/name` at the expansion span.
    fn core(&self, name: &str) -> SForm {
        crate::core_symbol(name, self.span)
    }

    /// `nil` at the expansion span.
    fn nil(&self) -> SForm {
        Spanned::new(Form::Nil, self.span)
    }

    /// List form at the expansion span.
    fn list(&self, items: Vec<SForm>) -> SForm {
        Spanned::new(Form::List(items), self.span)
    }

    /// Vector form at the expansion span.
    fn vector(&self, items: Vec<SForm>) -> SForm {
        Spanned::new(Form::Vector(items), self.span)
    }
}

/// Whether `form` is the `:>>` marker of a `condp` clause.
fn is_arrow_marker(form: &SForm) -> bool {
    matches!(form.node.strip_meta(), Form::Keyword(k) if k.ns.is_none() && k.name == ">>")
}

/// Name form `name` with `:declared true` added to its metadata map, as the
/// JVM's `(vary-meta name assoc :declared true)`: a `^Tag` hint becomes its
/// `:tag` entry.
fn declared_name(name: &SForm) -> SForm {
    let flag = (
        Spanned::new(Form::Keyword(Name::simple("declared")), name.span),
        Spanned::new(Form::Bool(true), name.span),
    );
    let (mut entries, form) = match &name.node {
        Form::Meta { meta, form } => match &meta.node {
            Form::Map(entries) => (entries.clone(), form.clone()),
            _ => {
                let tag = Spanned::new(Form::Keyword(Name::simple("tag")), meta.span);
                (vec![(tag, (**meta).clone())], form.clone())
            }
        },
        _ => (Vec::new(), Box::new(name.clone())),
    };
    entries.push(flag);
    let meta = Box::new(Spanned::new(Form::Map(entries), name.span));
    Spanned::new(Form::Meta { meta, form }, name.span)
}

#[cfg(test)]
#[path = "../../tests/unit/macros/conditional/mod.rs"]
mod tests;
