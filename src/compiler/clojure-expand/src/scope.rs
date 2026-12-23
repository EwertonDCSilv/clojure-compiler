//! Lexical locals that binding forms introduce while forms are rewritten.
//!
//! A rewriting pass (core-macro expansion) visits each operand of a list. When
//! the list is a binding form, the operands in its scope must see the names it
//! binds so that [`crate::classify_head`] lets a local shadow a macro.
//! [`rewrite_operands`] applies the scoping rule of each binding form; the pass
//! supplies the rewrite of a single form through [`ScopedRewrite`].
//!
//! The rules follow the JVM's forms: `let`-like bindings are sequential, a
//! named `fn` sees its own name, `letfn` sees all its names, `defrecord` and
//! `deftype` methods see the fields, and `catch` binds the exception. Binding
//! patterns themselves are kept as written; only their names are bound.
//! Destructuring patterns contribute every name they bind
//! ([`pattern_names`]). An unknown head scopes nothing, which keeps the pass's
//! previous behavior for forms it does not model.

use clojure_syntax::{Form, SForm};

/// The stack of visible local names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LexicalScope {
    names: Vec<String>,
}

impl LexicalScope {
    /// Makes `name` visible until [`LexicalScope::restore`] drops it.
    pub fn bind(&mut self, name: impl Into<String>) {
        self.names.push(name.into());
    }

    /// A mark to [`LexicalScope::restore`] later.
    pub fn depth(&self) -> usize {
        self.names.len()
    }

    /// Drops every name bound since `depth` was taken.
    pub fn restore(&mut self, depth: usize) {
        self.names.truncate(depth);
    }

    /// The visible names, innermost last; a shadowed name appears once per
    /// binding.
    pub fn names(&self) -> impl DoubleEndedIterator<Item = &str> {
        self.names.iter().map(String::as_str)
    }

    /// Binds every name of destructuring `pattern`.
    pub fn bind_pattern(&mut self, pattern: &SForm) {
        for name in pattern_names(pattern) {
            self.bind(name);
        }
    }
}

impl crate::LexicalView for LexicalScope {
    fn is_local(&self, name: &str) -> bool {
        self.names.iter().any(|bound| bound == name)
    }
}

/// The local names a binding pattern binds: a symbol, a vector pattern
/// (`[a & rest :as all]`) or a map pattern (`{a :a :keys [b] :as m}`).
pub fn pattern_names(pattern: &SForm) -> Vec<String> {
    let mut names = Vec::new();
    collect_pattern(pattern, &mut names);
    names
}

/// Appends the names of `pattern` to `names`.
fn collect_pattern(pattern: &SForm, names: &mut Vec<String>) {
    match pattern.node.strip_meta() {
        Form::Symbol(name) if name.ns.is_none() && name.name != "&" => {
            names.push(name.name.clone());
        }
        Form::Vector(items) => items.iter().for_each(|item| collect_pattern(item, names)),
        Form::Map(pairs) => pairs
            .iter()
            .for_each(|(key, value)| collect_map_entry(key, value, names)),
        _ => {}
    }
}

/// Appends the names one map-pattern entry binds: `:keys`/`:strs`/`:syms`
/// vectors, `:as`, or a `pattern lookup-key` pair; `:or` binds nothing.
fn collect_map_entry(key: &SForm, value: &SForm, names: &mut Vec<String>) {
    let Form::Keyword(keyword) = key.node.strip_meta() else {
        collect_pattern(key, names);
        return;
    };
    match keyword.name.as_str() {
        "keys" | "strs" | "syms" => collect_key_names(value, names),
        "as" => collect_pattern(value, names),
        _ => {}
    }
}

/// Appends the local names of a `:keys`-style vector: the name part of each
/// symbol or keyword.
fn collect_key_names(value: &SForm, names: &mut Vec<String>) {
    let Form::Vector(items) = value.node.strip_meta() else {
        return;
    };
    for item in items {
        if let Form::Symbol(name) | Form::Keyword(name) = item.node.strip_meta() {
            names.push(name.name.clone());
        }
    }
}

/// How a binding form scopes its operands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binder {
    /// `(let [pattern init ...] body)`: sequential bindings, then the body.
    Let,
    /// `(fn name? [params] body)` or `(fn name? ([params] body) ...)`.
    Fn,
    /// `(defn name doc? attrs? arities)`: the name is the Var, not a local.
    Defn,
    /// `(defmethod name dispatch-value fn-tail)`.
    Defmethod,
    /// `(letfn [(name arities) ...] body)`: every name is visible everywhere.
    Letfn,
    /// `(catch Class name body)`.
    Catch,
    /// `(defrecord Name [fields] specs)`: methods see the fields.
    Fields,
    /// `(reify specs)`, `(extend-type T specs)`: each list operand is a method.
    Methods,
}

/// The binder of core form `name`, or `None` when it binds no locals.
pub fn binder(name: &str) -> Option<Binder> {
    Some(match name {
        "let" | "let*" | "loop" | "loop*" | "with-open" | "dotimes" => Binder::Let,
        "fn" | "fn*" => Binder::Fn,
        "defn" | "defn-" => Binder::Defn,
        "defmethod" => Binder::Defmethod,
        "letfn" | "letfn*" => Binder::Letfn,
        "catch" => Binder::Catch,
        "defrecord" | "deftype" => Binder::Fields,
        "reify" | "extend-type" | "extend-protocol" | "proxy" => Binder::Methods,
        _ => return None,
    })
}

/// The rewrite of one form under the current locals, supplied by a pass.
pub trait ScopedRewrite {
    /// Rewrites `form` with `scope` as its visible locals.
    fn rewrite(&mut self, form: SForm, scope: &mut LexicalScope) -> SForm;
}

/// The operands of a list with head `binder` (`items` without the head),
/// each rewritten by `pass` with the locals the binder makes visible to it.
///
/// `scope` is restored before returning. `None` rewrites every operand in the
/// enclosing scope.
pub fn rewrite_operands(
    binder: Option<Binder>,
    operands: Vec<SForm>,
    scope: &mut LexicalScope,
    pass: &mut impl ScopedRewrite,
) -> Vec<SForm> {
    let depth = scope.depth();
    let mut cx = Rewriting { scope, pass };
    let rewritten = match binder {
        None => cx.all(operands),
        Some(Binder::Let) => cx.let_like(operands),
        Some(Binder::Fn) => cx.fn_tail(operands),
        Some(Binder::Defn) => cx.defn(operands),
        Some(Binder::Defmethod) => cx.defmethod(operands),
        Some(Binder::Letfn) => cx.letfn(operands),
        Some(Binder::Catch) => cx.catch(operands),
        Some(Binder::Fields) => cx.fields(operands),
        Some(Binder::Methods) => cx.methods(operands),
    };
    cx.scope.restore(depth);
    rewritten
}

/// A pass and the scope it rewrites in, while one list's operands are visited.
struct Rewriting<'s, P> {
    scope: &'s mut LexicalScope,
    pass: &'s mut P,
}

impl<P: ScopedRewrite> Rewriting<'_, P> {
    /// Rewrites `form` in the current scope.
    fn one(&mut self, form: SForm) -> SForm {
        self.pass.rewrite(form, self.scope)
    }

    /// Rewrites every form in the current scope.
    fn all(&mut self, forms: Vec<SForm>) -> Vec<SForm> {
        forms.into_iter().map(|form| self.one(form)).collect()
    }

    /// `[pattern init ...] body`: each init sees the earlier names, the body
    /// sees all of them.
    fn let_like(&mut self, mut operands: Vec<SForm>) -> Vec<SForm> {
        if operands.is_empty() {
            return operands;
        }
        let body = operands.split_off(1);
        let bindings = operands.remove(0);
        let span = bindings.span;
        let bindings = match bindings.node {
            Form::Vector(items) => SForm::new(Form::Vector(self.sequential(items)), span),
            other => self.one(SForm::new(other, span)),
        };
        let mut rewritten = vec![bindings];
        rewritten.extend(self.all(body));
        rewritten
    }

    /// The items of a binding vector: inits rewritten, then their pattern bound.
    fn sequential(&mut self, items: Vec<SForm>) -> Vec<SForm> {
        let mut rewritten = Vec::with_capacity(items.len());
        let mut items = items.into_iter();
        while let Some(pattern) = items.next() {
            let init = items.next().map(|init| self.one(init));
            self.scope.bind_pattern(&pattern);
            rewritten.push(pattern);
            rewritten.extend(init);
        }
        rewritten
    }

    /// `name? [params] body` or `name? ([params] body) ...`.
    fn fn_tail(&mut self, mut operands: Vec<SForm>) -> Vec<SForm> {
        let mut rewritten = Vec::new();
        if let Some(first) = operands.first() {
            if matches!(first.node.strip_meta(), Form::Symbol(_)) {
                self.scope.bind_pattern(first);
                rewritten.push(operands.remove(0));
            }
        }
        rewritten.extend(self.arities(operands));
        rewritten
    }

    /// One `[params] body` arity, or several `([params] body)` lists.
    fn arities(&mut self, operands: Vec<SForm>) -> Vec<SForm> {
        let single = operands
            .first()
            .is_some_and(|first| matches!(first.node.strip_meta(), Form::Vector(_)));
        if single {
            return self.arity_body(operands);
        }
        operands
            .into_iter()
            .map(|arity| match arity.node {
                Form::List(parts) => SForm::new(Form::List(self.arity_body(parts)), arity.span),
                other => self.one(SForm::new(other, arity.span)),
            })
            .collect()
    }

    /// `[params] body`: the body sees the parameters.
    fn arity_body(&mut self, mut parts: Vec<SForm>) -> Vec<SForm> {
        let depth = self.scope.depth();
        let body = parts.split_off(parts.len().min(1));
        if let Some(params) = parts.first() {
            self.scope.bind_pattern(params);
        }
        parts.extend(self.all(body));
        self.scope.restore(depth);
        parts
    }

    /// `name doc? attrs? arities`.
    fn defn(&mut self, mut operands: Vec<SForm>) -> Vec<SForm> {
        let start = operands
            .iter()
            .take(3)
            .take_while(|form| !is_arity_start(form))
            .count();
        let tail = operands.split_off(start.min(operands.len()));
        operands.extend(self.arities(tail));
        operands
    }

    /// `name dispatch-value fn-tail`.
    fn defmethod(&mut self, mut operands: Vec<SForm>) -> Vec<SForm> {
        if operands.len() < 2 {
            return self.all(operands);
        }
        let tail = operands.split_off(2);
        let dispatch = operands.pop().map(|form| self.one(form));
        operands.extend(dispatch);
        operands.extend(self.fn_tail(tail));
        operands
    }

    /// `[(name arities) ...] body`: all the names are bound first.
    fn letfn(&mut self, mut operands: Vec<SForm>) -> Vec<SForm> {
        let Some(Form::Vector(specs)) = operands.first().map(|form| form.node.strip_meta()) else {
            return self.all(operands);
        };
        for spec in specs {
            if let Some(name) = list_head(spec) {
                self.scope.bind_pattern(name);
            }
        }
        let body = operands.split_off(1);
        let specs = operands.remove(0);
        let span = specs.span;
        let Form::Vector(specs) = specs.node else {
            return operands;
        };
        let specs = specs.into_iter().map(|spec| self.method(spec)).collect();
        let mut rewritten = vec![SForm::new(Form::Vector(specs), span)];
        rewritten.extend(self.all(body));
        rewritten
    }

    /// `Class name body`.
    fn catch(&mut self, mut operands: Vec<SForm>) -> Vec<SForm> {
        if operands.len() < 2 {
            return operands;
        }
        let body = operands.split_off(2);
        self.scope.bind_pattern(&operands[1]);
        operands.extend(self.all(body));
        operands
    }

    /// `Name [fields] specs`: methods see the fields.
    fn fields(&mut self, mut operands: Vec<SForm>) -> Vec<SForm> {
        if operands.len() < 2 {
            return operands;
        }
        let specs = operands.split_off(2);
        self.scope.bind_pattern(&operands[1]);
        operands.extend(self.methods(specs));
        operands
    }

    /// Specs whose list operands are methods: `(name [params] body)`.
    fn methods(&mut self, operands: Vec<SForm>) -> Vec<SForm> {
        operands.into_iter().map(|spec| self.method(spec)).collect()
    }

    /// One `(name arities)` method or `letfn` spec; other forms are rewritten.
    fn method(&mut self, spec: SForm) -> SForm {
        let span = spec.span;
        match spec.node {
            Form::List(mut parts) if list_head_symbol(&parts) => {
                let arities = parts.split_off(1);
                parts.extend(self.arities(arities));
                SForm::new(Form::List(parts), span)
            }
            other => self.one(SForm::new(other, span)),
        }
    }
}

/// Whether `form` starts the arities of a `defn`: a parameter vector or an
/// arity list.
fn is_arity_start(form: &SForm) -> bool {
    matches!(form.node.strip_meta(), Form::Vector(_) | Form::List(_))
}

/// The first item of list `form`.
fn list_head(form: &SForm) -> Option<&SForm> {
    match form.node.strip_meta() {
        Form::List(items) => items.first(),
        _ => None,
    }
}

/// Whether `parts` starts with a symbol.
fn list_head_symbol(parts: &[SForm]) -> bool {
    parts
        .first()
        .is_some_and(|head| matches!(head.node.strip_meta(), Form::Symbol(_)))
}

#[cfg(test)]
#[path = "../tests/unit/scope/mod.rs"]
mod tests;
