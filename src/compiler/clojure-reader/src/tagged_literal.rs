//! Reads `#tag value`, the dispatch Clojure 1.12.5 `LispReader.CtorReader`
//! handles when no other dispatch macro matches the character after `#`.
//!
//! As on the JVM, the reader reads the tag form, rejects a tag that is not a
//! symbol before reading anything else (E0014), and then reads the value
//! form. Trivia may precede both forms; an error inside the value, such as a
//! nested `#other` tag, is reported first. A source that ends before the
//! value is E0033 over `#tag`.
//!
//! The tag decides what the JVM would do with the value. A dot in the name
//! component (`#my.Type [1]`, `#a/b.c 1`) is a record constructor, E0035.
//! Any other tag, including the default `#inst` and `#uuid`, needs a reader
//! function this compiler does not provide yet, E0034. Both diagnostics span
//! the complete `#tag`, never a fragment of it. Tagged literals (#21, #22)
//! and record constructors (#23) are **Planned**; see
//! `specs/conformance/clojure-1.12.5-reader.toml`.
//!
//! `#:` is never a tag: it starts a namespaced map, which is **Planned** (#20)
//! and rejected with E0014 over `#:`.

use crate::Reader;
use clojure_diagnostics::Diagnostic;
use clojure_span::Span;
use clojure_syntax::{Form, Name, SForm};

/// What Clojure 1.12.5 does with a symbolic reader tag, decided from its
/// spelling alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TagKind {
    /// A dot in the name component: a record or type constructor.
    Record,
    /// `inst` or `uuid`, which `clojure.core/default-data-readers` provides.
    DefaultReader,
    /// Any other tag, resolved through `*data-readers*` on the JVM.
    Custom,
}

/// Classifies `tag` as `CtorReader` does: only the name component is checked
/// for a dot, so `#a.b/c` is a custom tag and `#a/b.c` a record.
pub(crate) fn tag_kind(tag: &Name) -> TagKind {
    if tag.name.contains('.') {
        TagKind::Record
    } else if tag.ns.is_none() && matches!(tag.name.as_str(), "inst" | "uuid") {
        TagKind::DefaultReader
    } else {
        TagKind::Custom
    }
}

impl Reader<'_> {
    /// Reads the tag and value of `#tag value`, which starts at `start`, and
    /// rejects the literal.
    ///
    /// The caller has consumed `#` and peeked a character that is not another
    /// dispatch macro.
    ///
    /// # Errors
    ///
    /// Always fails: E0014 for a tag that is not a symbol, E0033 when the
    /// source ends before the value, any error of the value itself, and
    /// otherwise E0035 for a record constructor or E0034 for another tag.
    pub(super) fn read_tagged(&mut self, start: u32) -> Result<SForm, Diagnostic> {
        let tag = self.read_required_form("#", start)?;
        let Form::Symbol(name) = tag.node else {
            return Err(self.non_symbol_tag(&tag.node, self.span_from(start)));
        };
        let tag_span = Span::new(self.src, start, tag.span.end);
        let syntax = format!("#{name}");
        self.read_required_form(&syntax, start)?;
        Err(self.unsupported_tag(&name, &syntax, tag_span))
    }

    /// Rejects the namespaced-map prefix `#:` with E0014; namespaced maps are
    /// **Planned** (#20).
    pub(super) fn namespaced_map(&mut self, start: u32) -> Diagnostic {
        self.bump(); // Consume ':'.
        self.err(
            "E0014",
            "mapa com namespace `#:` ainda não é suportado",
            self.span_from(start),
        )
    }

    /// Builds E0014 for the non-symbolic tag `tag` of `#tag` at `span`.
    fn non_symbol_tag(&self, tag: &Form, span: Span) -> Diagnostic {
        self.err(
            "E0014",
            format!("tag de leitor deve ser um símbolo, encontrado `{tag}`"),
            span,
        )
        .with_help("um tagged literal tem a forma `#tag valor`, com um símbolo como tag")
    }

    /// Builds E0034 or E0035 for the tag `name`, quoted as `syntax`, whose
    /// complete `#tag` spans `tag_span`.
    fn unsupported_tag(&self, name: &Name, syntax: &str, tag_span: Span) -> Diagnostic {
        match tag_kind(name) {
            TagKind::Record => self
                .err(
                    "E0035",
                    format!("construtor de record `{syntax}` não é suportado"),
                    tag_span,
                )
                .with_help("chame a função construtora do record em vez da sintaxe de leitura"),
            TagKind::DefaultReader => self
                .err(
                    "E0034",
                    format!("nenhuma função de leitura para a tag `{syntax}`"),
                    tag_span,
                )
                .with_help("`#inst` e `#uuid` ainda não são suportados pelo compilador nativo"),
            TagKind::Custom => self
                .err(
                    "E0034",
                    format!("nenhuma função de leitura para a tag `{syntax}`"),
                    tag_span,
                )
                .with_help("tagged literals customizados ainda não são suportados"),
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/tagged_literal/mod.rs"]
mod tests;
