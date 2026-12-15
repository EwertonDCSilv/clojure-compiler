//! Arbitrary-precision number literals as forms (#14).
//!
//! Clojure reads `42N`, `0x1FN` and integers beyond `i64` as
//! `clojure.lang.BigInt`. The reader keeps the exact value as canonical
//! decimal text and represents the literal as a call of a reserved
//! compiled-core constructor, so no stage approximates it:
//!
//! - `42N`, `0x1FN` and `9223372036854775808` read as
//!   `(clojure.core/__cljn-bigint-literal "42")`, `(... "31")` and
//!   `(... "9223372036854775808")`.
//!
//! [`BigNumber::of`] recognizes such a call wherever it appears, so `Display`
//! prints it back as the literal (`42N`), `quote` builds the number instead of
//! a list and syntax-quote keeps it a literal.
//!
//! INVARIANT: the constructor names are reserved for this encoding: a list
//! with one of those heads and string operands is the literal.

use crate::{Form, Name, SForm};
use clojure_span::{Span, Spanned};
use std::fmt;

/// The namespace of the reserved constructors.
const CORE: &str = "clojure.core";

/// The kind of an arbitrary-precision literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BigNumberKind {
    /// `clojure.lang.BigInt`, from `N` or an integer beyond `i64`.
    BigInt,
}

impl BigNumberKind {
    /// Every kind, in declaration order.
    const ALL: [Self; 1] = [Self::BigInt];

    /// The compiled-core function that builds the number from its text.
    pub fn constructor(self) -> &'static str {
        match self {
            Self::BigInt => "__cljn-bigint-literal",
        }
    }

    /// The kind whose constructor is `name`, if any.
    fn of_constructor(name: &Name) -> Option<Self> {
        if name.ns.as_deref() != Some(CORE) {
            return None;
        }
        Self::ALL
            .into_iter()
            .find(|kind| kind.constructor() == name.name)
    }
}

/// An arbitrary-precision literal recognized in a form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BigNumber<'a> {
    /// What the literal builds.
    pub kind: BigNumberKind,
    /// The literal's exact text: canonical decimal digits for a BigInt.
    pub text: &'a str,
}

impl<'a> BigNumber<'a> {
    /// The literal that `form` encodes, or `None` for any other form.
    pub fn of(form: &'a Form) -> Option<Self> {
        let Form::List(items) = form else {
            return None;
        };
        let [head, operand] = items.as_slice() else {
            return None;
        };
        let (Form::Symbol(name), Form::Str(text)) = (&head.node, &operand.node) else {
            return None;
        };
        let kind = BigNumberKind::of_constructor(name)?;
        Some(Self { kind, text })
    }
}

/// Prints the literal as Clojure reads it back, such as `42N`.
impl fmt::Display for BigNumber<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind {
            BigNumberKind::BigInt => write!(f, "{}N", self.text),
        }
    }
}

/// The form of a `kind` literal with exact `text`, every node spanning
/// `span`, the literal's token.
pub fn big_number_form(kind: BigNumberKind, text: &str, span: Span) -> SForm {
    let at = |node| Spanned::new(node, span);
    at(Form::List(vec![
        at(Form::Symbol(Name::qualified(CORE, kind.constructor()))),
        at(Form::Str(text.to_string())),
    ]))
}

#[cfg(test)]
#[path = "../tests/unit/big_number/mod.rs"]
mod tests;
