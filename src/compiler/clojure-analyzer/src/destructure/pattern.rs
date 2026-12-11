//! Binding-pattern grammar and the emitter of simple `let*` pairs.
//!
//! This is the single definition of the binding-pattern grammar used by both
//! expansion and analyzer diagnostics: [`validate`] runs the same [`Emitter`]
//! with a discarding name source. Vector patterns are parsed here; map patterns
//! are planned by `associative` and emitted here. It also holds the small form
//! builders shared with the parent module's `let`/`loop`/`fn` rewrites.

use super::associative;
use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, SForm};
use std::fmt::Display;

/// Supplies a fresh local name for a prefix; the expander keeps it deterministic.
pub(crate) type Gensym<'a> = dyn FnMut(&str) -> String + 'a;

/// One element of a vector pattern, in source order.
enum Element<'f> {
    /// A positional binding read with `nth`.
    Positional(&'f SForm),
    /// The binding after `&`, receiving the remaining sequence or `nil`.
    Rest(&'f SForm),
    /// The simple symbol after `:as`, receiving the whole value.
    As(&'f SForm),
}

/// Grammar position inside a vector pattern.
#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Positional,
    AfterRest,
    AfterAs,
}

/// Checks one binding pattern against the grammar without emitting code.
///
/// # Errors
///
/// Returns E0110 for a malformed pattern and E0100 for an associative one.
pub(crate) fn validate(pattern: &SForm) -> Result<(), Diagnostic> {
    let nil = Spanned::new(Form::Nil, pattern.span);
    Emitter::new(&mut |_| String::new()).bind(pattern, nil)
}

/// Accumulates the flat `name value` pairs of one generated `let*`.
pub(super) struct Emitter<'g, 'a> {
    gensym: &'g mut Gensym<'a>,
    pairs: Vec<SForm>,
}

impl<'g, 'a> Emitter<'g, 'a> {
    /// An emitter with no bindings yet, drawing fresh names from `gensym`.
    pub(super) fn new(gensym: &'g mut Gensym<'a>) -> Self {
        Self {
            gensym,
            pairs: Vec::new(),
        }
    }

    /// Binds `pattern` to `value`, recursing through nested vector patterns.
    pub(super) fn bind(&mut self, pattern: &SForm, value: SForm) -> Result<(), Diagnostic> {
        match pattern.node.strip_meta() {
            Form::Symbol(_) if is_local_name(pattern) => {
                self.pairs.extend([pattern.clone(), value]);
                Ok(())
            }
            Form::Symbol(name) => Err(malformed(
                pattern,
                format!("binding local deve ser símbolo simples: {name}"),
            )),
            Form::Vector(items) => self.bind_vector(pattern.span, items, value),
            Form::Map(entries) => self.bind_map(pattern.span, entries, value),
            other => Err(malformed(
                pattern,
                format!("forma de binding inválida: {other}"),
            )),
        }
    }

    /// Binds a vector pattern's value once, then each of its elements.
    fn bind_vector(&mut self, span: Span, items: &[SForm], value: SForm) -> Result<(), Diagnostic> {
        let elements = parse_vector(items)?;
        let whole = symbol(&(self.gensym)("vec"), span);
        self.pairs.extend([whole.clone(), value]);
        let mut index = 0;
        for element in elements {
            match element {
                Element::Positional(item) => {
                    self.bind(item, nth(&whole, index, item.span))?;
                    index += 1;
                }
                Element::Rest(item) => {
                    let remaining = self.remaining(&whole, index, item.span);
                    self.bind(item, remaining)?;
                }
                Element::As(name) => self.pairs.extend([name.clone(), whole.clone()]),
            }
        }
        Ok(())
    }

    /// Binds a map pattern's value once, coerced as on the JVM, then `:as` and
    /// each planned read.
    ///
    /// Every read is `(get whole key)`, or `(get whole key default)` when the
    /// target has an `:or` default.
    fn bind_map(
        &mut self,
        span: Span,
        entries: &[(SForm, SForm)],
        value: SForm,
    ) -> Result<(), Diagnostic> {
        let plan = associative::parse(entries)?;
        let raw = symbol(&(self.gensym)("seq"), span);
        let whole = symbol(&(self.gensym)("map"), span);
        self.pairs
            .extend([raw.clone(), value, whole.clone(), map_coercion(&raw, span)]);
        if let Some(name) = plan.whole {
            self.pairs.extend([name.clone(), whole.clone()]);
        }
        for entry in plan.entries {
            let mut read = vec![symbol("get", entry.key.span), whole.clone(), entry.key];
            read.extend(entry.default);
            let read = list(read, entry.target.span);
            self.bind(&entry.target, read)?;
        }
        Ok(())
    }

    /// Builds the remaining sequence after `skipped` items, or `nil` if empty.
    ///
    /// With nothing skipped, the value itself is re-consed so that a vector
    /// becomes a sequence, as `nthnext` would return on the JVM.
    fn remaining(&mut self, whole: &SForm, skipped: i64, span: Span) -> SForm {
        let empty = |of: &SForm| list(vec![symbol("empty?", span), of.clone()], span);
        let call = |name: &str, of: &SForm| list(vec![symbol(name, span), of.clone()], span);
        let nil = Spanned::new(Form::Nil, span);
        if skipped == 0 {
            let seq = list(
                vec![
                    symbol("cons", span),
                    call("first", whole),
                    call("rest", whole),
                ],
                span,
            );
            return list(vec![symbol("if", span), empty(whole), nil, seq], span);
        }
        let mut tail = whole.clone();
        for _ in 0..skipped {
            tail = call("rest", &tail);
        }
        let local = symbol(&(self.gensym)("seq"), span);
        self.pairs.extend([local.clone(), tail]);
        list(vec![symbol("if", span), empty(&local), nil, local], span)
    }

    /// Wraps the accumulated pairs and `body` in `(let* [pairs] body...)`.
    pub(super) fn into_let(self, bindings_span: Span, body: &[SForm], span: Span) -> SForm {
        let bindings = Spanned::new(Form::Vector(self.pairs), bindings_span);
        with_body(vec![symbol("let*", span), bindings], body, span)
    }
}

/// Splits a vector pattern into elements per `[binding* (& binding)? (:as name)?]`.
///
/// Errors point at the element that violates the grammar, or at the marker
/// when its operand is missing. Nested patterns are checked by the caller.
fn parse_vector(items: &[SForm]) -> Result<Vec<Element<'_>>, Diagnostic> {
    let mut elements = Vec::new();
    let mut phase = Phase::Positional;
    let mut iter = items.iter();
    while let Some(item) = iter.next() {
        if phase == Phase::AfterAs {
            return Err(malformed(
                item,
                "`:as` deve ser o último elemento do padrão",
            ));
        }
        if is_keyword(item, "as") {
            elements.push(Element::As(as_operand(item, iter.next())?));
            phase = Phase::AfterAs;
        } else if phase == Phase::AfterRest {
            return Err(malformed(item, "apenas `:as` pode seguir o binding de `&`"));
        } else if is_amp(item) {
            elements.push(Element::Rest(rest_operand(item, iter.next())?));
            phase = Phase::AfterRest;
        } else {
            elements.push(Element::Positional(item));
        }
    }
    Ok(elements)
}

/// Requires exactly one binding form after `&`.
pub(super) fn rest_operand<'f>(
    marker: &SForm,
    operand: Option<&'f SForm>,
) -> Result<&'f SForm, Diagnostic> {
    match operand {
        Some(form) if !is_amp(form) && !is_keyword(form, "as") => Ok(form),
        Some(form) => Err(malformed(
            form,
            "`&` deve ser seguido de exatamente um binding",
        )),
        None => Err(malformed(
            marker,
            "`&` deve ser seguido de exatamente um binding",
        )),
    }
}

/// Requires a simple symbol after `:as`.
fn as_operand<'f>(marker: &SForm, operand: Option<&'f SForm>) -> Result<&'f SForm, Diagnostic> {
    match operand {
        Some(form) if is_local_name(form) => Ok(form),
        Some(form) => Err(malformed(
            form,
            "`:as` deve ser seguido de um símbolo simples",
        )),
        None => Err(malformed(
            marker,
            "`:as` deve ser seguido de um símbolo simples",
        )),
    }
}

/// Whether `form` is a vector.
pub(super) fn is_vector(form: &SForm) -> bool {
    matches!(form.node.strip_meta(), Form::Vector(_))
}

/// Whether `form` is a symbol.
pub(super) fn is_symbol(form: &SForm) -> bool {
    matches!(form.node.strip_meta(), Form::Symbol(_))
}

/// A simple, unqualified symbol other than `&`, usable as a local name.
pub(super) fn is_local_name(form: &SForm) -> bool {
    matches!(form.node.strip_meta(), Form::Symbol(n) if n.ns.is_none() && n.name != "&")
}

/// Whether `form` is the `&` marker.
pub(super) fn is_amp(form: &SForm) -> bool {
    matches!(form.node.strip_meta(), Form::Symbol(n) if n.ns.is_none() && n.name == "&")
}

/// Whether `form` is the unqualified keyword `name`.
pub(super) fn is_keyword(form: &SForm, name: &str) -> bool {
    matches!(form.node.strip_meta(), Form::Keyword(n) if n.ns.is_none() && n.name == name)
}

/// The JVM coercion of a value bound to a map pattern (issue #275):
/// `(if (seq? v) (if (next v) (apply array-map v) (if (seq v) (first v) {})) v)`.
///
/// A seq of keyword arguments becomes a map (later keys win), a one-item seq
/// yields that item (a trailing map of options), an empty seq `{}`; other values
/// are used as they are.
fn map_coercion(raw: &SForm, span: Span) -> SForm {
    let call = |items: Vec<SForm>| list(items, span);
    let core = |name: &str| {
        Spanned::new(
            Form::Symbol(clojure_syntax::Name::qualified("clojure.core", name)),
            span,
        )
    };
    let single = call(vec![
        symbol("if", span),
        call(vec![core("seq"), raw.clone()]),
        call(vec![symbol("first", span), raw.clone()]),
        Spanned::new(Form::Map(Vec::new()), span),
    ]);
    let pairs = call(vec![core("apply"), core("array-map"), raw.clone()]);
    let seq_case = call(vec![
        symbol("if", span),
        call(vec![core("next"), raw.clone()]),
        pairs,
        single,
    ]);
    call(vec![
        symbol("if", span),
        call(vec![symbol("seq?", span), raw.clone()]),
        seq_case,
        raw.clone(),
    ])
}

/// E0110 `destructuring:` diagnostic at `at`.
pub(super) fn malformed(at: &SForm, detail: impl Display) -> Diagnostic {
    Diagnostic::error("E0110", format!("destructuring: {detail}")).with_span(at.span)
}

/// Unqualified symbol at `span`.
pub(super) fn symbol(name: &str, span: Span) -> SForm {
    Spanned::new(Form::sym(name), span)
}

/// List form at `span`.
pub(super) fn list(items: Vec<SForm>, span: Span) -> SForm {
    Spanned::new(Form::List(items), span)
}

/// List of `head` followed by `body`.
pub(super) fn with_body(mut head: Vec<SForm>, body: &[SForm], span: Span) -> SForm {
    head.extend(body.iter().cloned());
    list(head, span)
}

/// `(nth whole index nil)`: a positional read that is nil past the end.
fn nth(whole: &SForm, index: i64, span: Span) -> SForm {
    let items = vec![
        symbol("nth", span),
        whole.clone(),
        Spanned::new(Form::Int(index), span),
        Spanned::new(Form::Nil, span),
    ];
    list(items, span)
}
