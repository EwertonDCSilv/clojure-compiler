//! Build-time regex matching for the bootstrap interpreter (#429).
//!
//! The native runtime owns the full ADR-0022 engine (`clojure-codegen/runtime/
//! 99_regex_*.c`), which the compiler cannot call. Macro helpers evaluated
//! during the build (for example `ring.util.codec`'s `string-replace-bug?`)
//! still need `clojure.string/replace` and `split` with a regex. This module
//! parses a documented subset of the dialect ([`parse`]) and matches it by
//! backtracking ([`matcher`]); constructs outside the subset are errors.
//!
//! Positions are code-point offsets into the subject, as the matcher works on
//! code points; callers slice the subject's `char`s with them.

mod flags;
mod matcher;
mod parse;

use matcher::{Captures, Matcher};
use parse::{Node, Parser};

/// A compiled build-time pattern.
pub(crate) struct Pattern {
    root: Node,
    groups: usize,
}

/// One match: the whole span and each group's span, `None` when it did not
/// participate.
pub(crate) type Match = Captures;

impl Pattern {
    /// Parses `source`.
    ///
    /// # Errors
    ///
    /// Returns a Portuguese message naming an unsupported or malformed construct.
    pub(crate) fn compile(source: &str) -> Result<Pattern, String> {
        let mut parser = Parser::new(source);
        let root = parser.parse()?;
        Ok(Pattern {
            root,
            groups: parser.groups,
        })
    }

    /// The leftmost match starting at or after `from`, if any.
    pub(crate) fn find(&self, text: &[char], from: usize) -> Option<Match> {
        let matcher = Matcher { text };
        (from..=text.len()).find_map(|start| {
            let mut caps: Captures = vec![None; self.groups + 1];
            let mut end = None;
            let found = matcher.node(&self.root, start, &mut caps, &mut |p, _| {
                end = Some(p);
                true
            });
            found.then(|| {
                caps[0] = end.map(|end| (start, end));
                caps
            })
        })
    }

    /// The match of the whole of `text`, as `Matcher.matches` (`re-matches`)
    /// requires: anchored at its start and at its end.
    pub(crate) fn matches(&self, text: &[char]) -> Option<Match> {
        let matcher = Matcher { text };
        let mut caps: Captures = vec![None; self.groups + 1];
        let whole = matcher.node(&self.root, 0, &mut caps, &mut |end, _| end == text.len());
        whole.then(|| {
            caps[0] = Some((0, text.len()));
            caps
        })
    }

    /// Every successive match, as `re-seq` and `Matcher.find` enumerate them:
    /// after an empty match the search resumes one code point later.
    pub(crate) fn find_all(&self, text: &[char]) -> Vec<Match> {
        let mut matches = Vec::new();
        let mut from = 0;
        while from <= text.len() {
            let Some(found) = self.find(text, from) else {
                break;
            };
            let Some((start, end)) = found[0] else { break };
            from = if end == start { end + 1 } else { end };
            matches.push(found);
        }
        matches
    }
}

#[cfg(test)]
#[path = "../tests/unit/pattern/mod.rs"]
mod tests;
