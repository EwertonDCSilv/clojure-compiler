//! Record constructor literals `#pkg.Rec[...]` and `#pkg.Rec{...}`.
//!
//! Clojure 1.12.5 `LispReader.CtorReader` builds the record at read time: a
//! vector body calls the positional constructor and a map body calls the static
//! `create`, with the body's forms as data, never evaluated. Native records are
//! not JVM classes, so this reader lowers the literal to a call of the factory
//! the record defines in its namespace, with every argument quoted:
//!
//! - `#my_app.rec.Point[1 x]` reads as `(my-app.rec/->Point (quote 1) (quote x))`;
//! - `#my_app.rec.Point{:x 1}` reads as `(my-app.rec/map->Point (quote {:x 1}))`.
//!
//! The namespace is the class package with every `_` read back as `-`, the
//! inverse of the munging `defrecord` applies to a namespace name. The analyzer
//! resolves the factory, so an unknown record is its unresolved-function error
//! and a positional arity mismatch its arity error. A `deftype` constructor uses
//! the same `->Type` factory and fails the same way until native types exist.
//!
//! INVARIANT: the lowering is a call, so it only builds a record where the
//! literal is evaluated; a quoted or syntax-quoted `#pkg.Rec[...]` stays the
//! call form instead of a record, unlike the JVM.

use crate::Reader;
use clojure_diagnostics::Diagnostic;
use clojure_span::Span;
use clojure_syntax::{Form, Name, SForm};

/// Body shape of a record constructor literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Body {
    /// `#pkg.Rec[args]`, the positional constructor.
    Positional,
    /// `#pkg.Rec{map}`, the map factory.
    Keyed,
}

/// Returns the factory that builds a record of class `class` from a `body`
/// literal, or `None` when `class` has no package or no simple name.
pub(crate) fn factory_name(class: &str, body: Body) -> Option<Name> {
    let (package, simple) = class.rsplit_once('.')?;
    if package.is_empty() || simple.is_empty() || package.split('.').any(str::is_empty) {
        return None;
    }
    let prefix = match body {
        Body::Positional => "->",
        Body::Keyed => "map->",
    };
    Some(Name::qualified(
        package.replace('_', "-"),
        format!("{prefix}{simple}"),
    ))
}

/// Wraps `form` as `(quote form)` over the form's own span, with the synthetic
/// `quote` empty at its start.
fn quoted(form: SForm) -> SForm {
    let span = form.span;
    let quote = SForm::new(Form::sym("quote"), Span::point(span.source, span.start));
    SForm::new(Form::List(vec![quote, form]), span)
}

impl Reader<'_> {
    /// Lowers the constructor literal `#name value`, whose tag spans `tag_span`,
    /// to the record factory call described in the module documentation.
    ///
    /// # Errors
    ///
    /// E0035 over the tag when `name` is namespace-qualified or lacks a package
    /// or simple name; E0043 over the tag for a body that is neither a vector nor
    /// a map, or over the first map key that is not a keyword.
    pub(crate) fn record_literal(
        &self,
        name: &Name,
        value: SForm,
        tag_span: Span,
    ) -> Result<SForm, Diagnostic> {
        let class = name.ns.is_none().then_some(name.name.as_str());
        let Some(class) = class.filter(|c| factory_name(c, Body::Positional).is_some()) else {
            return Err(self.invalid_record_class(name, tag_span));
        };
        let body = self.record_body(name, &value, tag_span)?;
        // INVARIANT: `class` was validated by `factory_name` above.
        let factory = factory_name(class, body).expect("validated record class");
        let span = Span::new(self.src, tag_span.start, value.span.end);
        let mut call = vec![SForm::new(Form::Symbol(factory), tag_span)];
        match (body, value.node) {
            (Body::Positional, Form::Vector(items)) => call.extend(items.into_iter().map(quoted)),
            (_, node) => call.push(quoted(SForm::new(node, value.span))),
        }
        Ok(SForm::new(Form::List(call), span))
    }

    /// Classifies `value` as a constructor body for the tag `name`.
    fn record_body(&self, name: &Name, value: &SForm, tag_span: Span) -> Result<Body, Diagnostic> {
        match &value.node {
            Form::Vector(_) => Ok(Body::Positional),
            Form::Map(pairs) => match pairs
                .iter()
                .find(|(key, _)| !matches!(key.node, Form::Keyword(_)))
            {
                Some((key, _)) => Err(self.err(
                    "E0043",
                    format!(
                        "chave de construtor de record deve ser keyword, encontrado `{}`",
                        key.node
                    ),
                    key.span,
                )),
                None => Ok(Body::Keyed),
            },
            _ => Err(self
                .err(
                    "E0043",
                    format!("construtor de record `#{name}` exige um vetor ou um mapa"),
                    tag_span,
                )
                .with_help("use `#pkg.Rec[campos...]` ou `#pkg.Rec{:campo valor}`")),
        }
    }

    /// Builds E0035 for a constructor tag that names no record class.
    fn invalid_record_class(&self, name: &Name, tag_span: Span) -> Diagnostic {
        self.err(
            "E0035",
            format!("`#{name}` não nomeia uma classe de record"),
            tag_span,
        )
        .with_help("escreva o nome completo da classe, como `#meu_app.ns.Registro[...]`")
    }
}

#[cfg(test)]
#[path = "../tests/unit/record_literal/mod.rs"]
mod tests;
