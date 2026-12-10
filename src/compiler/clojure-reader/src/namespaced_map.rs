//! Namespaced map literals `#:ns{...}`, `#::{...}` and `#::alias{...}`, read as
//! Clojure 1.12.5 `LispReader$NamespaceMapReader` does.
//!
//! After `#:` the reader reads one complete form, which must be a symbol
//! without a namespace; its metadata is ignored. After `#::` it uses the
//! current namespace when whitespace or `{` follows, and otherwise reads a
//! symbol that must be a static alias. Only whitespace and commas may separate
//! the namespace from `{`; a comment may not.
//!
//! Each key that is a simple keyword or symbol receives the namespace, a key
//! qualified by `_` loses its namespace, and every other key and every value is
//! kept as read, so nested maps keep their own context. A symbol key that
//! changes loses its metadata, as `Symbol.intern` does on the JVM. The result
//! is an ordinary [`Form::Map`] spanning the whole literal, whose duplicate keys
//! are checked after qualification.
//!
//! Errors: E0039 when the namespace is missing or is not a simple symbol, E0040
//! when no `{` follows it, E0023 or E0024 for auto-resolution without a reader
//! context or with an unknown alias, E0033 at end of file, and the ordinary map
//! diagnostics (E0004, E0005, E0006, E0031).

use crate::trivia::is_separator;
use crate::{Reader, ReaderContext};
use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, Name, SForm};

impl Reader<'_> {
    /// Reads a namespaced map whose `#` starts at `start`; `:` is next.
    pub(super) fn read_namespaced_map(&mut self, start: u32) -> Result<SForm, Diagnostic> {
        self.bump(); // Consume ':'.
        let auto = self.peek() == Some(':');
        if auto {
            self.bump();
        }
        let namespace = self.map_namespace(start, auto)?;
        self.skip_separators();
        if self.peek() != Some('{') {
            return Err(self.missing_map(start));
        }
        let (items, span) = self.read_coll(start, '{', '}')?;
        self.map_from_items(qualify_keys(items, &namespace), span)
    }

    /// Reads the namespace that follows `#:` or `#::`.
    ///
    /// With `auto`, whitespace or `{` selects the current namespace and a
    /// symbol names an alias; without it, whitespace or `{` is E0039.
    fn map_namespace(&mut self, start: u32, auto: bool) -> Result<String, Diagnostic> {
        let prefix = self.span_from(start);
        let separated = self.peek().is_some_and(is_separator);
        if separated && auto {
            self.skip_separators();
        }
        if separated && (!auto || self.peek() != Some('{')) {
            return Err(self.missing_namespace(prefix));
        }
        if self.peek() == Some('{') {
            if !auto {
                return Err(self.missing_namespace(prefix));
            }
            return self.resolve_map_namespace(None, prefix);
        }
        let syntax = if auto { "#::" } else { "#:" };
        let form = self.read_required_form(syntax, start)?;
        let span = Span::new(self.src, start, form.span.end);
        let name = match form.node.strip_meta() {
            Form::Symbol(name) if name.ns.is_none() => name.name.clone(),
            other => return Err(self.invalid_namespace(other, span)),
        };
        if auto {
            return self.resolve_map_namespace(Some(&name), span);
        }
        Ok(name)
    }

    /// Resolves the current namespace (`None`) or a static alias for `#::`.
    fn resolve_map_namespace(&self, alias: Option<&str>, span: Span) -> Result<String, Diagnostic> {
        let context = self
            .resolver
            .as_ref()
            .map_or(ReaderContext::Structural, ReaderContext::Resolved);
        context.resolve_namespace(alias, span).map(str::to_owned)
    }

    /// Consumes whitespace and commas, but not comments.
    fn skip_separators(&mut self) {
        while self.peek().is_some_and(is_separator) {
            self.bump();
        }
    }

    /// Builds E0039 for a `#:` or `#::` prefix, spanning `prefix`, without a namespace.
    fn missing_namespace(&self, prefix: Span) -> Diagnostic {
        self.err("E0039", "mapa com namespace exige um namespace", prefix)
            .with_help("escreva o namespace logo após `#:`, como em `#:pessoa{:nome \"Ana\"}`")
    }

    /// Builds E0039 for the form `namespace`, which is not a simple symbol.
    fn invalid_namespace(&self, namespace: &Form, span: Span) -> Diagnostic {
        self.err(
            "E0039",
            format!("namespace inválido `{namespace}` em mapa com namespace"),
            span,
        )
        .with_help("o namespace deve ser um símbolo sem namespace")
    }

    /// Builds E0040 when no `{` follows the namespace of the literal at `start`.
    fn missing_map(&self, start: u32) -> Diagnostic {
        self.err(
            "E0040",
            "mapa com namespace exige `{` depois do namespace",
            self.span_from(start),
        )
        .with_help("só espaços e vírgulas podem separar o namespace do mapa")
    }
}

/// Qualifies the keys, the forms at even positions, of a map's `items`.
fn qualify_keys(items: Vec<SForm>, namespace: &str) -> Vec<SForm> {
    items
        .into_iter()
        .enumerate()
        .map(|(index, item)| {
            if index.is_multiple_of(2) {
                qualify_key(item, namespace)
            } else {
                item
            }
        })
        .collect()
}

/// Gives a simple keyword or symbol `key` the `namespace`, and strips `_/`.
fn qualify_key(key: SForm, namespace: &str) -> SForm {
    let node = match key.node.strip_meta() {
        Form::Keyword(name) => qualified(name, namespace).map(Form::Keyword),
        Form::Symbol(name) => qualified(name, namespace).map(Form::Symbol),
        _ => None,
    };
    match node {
        Some(node) => Spanned::new(node, key.span),
        None => key,
    }
}

/// The new name of a key named `name`, or `None` when it keeps its namespace.
fn qualified(name: &Name, namespace: &str) -> Option<Name> {
    match name.ns.as_deref() {
        None => Some(Name::qualified(namespace, &name.name)),
        Some("_") => Some(Name::simple(name.name.as_str())),
        Some(_) => None,
    }
}

#[cfg(test)]
#[path = "../tests/unit/namespaced_map/mod.rs"]
mod tests;
