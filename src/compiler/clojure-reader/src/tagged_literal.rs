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
//! component (`#my.Type [1]`, `#a/b.c 1`) is a record constructor, lowered by
//! [`crate::record_literal`] (#23); `#uuid` is a UUID, lowered by
//! [`crate::uuid_literal`] (#91), and `#inst` an instant, lowered by
//! [`crate::inst_literal`] (#90). Any other tag is passed to the caller's
//! [`crate::DataReaders`] (#753), as is every tag when they read every tag
//! (#1358); without one, or for a tag it does not know, it is E0034 over the
//! complete `#tag`, never a fragment of it.
//!
//! `#:` is never a tag: it starts a namespaced map (#20).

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
    /// `uuid`, which `clojure.core/default-data-readers` provides.
    Uuid,
    /// `inst`, the other default data reader.
    Inst,
    /// Any other tag, resolved through `*data-readers*` on the JVM.
    Custom,
}

/// Classifies `tag` as `CtorReader` does: only the name component is checked
/// for a dot, so `#a.b/c` is a custom tag and `#a/b.c` a record.
pub(crate) fn tag_kind(tag: &Name) -> TagKind {
    if tag.name.contains('.') {
        TagKind::Record
    } else if tag.ns.is_some() {
        TagKind::Custom
    } else if tag.name == "uuid" {
        TagKind::Uuid
    } else if tag.name == "inst" {
        TagKind::Inst
    } else {
        TagKind::Custom
    }
}

impl Reader<'_> {
    /// Reads the tag and value of `#tag value`, which starts at `start`, and
    /// lowers a record constructor, a UUID or an instant, or rejects any other
    /// tag.
    ///
    /// The caller has consumed `#` and peeked a character that is not another
    /// dispatch macro.
    ///
    /// # Errors
    ///
    /// E0014 for a tag that is not a symbol, E0033 when the source ends before
    /// the value, any error of the value itself, the errors of
    /// [`Reader::record_literal`] for a record constructor, those of
    /// [`Reader::uuid_literal`] for `#uuid`, those of [`Reader::inst_literal`]
    /// for `#inst`, and E0034 for any other tag.
    pub(super) fn read_tagged(&mut self, start: u32) -> Result<SForm, Diagnostic> {
        let tag = self.read_required_form("#", start)?;
        let Form::Symbol(name) = tag.node else {
            return Err(self.non_symbol_tag(&tag.node, self.span_from(start)));
        };
        let tag_span = Span::new(self.src, start, tag.span.end);
        let syntax = format!("#{name}");
        let value = self.read_required_form(&syntax, start)?;
        if self.suppressed > 0 {
            // An unselected reader-conditional branch keeps the value, as the
            // JVM keeps a `TaggedLiteral` while `*suppress-read*` is bound.
            return Ok(value);
        }
        if self
            .data_readers
            .as_deref()
            .is_some_and(|readers| readers.reads_every_tag())
        {
            return self.custom_tag(&name, value, tag_span, &syntax);
        }
        match tag_kind(&name) {
            TagKind::Record => self.record_literal(&name, value, tag_span),
            TagKind::Uuid => self.uuid_literal(value, tag_span),
            TagKind::Inst => self.inst_literal(value, tag_span),
            TagKind::Custom => self.custom_tag(&name, value, tag_span, &syntax),
        }
    }

    /// Replaces the custom literal `#tag value` with the caller's data reader
    /// result (#753); its span runs from the `#` of `tag_span` to the end of
    /// `value`.
    ///
    /// # Errors
    ///
    /// The data reader's own diagnostic, or E0034 over `tag_span` when no data
    /// reader knows `tag`.
    fn custom_tag(
        &mut self,
        tag: &Name,
        value: SForm,
        tag_span: Span,
        syntax: &str,
    ) -> Result<SForm, Diagnostic> {
        let span = Span::new(self.src, tag_span.start, value.span.end);
        let handled = match self.data_readers.as_mut() {
            Some(readers) => readers.read_tag(tag, value, span),
            None => None,
        };
        handled.unwrap_or_else(|| Err(self.unsupported_tag(syntax, tag_span)))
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

    /// Builds E0034 for a custom tag without a reader function, quoted as
    /// `syntax`, whose complete `#tag` spans `tag_span`.
    fn unsupported_tag(&self, syntax: &str, tag_span: Span) -> Diagnostic {
        self.err(
            "E0034",
            format!("nenhuma função de leitura para a tag `{syntax}`"),
            tag_span,
        )
        .with_help("tagged literals customizados ainda não são suportados")
    }
}

#[cfg(test)]
#[path = "../tests/unit/tagged_literal/mod.rs"]
mod tests;
