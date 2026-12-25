//! Caller-supplied data readers for custom tagged literals (#753).
//!
//! The reader itself only parses `#tag value`; what a custom tag means is up to
//! the caller, as Clojure 1.12.5 looks the tag up in `*data-readers*`. A
//! [`DataReaders`] implementation receives the tag symbol, the value already
//! read (innermost literals first) and the span of the whole literal, and
//! returns the form that replaces the literal. The reader then applies
//! `quote`, syntax quote and the enclosing collection to that form, as the JVM
//! reader calls a data reader before the enclosing reader macro sees its
//! result. A tag the implementation does not know stays E0034.
//!
//! Data readers are consulted only for custom tags: record constructors,
//! `#uuid` and `#inst` keep their built-in readers, and an unselected
//! reader-conditional branch never calls them. Data readers that read every
//! tag ([`DataReaders::reads_every_tag`]) also receive those, as
//! `clojure.edn` passes every tag to its `:readers` (#1358).

use clojure_diagnostics::Diagnostic;
use clojure_span::Span;
use clojure_syntax::{Name, SForm};

/// Resolver of custom reader tags to the forms that replace them.
pub trait DataReaders {
    /// Returns the form that replaces the literal `#tag value` spanning `span`,
    /// `None` when `tag` has no data reader (the reader then reports E0034), or
    /// the data reader's own diagnostic when it fails.
    fn read_tag(
        &mut self,
        tag: &Name,
        value: SForm,
        span: Span,
    ) -> Option<Result<SForm, Diagnostic>>;

    /// Whether every tag, `#inst`, `#uuid` and record constructors
    /// included, goes to [`Self::read_tag`], as in EDN; false by default.
    fn reads_every_tag(&self) -> bool {
        false
    }
}

#[cfg(test)]
#[path = "../tests/unit/data_readers/mod.rs"]
mod tests;
