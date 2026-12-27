//! Incremental reading of one source buffer, one top-level form at a time.
//!
//! [`FormReader`] owns the cursor that [`crate::read_all`],
//! [`crate::read_all_with_context`], and [`crate::read_source`] drive to the end
//! of input, so reading forms one by one yields exactly the forms, spans, and
//! first error of reading them all at once.
//!
//! The end-of-input contract separates three outcomes. `Ok(Some(form))` is a
//! form, including `nil`; `Ok(None)` is end of input reached through trivia
//! only, and repeats on every later call; an input that ends inside a form is
//! that form's error (E0004 for an open collection, E0033 for a prefix without
//! its form, E0007 for an open string). The reader never reads past the form it
//! returns: the cursor stops right after the form's last character, so trailing
//! trivia is consumed by the next call. Spans are byte ranges of the whole
//! buffer, so line and column stay continuous across reads through
//! [`clojure_span::line_col_of`].
//!
//! Reading stops at the first error: the reader keeps that diagnostic and
//! returns it again on every later call instead of resuming mid-form.

use crate::{source_context, DataReaders, Reader, ReaderContext, Resolver};
use clojure_diagnostics::Diagnostic;
use clojure_span::SourceId;
use clojure_syntax::SForm;
use std::collections::BTreeMap;

/// Reader of top-level forms from one UTF-8 source buffer.
///
/// # Examples
///
/// ```
/// use clojure_reader::FormReader;
/// use clojure_syntax::Form;
///
/// let mut reader = FormReader::new(0, "nil (inc 1)");
/// assert!(matches!(reader.read_one().unwrap().unwrap().node, Form::Nil));
/// assert_eq!(reader.offset(), 3);
/// assert!(reader.read_one().unwrap().is_some());
/// assert!(reader.read_one().unwrap().is_none());
/// ```
pub struct FormReader<'a> {
    reader: Reader<'a>,
    /// Namespace snapshots declared so far, present only in source mode.
    namespaces: Option<BTreeMap<String, Resolver>>,
    /// First error, returned again once reading has failed.
    failure: Option<Diagnostic>,
}

impl<'a> FormReader<'a> {
    /// Creates a structural reader over `text`, as [`crate::read_all`] reads it.
    ///
    /// `src` is copied into every span and must identify `text` in the caller's
    /// source map.
    pub fn new(src: SourceId, text: &'a str) -> Self {
        FormReader {
            reader: Reader::new(src, text),
            namespaces: None,
            failure: None,
        }
    }

    /// Creates a structural reader using EDN token and reader-macro rules.
    pub fn for_edn(src: SourceId, text: &'a str) -> Self {
        let mut form_reader = Self::new(src, text);
        form_reader.reader.edn = true;
        form_reader
    }

    /// Creates a reader with the fixed `context`, as
    /// [`crate::read_all_with_context`] reads; the snapshot is copied once.
    pub fn with_context(src: SourceId, text: &'a str, context: ReaderContext<'_>) -> Self {
        let mut form_reader = Self::new(src, text);
        if let ReaderContext::Resolved(resolver) = context {
            form_reader.reader.resolver = Some(resolver.clone());
        }
        form_reader
    }

    /// Creates a reader that applies static namespace declarations between
    /// forms, starting from `initial`, as [`crate::read_source`] reads.
    pub fn for_source(src: SourceId, text: &'a str, initial: &Resolver) -> Self {
        let mut form_reader = Self::with_context(src, text, ReaderContext::Resolved(initial));
        let current = initial.current_namespace().to_string();
        form_reader.namespaces = Some(BTreeMap::from([(current, initial.clone())]));
        form_reader
    }

    /// Resolves custom tagged literals through `readers` instead of rejecting
    /// them with E0034 (#753).
    pub fn with_data_readers(mut self, readers: &'a mut dyn DataReaders) -> Self {
        self.reader.data_readers = Some(readers);
        self
    }

    /// Reads the next top-level form, or `None` at end of input.
    ///
    /// # Errors
    ///
    /// Returns the first lexical, structural, or resolution error, including an
    /// input that ends inside a form; every later call returns it again.
    pub fn read_one(&mut self) -> Result<Option<SForm>, Diagnostic> {
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        let result = self.next_form();
        if let Err(error) = &result {
            self.failure = Some(error.clone());
        }
        result
    }

    /// Returns the byte offset of the cursor: just after the last form read,
    /// zero before the first read, and the source length at end of input.
    pub fn offset(&self) -> u32 {
        self.reader.offset()
    }

    /// Skips trivia and reads one form, updating the namespace snapshot after
    /// it in source mode.
    fn next_form(&mut self) -> Result<Option<SForm>, Diagnostic> {
        self.reader.skip_trivia()?;
        if self.reader.at_eof() && self.reader.pending.is_empty() {
            return Ok(None);
        }
        let form = self.reader.read_form()?;
        if let Some(namespaces) = &mut self.namespaces {
            // INVARIANT: source mode always starts with a resolver.
            let resolver = self.reader.resolver.as_ref().expect("source resolver");
            if let Some(next) = source_context::after_form(&form, resolver, namespaces) {
                self.reader.resolver = Some(next);
            }
        }
        Ok(Some(form))
    }
}

#[cfg(test)]
#[path = "../tests/unit/form_reader/mod.rs"]
mod tests;
