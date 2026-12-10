//! Source locations shared by the compiler frontend.
//!
//! [`Span`] and [`Spanned`] preserve half-open UTF-8 byte ranges as source text
//! moves from the reader into syntax and diagnostics. [`SourceMap`] owns the
//! corresponding source buffers and converts byte offsets to one-based
//! character columns for human-readable diagnostics. This crate has no
//! dependency on Clojure syntax and is the lowest layer of the frontend.

use std::fmt;

/// Numeric handle for a source registered in a [`SourceMap`].
///
/// Handles are local to the map that allocated them and are assigned in
/// insertion order.
pub type SourceId = u32;

/// Half-open UTF-8 byte range `[start, end)` within one source.
///
/// Offsets are bytes, not Unicode scalar values or display columns. Consumers
/// that slice source text must keep them on UTF-8 boundaries.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Span {
    /// Source containing this range.
    pub source: SourceId,
    /// Inclusive start byte offset.
    pub start: u32,
    /// Exclusive end byte offset.
    pub end: u32,
}

impl Span {
    /// Creates a source range.
    ///
    /// # Panics
    ///
    /// Debug builds panic when `start > end`.
    ///
    /// # Examples
    ///
    /// ```
    /// use clojure_span::Span;
    ///
    /// let span = Span::new(0, 4, 7);
    /// assert_eq!(span.len(), 3);
    /// ```
    pub fn new(source: SourceId, start: u32, end: u32) -> Self {
        debug_assert!(start <= end);
        Span { source, start, end }
    }

    /// Creates an empty range at `at`.
    ///
    /// Point spans represent synthetic nodes and end-of-file diagnostics.
    pub fn point(source: SourceId, at: u32) -> Self {
        Span {
            source,
            start: at,
            end: at,
        }
    }

    /// Returns the smallest range covering `self` and `other`.
    ///
    /// INVARIANT: callers provide spans from the same source. The method does
    /// not check source IDs; mixing them produces a meaningless range.
    pub fn to(self, other: Span) -> Span {
        Span {
            source: self.source,
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }

    /// Returns the range length in bytes.
    pub fn len(self) -> u32 {
        self.end - self.start
    }

    /// Returns whether the range contains no bytes.
    pub fn is_empty(self) -> bool {
        self.start == self.end
    }
}

impl fmt::Debug for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}..{}", self.source, self.start, self.end)
    }
}

/// Value annotated with the source range that produced it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Spanned<T> {
    /// Parsed or analyzed value.
    pub node: T,
    /// Source range associated with `node`.
    pub span: Span,
}

impl<T> Spanned<T> {
    /// Associates `node` with `span`.
    pub fn new(node: T, span: Span) -> Self {
        Spanned { node, span }
    }

    /// Transforms the node while preserving its source range.
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Spanned<U> {
        Spanned {
            node: f(self.node),
            span: self.span,
        }
    }

    /// Borrows the node while copying its source range.
    pub fn as_ref(&self) -> Spanned<&T> {
        Spanned {
            node: &self.node,
            span: self.span,
        }
    }
}

impl<T: fmt::Debug> fmt::Debug for Spanned<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Keep syntax dumps readable; callers can inspect `.span` explicitly.
        fmt::Debug::fmt(&self.node, f)
    }
}

/// One-based line and character-column location.
///
/// Columns count Unicode scalar values from the start of the line, rather than
/// UTF-8 bytes or terminal display cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineCol {
    /// One-based line number.
    pub line: u32,
    /// One-based Unicode scalar-value column.
    pub col: u32,
}

/// Registered source buffer and its precomputed line index.
struct Source {
    name: String,
    text: String,
    /// Byte offset of every line start; the first entry is always zero.
    line_starts: Vec<u32>,
}

/// Builds a byte-offset index in one linear pass over the source.
///
/// LF, CR, and CRLF each end one line, as in Clojure's
/// `LineNumberingPushbackReader`; the CR of a CRLF pair starts no line.
fn compute_line_starts(text: &str) -> Vec<u32> {
    let bytes = text.as_bytes();
    let mut starts = vec![0u32];
    for (i, &b) in bytes.iter().enumerate() {
        let ends_line = b == b'\n' || (b == b'\r' && bytes.get(i + 1) != Some(&b'\n'));
        if ends_line {
            starts.push((i + 1) as u32);
        }
    }
    starts
}

/// Resolves `offset` to a one-based line and character column in `starts`.
///
/// INVARIANT: `starts` is sorted and begins with zero, so the insertion point
/// is never zero for an in-range offset.
fn locate(text: &str, starts: &[u32], offset: u32) -> LineCol {
    let line_idx = match starts.binary_search(&offset) {
        Ok(i) => i,
        Err(i) => i - 1,
    };
    let line_start = starts[line_idx];
    let col = text[line_start as usize..offset as usize].chars().count() as u32 + 1;
    LineCol {
        line: line_idx as u32 + 1,
        col,
    }
}

/// Resolves a byte `offset` of `text` to a one-based line and column without
/// registering the text in a [`SourceMap`].
///
/// Lines end at LF, CR, or CRLF, as in [`SourceMap::line_col`]. Offsets past
/// the end clamp to the end of `text`; an offset inside a UTF-8 sequence
/// counts up to the previous character boundary.
///
/// # Examples
///
/// ```
/// use clojure_span::{line_col_of, LineCol};
///
/// assert_eq!(line_col_of("a\rbc", 3), LineCol { line: 2, col: 2 });
/// ```
pub fn line_col_of(text: &str, offset: u32) -> LineCol {
    let mut end = (offset as usize).min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    locate(text, &compute_line_starts(text), end as u32)
}

/// Owns compiler source buffers and resolves their byte locations.
///
/// Sources remain stable after insertion, so every [`SourceId`] and [`Span`]
/// stays valid for the lifetime of the map. Line lookup uses a binary search in
/// the precomputed line-start table.
#[derive(Default)]
pub struct SourceMap {
    sources: Vec<Source>,
}

impl SourceMap {
    /// Creates an empty source registry.
    pub fn new() -> Self {
        SourceMap {
            sources: Vec::new(),
        }
    }

    /// Registers source text and returns its stable identifier.
    ///
    /// # Panics
    ///
    /// Panics if more than `u32::MAX` sources are registered.
    ///
    /// # Examples
    ///
    /// ```
    /// use clojure_span::{SourceMap, Span};
    ///
    /// let mut sources = SourceMap::new();
    /// let id = sources.add("example.clj", "(println :ok)");
    /// assert_eq!(sources.snippet(Span::new(id, 1, 8)), "println");
    /// ```
    pub fn add(&mut self, name: impl Into<String>, text: impl Into<String>) -> SourceId {
        let text = text.into();
        let line_starts = compute_line_starts(&text);
        let id = self.sources.len() as SourceId;
        self.sources.push(Source {
            name: name.into(),
            text,
            line_starts,
        });
        id
    }

    /// Returns the registered display name.
    ///
    /// # Panics
    ///
    /// Panics if `id` does not belong to this map.
    pub fn name(&self, id: SourceId) -> &str {
        &self.sources[id as usize].name
    }

    /// Returns the complete registered UTF-8 source text.
    ///
    /// # Panics
    ///
    /// Panics if `id` does not belong to this map.
    pub fn text(&self, id: SourceId) -> &str {
        &self.sources[id as usize].text
    }

    /// Returns the source slice covered by `span`.
    ///
    /// # Panics
    ///
    /// Panics if the source ID is invalid, either offset is out of bounds, or an
    /// offset is not on a UTF-8 boundary.
    pub fn snippet(&self, span: Span) -> &str {
        let s = &self.sources[span.source as usize];
        &s.text[span.start as usize..span.end as usize]
    }

    /// Resolves a byte offset to a one-based line and character column.
    ///
    /// LF, CR, and CRLF each end one line. The lookup is `O(log L + C)`, where `L` is the number of lines and `C`
    /// is the number of Unicode scalar values from the line start to `offset`.
    ///
    /// # Panics
    ///
    /// Panics if the source ID is invalid, `offset` is outside the source, or it
    /// is not on a UTF-8 boundary.
    pub fn line_col(&self, source: SourceId, offset: u32) -> LineCol {
        let s = &self.sources[source as usize];
        locate(&s.text, &s.line_starts, offset)
    }

    /// Returns the complete line containing `offset`, without its LF, CR, or
    /// CRLF terminator.
    ///
    /// # Panics
    ///
    /// Panics if the source ID is invalid or `offset` is outside the source.
    pub fn line_text(&self, source: SourceId, offset: u32) -> &str {
        let s = &self.sources[source as usize];
        let line_idx = match s.line_starts.binary_search(&offset) {
            Ok(i) => i,
            Err(i) => i - 1,
        };
        let start = s.line_starts[line_idx] as usize;
        let end = s.text[start..]
            .find(['\n', '\r'])
            .map(|n| start + n)
            .unwrap_or(s.text.len());
        &s.text[start..end]
    }
}

#[cfg(test)]
#[path = "../tests/unit/lib/mod.rs"]
mod tests;
