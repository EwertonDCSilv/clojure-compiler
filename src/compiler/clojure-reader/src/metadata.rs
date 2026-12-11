//! Reads reader metadata `^meta form` and its legacy spelling `#^meta form`.
//!
//! As in Clojure 1.12.5 `LispReader.MetaReader`, the descriptor after `^` is
//! normalized to a map before it is attached: a keyword `:k` becomes
//! `{:k true}`, a symbol or string becomes `{:tag descriptor}`, a vector
//! becomes `{:param-tags descriptor}`, and a map is used as is. Any other
//! descriptor is E0027 over the descriptor, reported before the target is
//! read.
//!
//! The target must accept metadata: a symbol, list, vector, map, or set,
//! including forms that read as lists such as `'x` or `#(...)`. Any other
//! target is E0027 over `^` through the target. Chained metadata
//! (`^:a ^:b x`) merges into one [`Form::Meta`] wrapper around the
//! unannotated target: the inner entries come first and each outer entry
//! replaces an equal key in place or is appended, as `RT.assoc` does. Tags are
//! kept as written; resolving them belongs to later stages, as on the JVM.
//! Positional `:line`/`:column` metadata on lists is not added here (#80).

use crate::Reader;
use clojure_diagnostics::Diagnostic;
use clojure_span::{Span, Spanned};
use clojure_syntax::{Form, SForm};

/// Key/value entries of a normalized metadata map, in insertion order.
pub(crate) type MetadataPairs = Vec<(SForm, SForm)>;

/// Normalizes the descriptor `meta` of `^meta` into map entries, or `None`
/// when Clojure rejects the descriptor kind.
///
/// Metadata attached to the descriptor itself is ignored, as on the JVM.
pub(crate) fn metadata_entries(meta: &SForm) -> Option<MetadataPairs> {
    let at_descriptor = |node| Spanned::new(node, Span::point(meta.span.source, meta.span.start));
    let descriptor = meta.node.strip_meta();
    let entry = |key| {
        (
            at_descriptor(Form::kw(key)),
            Spanned::new(descriptor.clone(), meta.span),
        )
    };
    match descriptor {
        Form::Map(pairs) => Some(pairs.clone()),
        Form::Keyword(_) => Some(vec![(
            Spanned::new(descriptor.clone(), meta.span),
            at_descriptor(Form::Bool(true)),
        )]),
        Form::Symbol(_) | Form::Str(_) => Some(vec![entry("tag")]),
        Form::Vector(_) => Some(vec![entry("param-tags")]),
        _ => None,
    }
}

/// Whether the form `target` can carry metadata, like a Clojure `IMeta`
/// value read from source.
pub(crate) fn accepts_metadata(target: &Form) -> bool {
    matches!(
        target,
        Form::Symbol(_) | Form::List(_) | Form::Vector(_) | Form::Map(_) | Form::Set(_)
    )
}

/// Adds the `outer` entries to `inner`: an equal key is replaced in place and
/// a new key is appended, so outer metadata wins.
pub(crate) fn merge_metadata(mut inner: MetadataPairs, outer: MetadataPairs) -> MetadataPairs {
    for (key, value) in outer {
        match inner
            .iter()
            .position(|(existing, _)| existing.node == key.node)
        {
            Some(index) => inner[index] = (key, value),
            None => inner.push((key, value)),
        }
    }
    inner
}

/// Splits `target` into the unannotated form and the entries already attached
/// to it by an inner `^`.
fn split_metadata(target: SForm) -> (SForm, MetadataPairs) {
    match target.node {
        Form::Meta { meta, form } => {
            // INVARIANT: the reader only builds `Meta` with valid descriptors.
            let pairs = metadata_entries(&meta).unwrap_or_default();
            (*form, pairs)
        }
        _ => (target, Vec::new()),
    }
}

/// Span of the metadata map built from the descriptor at `descriptor` and the
/// `inherited` entries of metadata read on the target before it.
///
/// INVARIANT: the map runs from the descriptor's first character to the last
/// character of the last descriptor it merges, so it never covers the trivia
/// before the target and always contains the spans of its entries.
fn metadata_span(descriptor: Span, inherited: &MetadataPairs) -> Span {
    let end = inherited
        .iter()
        .flat_map(|(key, value)| [key.span.end, value.span.end])
        .fold(descriptor.end, u32::max);
    Span::new(descriptor.source, descriptor.start, end)
}

impl Reader<'_> {
    /// Reads `^meta form`, spelled `syntax`, which starts at `start`, and
    /// attaches the normalized metadata to `form`.
    ///
    /// # Errors
    ///
    /// E0033 when the source ends before the descriptor or the target, E0027
    /// for an invalid descriptor or a target that cannot carry metadata, and
    /// otherwise any error of the two forms.
    pub(super) fn read_meta(&mut self, start: u32, syntax: &str) -> Result<SForm, Diagnostic> {
        self.bump(); // Consume '^'.
        let meta = self.read_required_form(syntax, start)?;
        let Some(entries) = metadata_entries(&meta) else {
            return Err(self.err(
                "E0027",
                "metadata deve ser símbolo, keyword, string, map ou vetor",
                meta.span,
            ));
        };
        let (target, inherited) = split_metadata(self.read_required_form(syntax, start)?);
        let span = self.span_from(start);
        if !accepts_metadata(&target.node) {
            return Err(self
                .err(
                    "E0027",
                    "metadata só pode ser aplicada a símbolos e coleções",
                    span,
                )
                .with_help(
                    "números, strings, keywords, caracteres, nil e regex não aceitam metadata",
                ));
        }
        let map_span = metadata_span(meta.span, &inherited);
        let map = Spanned::new(Form::Map(merge_metadata(inherited, entries)), map_span);
        Ok(Spanned::new(
            Form::Meta {
                meta: Box::new(map),
                form: Box::new(target),
            },
            span,
        ))
    }
}

#[cfg(test)]
#[path = "../tests/unit/metadata/mod.rs"]
mod tests;
