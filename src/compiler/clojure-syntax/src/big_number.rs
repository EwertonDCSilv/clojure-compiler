//! Arbitrary-precision number literals as forms (#14, #15, #16).
//!
//! Clojure reads `42N`, `0x1FN` and integers beyond `i64` as
//! `clojure.lang.BigInt`, `22/7` as a normalized `clojure.lang.Ratio` and
//! `3.14M` as `java.math.BigDecimal`. The
//! reader keeps the exact value as canonical decimal text and represents the
//! literal as a call of a reserved compiled-core constructor, so no stage
//! approximates it:
//!
//! - `42N`, `0x1FN` and `9223372036854775808` read as
//!   `(clojure.core/__cljn-bigint-literal "42")`, `(... "31")` and
//!   `(... "9223372036854775808")`;
//! - `22/7` and `-04/2` read as `(clojure.core/__cljn-ratio-literal "22" "7")`
//!   and `(... "-4" "2")`: numerator and denominator without leading zeros,
//!   not reduced. The constructor normalizes, so `4/2` evaluates to `2`;
//! - `3.14M` and `+1e3M` read as `(clojure.core/__cljn-bigdec-literal "3.14")`
//!   and `(... "1e3")`: the token without its suffix and a leading `+`, whose
//!   digits and exponent fix the BigDecimal's unscaled value and scale.
//!
//! [`BigNumber::of`] recognizes such a call wherever it appears, so `Display`
//! prints it back as the literal (`42N`, `-4/2`, `1e3M`), `quote` builds the number
//! instead of a list and syntax-quote keeps it a literal.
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
    /// `clojure.lang.Ratio`, from `numerator/denominator`.
    Ratio,
    /// `java.math.BigDecimal`, from the `M` suffix.
    BigDecimal,
}

impl BigNumberKind {
    /// Every kind, in declaration order.
    const ALL: [Self; 3] = [Self::BigInt, Self::Ratio, Self::BigDecimal];

    /// The compiled-core function that builds the number from its texts.
    pub fn constructor(self) -> &'static str {
        match self {
            Self::BigInt => "__cljn-bigint-literal",
            Self::Ratio => "__cljn-ratio-literal",
            Self::BigDecimal => "__cljn-bigdec-literal",
        }
    }

    /// The number of text operands of the constructor call.
    fn arity(self) -> usize {
        match self {
            Self::BigInt | Self::BigDecimal => 1,
            Self::Ratio => 2,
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
    /// The literal's exact text: canonical decimal digits for a BigInt, the
    /// numerator for a ratio, the unsuffixed token for a BigDecimal.
    pub text: &'a str,
    /// The denominator of a ratio, `None` for any other kind.
    pub denominator: Option<&'a str>,
}

impl<'a> BigNumber<'a> {
    /// The literal that `form` encodes, or `None` for any other form.
    pub fn of(form: &'a Form) -> Option<Self> {
        let Form::List(items) = form else {
            return None;
        };
        let (head, operands) = items.split_first()?;
        let Form::Symbol(name) = &head.node else {
            return None;
        };
        let kind = BigNumberKind::of_constructor(name)?;
        let texts = operands
            .iter()
            .map(|operand| match &operand.node {
                Form::Str(text) => Some(text.as_str()),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?;
        if texts.len() != kind.arity() {
            return None;
        }
        // INVARIANT: every kind has an arity of at least 1, so `texts[0]` exists.
        Some(Self {
            kind,
            text: texts[0],
            denominator: texts.get(1).copied(),
        })
    }

    /// The operand texts of the constructor call, in order.
    pub fn texts(&self) -> impl Iterator<Item = &'a str> {
        std::iter::once(self.text).chain(self.denominator)
    }
}

/// Prints the literal as Clojure reads it back, such as `42N`, `22/7` or
/// `3.14M`.
impl fmt::Display for BigNumber<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.kind, self.denominator) {
            (BigNumberKind::Ratio, Some(denominator)) => {
                write!(f, "{}/{denominator}", self.text)
            }
            (BigNumberKind::BigDecimal, _) => write!(f, "{}M", self.text),
            _ => write!(f, "{}N", self.text),
        }
    }
}

/// The form of a `kind` literal with exact operand `texts`, every node
/// spanning `span`, the literal's token. `texts` must have the kind's arity,
/// or [`BigNumber::of`] will not recognize the form.
pub fn big_number_form(kind: BigNumberKind, texts: &[&str], span: Span) -> SForm {
    let at = |node| Spanned::new(node, span);
    let head = at(Form::Symbol(Name::qualified(CORE, kind.constructor())));
    let operands = texts.iter().map(|text| at(Form::Str((*text).to_string())));
    at(Form::List(std::iter::once(head).chain(operands).collect()))
}

#[cfg(test)]
#[path = "../tests/unit/big_number/mod.rs"]
mod tests;
