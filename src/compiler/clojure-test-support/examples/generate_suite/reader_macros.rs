//! Registers delivered syntax-quote and regex fixtures without moving their definitions.

use super::{diagnostic, reader, Fixture};
#[path = "regex.rs"]
mod regex;
#[path = "syntax_quote.rs"]
mod syntax_quote;

/// Appends the delivered macro-family fixtures to the existing suite.
pub(super) fn append_to(cases: Vec<Fixture>) -> Vec<Fixture> {
    regex::append_to(syntax_quote::append_to(cases))
}
